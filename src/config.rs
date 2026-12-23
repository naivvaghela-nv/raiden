use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
};

const FILES: &[(&str, &str)] = &[
    ("raiden.toml", include_str!("../config/raiden.toml")),
    ("bar.toml", include_str!("../config/bar.toml")),
    ("palette.css", include_str!("../config/palette.css")),
    ("bar.css", include_str!("../config/bar.css")),
    ("launcher.css", include_str!("../config/launcher.css")),
    (
        "nushell/correct.py",
        include_str!("../config/nushell/correct.py"),
    ),
    (
        "nushell/config.nu",
        include_str!("../config/nushell/config.nu"),
    ),
];

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub favorites: Vec<String>,
    pub width: i32,
    pub rows: usize,
    pub actions: Vec<Action>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub name: String,
    pub icon: String,
    pub command: Vec<String>,
}

impl Settings {
    pub(crate) fn parse(source: &str) -> Result<Self> {
        let settings: Self = toml::from_str(source)?;
        ensure!(
            (320..=1400).contains(&settings.width),
            "width must be 320–1400"
        );
        ensure!((2..=12).contains(&settings.rows), "rows must be 2–12");
        for action in &settings.actions {
            ensure!(!action.name.trim().is_empty(), "empty action name");
            ensure!(
                action.command.first().is_some_and(|s| !s.trim().is_empty())
                    && !action.command.iter().any(|s| s.contains('\0')),
                "invalid command for {}",
                action.name
            );
        }
        Ok(settings)
    }

    pub fn load(root: &Path) -> Result<Self> {
        let path = root.join("raiden.toml");
        let text = fs::read_to_string(&path)
            .with_context(|| format!("cannot read {} (try raiden init)", path.display()))?;
        Self::parse(&text).with_context(|| format!("invalid {}", path.display()))
    }
}

pub fn directory() -> Result<PathBuf> {
    let var = |name| {
        env::var_os(name)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
    };
    if let Some(custom) = var("RAIDEN_CONFIG_DIR") {
        return Ok(std::path::absolute(custom)?);
    }
    let config = var("XDG_CONFIG_HOME")
        .filter(|p| p.is_absolute())
        .or_else(|| var("HOME").map(|p| p.join(".config")))
        .context("set HOME, XDG_CONFIG_HOME or RAIDEN_CONFIG_DIR")?;
    Ok(config.join("raiden"))
}

// create_new guarantees that repeated initialization cannot truncate user files.
pub fn init(root: &Path) -> Result<()> {
    fs::create_dir_all(root.join("nushell"))?;
    for &(name, body) in FILES {
        let path = root.join(name);
        match fs::File::create_new(&path) {
            Ok(mut file) => {
                file.write_all(body.as_bytes())?;
                println!("Created {}", path.display());
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                ensure!(path.is_file(), "{} is not a file", path.display());
            }
            Err(e) => return Err(e).with_context(|| format!("creating {}", path.display())),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_preserves_edits_and_restores_missing_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::write(root.join("palette.css"), "custom").unwrap();
        init(root).unwrap();
        init(root).unwrap();
        assert_eq!(
            fs::read_to_string(root.join("palette.css")).unwrap(),
            "custom"
        );
        assert_eq!(Settings::load(root).unwrap().rows, 6);
        assert!(root.join("nushell/config.nu").is_file());
    }

    #[test]
    fn catches_typos_bounds_and_empty_commands() {
        let good = FILES[0].1;
        for bad in [
            good.replace("favorites", "favourites"),
            good.replace("width = 560", "width = 12"),
            good.replace("rows = 6", "rows = 0"),
            good.replace("[\"playerctl\", \"play-pause\"]", "[]"),
        ] {
            assert!(Settings::parse(&bad).is_err());
        }
    }
}
