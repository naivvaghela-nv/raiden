use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

fn script(path: &Path, name: &str, body: &str) {
    let path = path.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn command(home: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_raiden"));
    cmd.env_clear().env("HOME", home).env("PATH", home);
    cmd
}

#[test]
fn tty_and_invalid_settings_are_safe_to_share() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    assert!(command(home).arg("init").output().unwrap().status.success());
    let profile = home.join(".config/raiden/raiden.toml");
    fs::write(&profile, "broken<PRIVATE_SAMPLE>").unwrap();
    let out = command(home).args(["doctor", "--json"]).output().unwrap();
    assert!(!out.status.success());
    let data = String::from_utf8(out.stdout).unwrap();
    assert!(!data.contains("PRIVATE_SAMPLE") && !data.contains(home.to_str().unwrap()));
    let json: serde_json::Value = serde_json::from_str(&data).unwrap();
    let checks = json["checks"].as_array().unwrap();
    for (name, level) in [
        ("Launcher", "fail"),
        ("Desktop", "skip"),
        ("Audio", "warn"),
        ("nu", "warn"),
    ] {
        assert!(
            checks
                .iter()
                .any(|c| c["name"] == name && c["level"] == level)
        );
    }
    assert_eq!(
        fs::read_to_string(profile).unwrap(),
        "broken<PRIVATE_SAMPLE>"
    );
}

#[test]
fn real_profiles_and_simulated_services() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    assert!(command(home).arg("init").output().unwrap().status.success());
    for name in ["ironbar", "kitty", "nu", "swaync-client", "playerctl"] {
        script(home, name, "echo true");
    }
    script(home, "wpctl", "exit 1");
    script(
        home,
        "hyprctl",
        r#"if [ "$1" = layers ]; then echo 'namespace: ironbar, pid: 53'; fi"#,
    );
    script(home, "busctl", "echo 'b true'");
    script(home, "nmcli", "echo connected");
    script(home, "bluetoothctl", "echo 'PRIVATE_SAMPLE Powered: yes'");
    let backup = home.join(".local/state/raiden/desktop-abc");
    fs::create_dir_all(&backup).unwrap();
    fs::write(backup.join("hyprland.lua"), "PRIVATE_SAMPLE").unwrap();
    let mut cmd = command(home);
    cmd.env("WAYLAND_DISPLAY", "wayland-test")
        .env("HYPRLAND_INSTANCE_SIGNATURE", "test")
        .arg("doctor");
    let out = cmd.output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    for phrase in [
        "Raiden is visible",
        "desktop-abc",
        "No reachable output",
        "BlueZ adapter powered",
        "NetworkManager reports connected",
    ] {
        assert!(text.contains(phrase), "{text}");
    }
    assert!(!text.contains("PRIVATE_SAMPLE"));
    script(home, "hyprctl", "echo 'PRIVATE_SAMPLE'");
    let out = cmd.output().unwrap();
    assert!(!out.status.success());
    assert!(
        !String::from_utf8(out.stdout)
            .unwrap()
            .contains("PRIVATE_SAMPLE")
    );
}
