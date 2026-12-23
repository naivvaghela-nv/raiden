// Each managed directive keeps its original line alongside it. Restoration
// therefore leaves later changes to colors, bindings and other settings alone.
use anyhow::{Context, Result, bail, ensure};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Clone, Copy)]
enum Field {
    Menu,
    Startup,
    Shell,
}

impl Field {
    fn marker(self) -> &'static str {
        match self {
            Self::Menu => "-- raiden-menu: ",
            Self::Startup => "-- raiden-bar: ",
            Self::Shell => "# raiden-shell: ",
        }
    }

    fn accepts(self, line: &str) -> bool {
        match self {
            Self::Menu => matches!(
                line,
                r#"local menu = "rofi -show drun""# | r#"local menu = "walker""#
            ),
            Self::Startup => matches!(
                line,
                r#"hl.exec_cmd("pgrep -x waybar >/dev/null || waybar")"#
                    | r#"hl.exec_cmd("waybar")"#
            ),
            Self::Shell => line.starts_with("shell ") && !line.contains("raiden term"),
        }
    }

    fn replacement(self, binary: &str) -> String {
        match self {
            Self::Menu => format!(r#"local menu = "{binary} apps""#),
            Self::Startup => format!(r#"hl.exec_cmd("{binary} start")"#),
            Self::Shell => format!("shell {binary} term"),
        }
    }

    fn edit(self, text: &str, binary: &str, enable: bool) -> Result<String> {
        let marker = self.marker();
        let replacement = self.replacement(binary);
        let mut lines: Vec<_> = text.split('\n').map(String::from).collect();
        let marked: Vec<_> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.trim_start().starts_with(marker))
            .map(|(i, _)| i)
            .collect();
        let old: Vec<_> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| self.accepts(l.trim()))
            .map(|(i, _)| i)
            .collect();
        match (&marked[..], &old[..]) {
            (&[i], &[]) => {
                let (pad, original) = lines[i].split_once(marker).unwrap();
                ensure!(
                    self.accepts(original.trim())
                        && lines.get(i + 1).is_some_and(|s| s.trim() == replacement),
                    "managed directive changed near line {}. Review the saved line before retrying",
                    i + 1
                );
                if !enable {
                    lines[i] = format!("{pad}{original}");
                    lines.remove(i + 1);
                }
            }
            (&[], &[i]) => {
                if enable {
                    let original = lines[i].trim_start();
                    let pad = &lines[i][..lines[i].len() - original.len()];
                    lines[i] = format!("{pad}{marker}{original}\n{pad}{replacement}");
                }
            }
            _ => bail!(
                "expected one supported {} directive. See docs/switch.md",
                marker.trim_end_matches(": ")
            ),
        }
        Ok(lines.join("\n"))
    }
}

pub struct Edit {
    pub path: PathBuf,
    pub before: String,
    pub after: String,
    backup: &'static str,
}

impl Edit {
    fn new(
        path: PathBuf,
        backup: &'static str,
        fields: &[Field],
        binary: &str,
        enable: bool,
    ) -> Result<Self> {
        ensure!(
            path.symlink_metadata()?.is_file(),
            "expected a regular file"
        );
        let before = fs::read_to_string(&path)?;
        let mut after = before.clone();
        for field in fields {
            after = field.edit(&after, binary, enable)?;
        }
        Ok(Self {
            path,
            before,
            after,
            backup,
        })
    }

    pub fn save(&self, folder: &Path) -> Result<()> {
        fs::write(folder.join(self.backup), &self.before)?;
        Ok(())
    }

    pub fn apply(&self, undo: bool) -> Result<()> {
        let (expected, new) = if undo {
            (&self.after, &self.before)
        } else {
            (&self.before, &self.after)
        };
        ensure!(
            self.path.symlink_metadata()?.is_file() && fs::read_to_string(&self.path)? == *expected,
            "{} changed during the switch",
            self.path.display()
        );
        let mut tmp = NamedTempFile::new_in(self.path.parent().unwrap())?;
        tmp.write_all(new.as_bytes())?;
        tmp.as_file()
            .set_permissions(self.path.metadata()?.permissions())?;
        tmp.as_file().sync_all()?;
        tmp.persist(&self.path)?;
        Ok(())
    }
}

pub fn edits(base: &Path, binary: &str, enable: bool) -> Result<Vec<Edit>> {
    ensure!(
        binary.starts_with('/')
            && binary
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"/-_.+".contains(&c)),
        "install raiden at a simple absolute path without shell metacharacters"
    );
    let mut result = Vec::new();
    for (file, backup, fields) in [
        (
            "hypr/hyprland.lua",
            "hyprland.lua",
            &[Field::Menu, Field::Startup][..],
        ),
        ("kitty/kitty.conf", "kitty.conf", &[Field::Shell][..]),
        (
            "matugen/templates/kitty.conf",
            "kitty-template.conf",
            &[Field::Shell][..],
        ),
    ] {
        let path = base.join(file);
        if file.starts_with("matugen/") && !path.try_exists()? {
            continue;
        }
        let edit = Edit::new(path.clone(), backup, fields, binary, enable)
            .with_context(|| format!("checking {}", path.display()))?;
        if edit.before != edit.after {
            result.push(edit);
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    const BIN: &str = "/opt/raiden";
    #[test]
    fn reversible_and_idempotent() {
        for (field, original) in [
            (Field::Menu, "local menu = \"rofi -show drun\"\n"),
            (
                Field::Startup,
                "    hl.exec_cmd(\"pgrep -x waybar >/dev/null || waybar\")\n",
            ),
            (Field::Shell, "shell /usr/bin/zsh"),
        ] {
            let changed = field.edit(original, BIN, true).unwrap();
            assert_ne!(original, changed);
            assert_eq!(field.edit(&changed, BIN, true).unwrap(), changed);
            let later = format!("# unrelated\n{changed}");
            assert_eq!(
                field.edit(&later, BIN, false).unwrap(),
                format!("# unrelated\n{original}")
            );
        }
    }
    #[test]
    fn ambiguous_or_manually_edited_directives_are_rejected() {
        for s in [
            "",
            "shell zsh\nshell bash",
            "# raiden-shell: shell zsh\nshell user-edit",
        ] {
            assert!(Field::Shell.edit(s, BIN, true).is_err());
        }
        assert!(Field::Menu.edit("local menu = 'other'", BIN, true).is_err());
    }
    #[test]
    fn rollback_and_concurrent_edit_protection() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("kitty");
        fs::write(&p, "shell zsh").unwrap();
        let edit = Edit::new(p.clone(), "before", &[Field::Shell], BIN, true).unwrap();
        edit.save(tmp.path()).unwrap();
        edit.apply(false).unwrap();
        edit.apply(true).unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), "shell zsh");
        fs::write(&p, "shell fish").unwrap();
        assert!(edit.apply(false).is_err());
        assert_eq!(fs::read_to_string(p).unwrap(), "shell fish");
    }
}
