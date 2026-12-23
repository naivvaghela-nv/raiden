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
    script(
        home,
        "bluetoothctl",
        "echo 'PRIVATE_SAMPLE'; echo '  Powered: yes'",
    );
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

#[test]
fn connectivity_status_is_read_only_and_independent_of_the_profile() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    for control in ["network", "bluetooth"] {
        for args in [
            vec![control],
            vec![control, "off"],
            vec![control, "status", "extra"],
        ] {
            assert!(!command(home).args(args).output().unwrap().status.success());
        }
    }

    script(home, "busctl", "echo 'b true'");
    script(
        home,
        "nmcli",
        r#"[ "$*" = "-g STATE general" ] || exit 1
echo disconnected"#,
    );
    script(
        home,
        "bluetoothctl",
        r#"[ "$*" = show ] || exit 1
echo 'Name: PRIVATE_SAMPLE Powered: yes'
echo '   Powered: no'"#,
    );
    let check = |control: &str, ok: bool, message: &str| {
        let out = command(home).args([control, "status"]).output().unwrap();
        let text = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
        assert_eq!(out.status.success(), ok, "{text}");
        assert!(
            text.contains(message) && !text.contains("PRIVATE_SAMPLE"),
            "{text}"
        );
    };
    check("network", true, "disconnected");
    check("bluetooth", true, "Bluetooth is off");
    script(home, "nmcli", "echo PRIVATE_SAMPLE");
    script(home, "bluetoothctl", "echo PRIVATE_SAMPLE");
    check("network", false, "Cannot read network state");
    check("bluetooth", false, "No responsive adapter");
    script(home, "busctl", "echo 'b false'");
    check("network", false, "NetworkManager inactive");
    check("bluetooth", false, "BlueZ inactive");
    script(home, "busctl", "exit 1");
    check("network", false, "System bus unavailable");
    assert!(!home.join(".config").exists());
}
