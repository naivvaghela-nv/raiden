// No real display, DBus connection or desktop configuration is used.
use std::{env, fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

fn script(bin: &Path, name: &str, body: &str) {
    let file = bin.join(name);
    fs::write(&file, format!("#!/bin/sh\nset -eu\n{body}\n")).unwrap();
    fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn switch_and_restore_and_failed_start() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let bin = home.join("bin");
    fs::create_dir(&bin).unwrap();
    let cfg = home.join(".config");
    for d in ["hypr", "kitty", "matugen/templates"] {
        fs::create_dir_all(cfg.join(d)).unwrap();
    }
    let lua = cfg.join("hypr/hyprland.lua");
    let original = "local menu = \"rofi -show drun\"\n    hl.exec_cmd(\"waybar\")\n";
    fs::write(&lua, original).unwrap();
    for file in ["kitty/kitty.conf", "matugen/templates/kitty.conf"] {
        fs::write(cfg.join(file), "shell /usr/bin/zsh\n").unwrap();
    }
    let ok = Command::new("rustc")
        .args(["tests/fixtures/bar.rs", "-o"])
        .arg(bin.join("waybar"))
        .status()
        .unwrap();
    assert!(ok.success());
    fs::copy(bin.join("waybar"), bin.join("ironbar")).unwrap();
    for cmd in ["kitty", "nu"] {
        script(&bin, cmd, "exit 0");
    }
    script(&bin, "Hyprland", "echo 'config ok'");
    script(
        &bin,
        "hyprctl",
        r#"
if [ "$1" = layers ]; then
    for file in "$HOME/waybar" "$HOME/ironbar"; do
        if [ -f "$file" ]; then echo "Layer 1: pid: $(cat "$file")"; fi
    done
fi"#,
    );
    let run = |arg: &str, fail: bool| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_raiden"));
        cmd.env_clear().env("HOME", home).env(
            "PATH",
            env::join_paths([bin.as_path(), Path::new("/usr/bin")]).unwrap(),
        );
        if fail {
            cmd.env("FAIL_START", "1");
        }
        let result = cmd.args(arg.split_whitespace()).output().unwrap();
        let message = String::from_utf8_lossy(&result.stderr);
        if fail {
            assert!(
                !result.status.success() && message.contains("previous configuration restored"),
                "{message}"
            );
        } else {
            assert!(result.status.success(), "{message}");
        }
    };
    run("init", false);
    let mut waybar = Command::new(bin.join("waybar"))
        .env_clear()
        .env("HOME", home)
        .spawn()
        .unwrap();
    for _ in 0..100 {
        if home.join("waybar").exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    run("switch --dry-run", false);
    assert!(!home.join(".local/state").exists());
    run("switch", true);
    assert!(waybar.try_wait().unwrap().is_none());
    assert_eq!(fs::read_to_string(&lua).unwrap(), original);
    run("switch", false);
    assert!(fs::read_to_string(&lua).unwrap().contains("raiden apps"));
    assert!(
        fs::read_to_string(cfg.join("matugen/templates/kitty.conf"))
            .unwrap()
            .contains("raiden term")
    );
    waybar.wait().unwrap();
    run("switch", false);
    fs::write(
        cfg.join("kitty/kitty.conf"),
        format!(
            "font_size 13\n{}",
            fs::read_to_string(cfg.join("kitty/kitty.conf")).unwrap()
        ),
    )
    .unwrap();
    run("restore", false);
    assert_eq!(fs::read_to_string(&lua).unwrap(), original);
    assert_eq!(
        fs::read_to_string(cfg.join("kitty/kitty.conf")).unwrap(),
        "font_size 13\nshell /usr/bin/zsh\n"
    );
    assert_eq!(
        fs::read_to_string(cfg.join("matugen/templates/kitty.conf")).unwrap(),
        "shell /usr/bin/zsh\n"
    );
    let pid = fs::read_to_string(home.join("waybar")).unwrap();
    let current = fs::read_link(format!("/proc/{pid}/exe")).unwrap();
    assert_eq!(current, bin.join("waybar"));
    Command::new("kill").arg(pid).status().unwrap();
}
