use anyhow::{Context, Result, ensure};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
};

const FILES: &[(&str, &str)] = &[
    ("bar.toml", include_str!("../config/bar.toml")),
    ("palette.css", include_str!("../config/palette.css")),
    ("bar.css", include_str!("../config/bar.css")),
];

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
    fs::create_dir_all(root)?;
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
        assert!(root.join("bar.toml").is_file());
    }
}
