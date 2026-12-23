// Keep probe output local. Only the messages assembled here reach the report.
use crate::config::Settings;
use anyhow::Result;
use serde::Serialize;
use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Level {
    Ok,
    Warn,
    Fail,
    Skip,
}
use Level::{Fail, Ok as Pass, Skip, Warn};

#[derive(Serialize)]
struct Check {
    name: &'static str,
    level: Level,
    detail: String,
}

#[derive(Default, Serialize)]
struct Report {
    checks: Vec<Check>,
}

fn available(name: &str) -> bool {
    let executable = |p: &Path| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if name.contains('/') {
        return executable(Path::new(name));
    }
    env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|p| executable(&p.join(name)))
}

// Arch ships timeout with coreutils. A disconnected bus must not hang recovery.
fn probe(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new("/usr/bin/timeout")
        .args(["-k", "1s", "2s", program])
        .args(args)
        .env("LC_ALL", "C")
        .env("IRONBAR_FILE_LOG", "false")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub(crate) fn owns_name(bus: &str, name: &str) -> Option<bool> {
    match probe(
        "busctl",
        &[
            bus,
            "--auto-start=no",
            "call",
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "NameHasOwner",
            "s",
            name,
        ],
    )?
    .as_str()
    {
        "b true" => Some(true),
        "b false" => Some(false),
        _ => None,
    }
}

fn backup() -> Option<String> {
    let dir = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|s| PathBuf::from(s).join(".local/state")))?;
    fs::read_dir(dir.join("raiden"))
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let id = name.strip_prefix("desktop-")?;
            if id.is_empty()
                || !id.bytes().all(|c| c.is_ascii_alphanumeric())
                || !entry.file_type().ok()?.is_dir()
            {
                return None;
            }
            if !entry.path().join("hyprland.lua").is_file() {
                return None;
            }
            Some((entry.metadata().ok()?.modified().ok()?, name))
        })
        .max()
        .map(|(_, name)| name)
}

impl Report {
    fn add(&mut self, name: &'static str, level: Level, detail: impl Into<String>) {
        self.checks.push(Check {
            name,
            level,
            detail: detail.into(),
        });
    }

    fn profile(&mut self, root: &Path) {
        match Settings::load(root) {
            Ok(settings) => {
                self.add("Launcher", Pass, "raiden.toml parsed");
                for (index, action) in settings.actions.iter().enumerate() {
                    if action.command[0] != "@raiden" && !available(&action.command[0]) {
                        self.add(
                            "Control",
                            Warn,
                            format!(
                                "Action {} needs a program missing from PATH. Check raiden.toml",
                                index + 1
                            ),
                        );
                    }
                }
            }
            Err(_) => self.add(
                "Launcher",
                Fail,
                "Check raiden.toml with raiden check. Use raiden init for missing files",
            ),
        }
        for file in [
            "launcher.css",
            "bar.css",
            "palette.css",
            "nushell/config.nu",
        ] {
            if !fs::read_to_string(root.join(file)).is_ok_and(|s| !s.trim().is_empty()) {
                self.add(
                    file,
                    if file.ends_with(".nu") { Warn } else { Fail },
                    "Missing, empty or unreadable. Review this file or run raiden init",
                );
            }
        }
        let bar = fs::read_to_string(root.join("bar.toml"))
            .ok()
            .and_then(|s| s.parse::<toml::Table>().ok());
        if bar
            .as_ref()
            .and_then(|v| v.get("name"))
            .and_then(|v| v.as_str())
            != Some("raiden")
        {
            self.add(
                "Bar profile",
                Fail,
                "Check bar.toml syntax and name = \"raiden\"",
            );
        } else if !available("ironbar") {
            self.add(
                "Bar profile",
                Fail,
                "Ironbar is missing. Check PATH or install ironbar",
            );
        } else if probe(
            "ironbar",
            &[
                "-c",
                &root.join("bar.toml").to_string_lossy(),
                "-t",
                &root.join("bar.css").to_string_lossy(),
                "-vv",
            ],
        )
        .is_some()
        {
            self.add("Bar profile", Pass, "Ironbar accepted the profile");
        } else {
            self.add(
                "Bar profile",
                Fail,
                "Ironbar validation failed or timed out. Run raiden check",
            );
        }
        for (tool, package) in [
            ("kitty", "kitty"),
            ("nu", "nushell"),
            ("playerctl", "playerctl"),
        ] {
            if !available(tool) {
                self.add(
                    tool,
                    Warn,
                    format!("Missing from PATH. Check the {package} package"),
                );
            }
        }
        if available("kitty") && available("nu") {
            self.add("Terminal", Pass, "Kitty and Nushell are available");
        }
    }

    fn bindings(&mut self) {
        let base = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| env::var_os("HOME").map(|s| PathBuf::from(s).join(".config")));
        let Some(lua) = base.and_then(|p| fs::read_to_string(p.join("hypr/hyprland.lua")).ok())
        else {
            self.add("Bindings", Skip, "No readable hyprland.lua");
            return;
        };
        for (key, label) in [("menu", "Menu binding"), ("terminal", "Terminal binding")] {
            let prefix = format!("local {key} = \"");
            let command = lua
                .lines()
                .find_map(|s| s.trim().strip_prefix(&prefix))
                .and_then(|s| s.split_once('"'))
                .and_then(|(s, _)| s.split_whitespace().next());
            match command {
                Some(program) if available(program) => {
                    self.add(label, Pass, "Configured executable found")
                }
                Some(_) => self.add(
                    label,
                    Warn,
                    format!("Check the {key} program in hyprland.lua"),
                ),
                None => self.add(label, Skip, "No recognized static command in hyprland.lua"),
            }
        }
    }

    fn desktop(&mut self) {
        if env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none()
            || env::var_os("WAYLAND_DISPLAY").is_none()
        {
            self.add(
                "Desktop",
                Skip,
                "Outside Hyprland. Try Hyprland --verify-config in a TTY",
            );
            return;
        }
        match probe("hyprctl", &["configerrors"]) {
            None => self.add(
                "Hyprland",
                Warn,
                "Unable to contact compositor. Check hyprctl instances",
            ),
            Some(s) if s.is_empty() => {
                self.add("Hyprland", Pass, "No configuration errors reported")
            }
            _ => self.add(
                "Hyprland",
                Fail,
                "Configuration errors reported. Inspect hyprctl configerrors locally",
            ),
        }
        let Some(layers) = probe("hyprctl", &["layers"]) else {
            self.add(
                "Visible bar",
                Warn,
                "Cannot read compositor layers. Check hyprctl layers",
            );
            return;
        };
        let has = |name: &str| {
            layers.lines().any(|s| {
                s.split_once("namespace: ")
                    .is_some_and(|(_, tail)| tail.split(',').next() == Some(name))
            })
        };
        let way = has("waybar");
        let iron = has("ironbar") || has("raiden-bar");
        let visible =
            iron && probe("ironbar", &["bar", "raiden", "get-visible"]).as_deref() == Some("true");
        match (way, iron, visible) {
            (true, true, _) => self.add(
                "Visible bar",
                Warn,
                "Waybar and Ironbar both have layers. Check startup commands",
            ),
            (true, false, _) => self.add(
                "Visible bar",
                Pass,
                "Waybar is active. Use raiden switch to change desktops",
            ),
            (_, _, true) => self.add("Visible bar", Pass, "Raiden is visible"),
            (_, true, _) => self.add(
                "Visible bar",
                Warn,
                "Ironbar is present but Raiden visibility is unconfirmed. Check ironbar ping",
            ),
            _ => self.add(
                "Visible bar",
                Warn,
                "No Waybar or Ironbar layer. Try raiden start",
            ),
        }
    }

    fn services(&mut self) {
        if !available("wpctl") {
            self.add("Audio", Warn, "Missing wpctl. Check wireplumber");
        } else if probe("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]).is_some() {
            self.add("Audio", Pass, "Default output reachable");
        } else {
            self.add(
                "Audio",
                Warn,
                "No reachable output. Check wpctl status and the user PipeWire session",
            );
        }
        if !available("swaync-client") {
            self.add("Notifications", Warn, "Missing swaync-client. Check swaync");
        } else {
            match owns_name("--user", "org.erikreider.swaync.cc") {
                Some(true) => self.add("Notifications", Pass, "SwayNC owns its session bus name"),
                Some(false) => self.add(
                    "Notifications",
                    Warn,
                    "SwayNC is not running. Check your startup commands",
                ),
                None => self.add(
                    "Notifications",
                    Skip,
                    "Cannot reach the user bus. Retry inside your session",
                ),
            }
        }
        for (name, binary, service, package) in [
            (
                "Network",
                "nmcli",
                "org.freedesktop.NetworkManager",
                "networkmanager",
            ),
            ("Bluetooth", "bluetoothctl", "org.bluez", "bluez-utils"),
        ] {
            if !available(binary) {
                self.add(name, Warn, format!("Missing {binary}. Check {package}"));
                continue;
            }
            match owns_name("--system", service) {
                None => self.add(name, Skip, "System bus unavailable. Check busctl --system"),
                Some(false) => {
                    let hint = if name == "Network" {
                        "NetworkManager inactive. Check systemctl status NetworkManager"
                    } else {
                        "BlueZ inactive. Check systemctl status bluetooth"
                    };
                    self.add(name, Warn, hint);
                }
                Some(true) if name == "Network" => {
                    match probe("nmcli", &["-g", "STATE", "general"]).as_deref() {
                        Some("connected") => {
                            self.add(name, Pass, "NetworkManager reports connected")
                        }
                        Some(_) => self.add(
                            name,
                            Warn,
                            "NetworkManager is up. Check connectivity with nmcli general",
                        ),
                        None => self.add(name, Warn, "NetworkManager did not respond to nmcli"),
                    }
                }
                Some(true) => match probe("bluetoothctl", &["show"]) {
                    Some(s) if s.contains("Powered: yes") => {
                        self.add(name, Pass, "BlueZ adapter powered")
                    }
                    Some(s) if s.contains("Powered: no") => self.add(
                        name,
                        Warn,
                        "Bluetooth is off. Check rfkill or your Bluetooth controls",
                    ),
                    _ => self.add(
                        name,
                        Warn,
                        "No responsive adapter. Check bluetoothctl list and rfkill",
                    ),
                },
            }
        }
    }
}

pub fn run(root: &Path, json: bool) -> Result<()> {
    let mut report = Report::default();
    report.profile(root);
    report.bindings();
    report.desktop();
    report.services();
    if let Some(name) = backup() {
        report.add("Recovery",Pass,format!("Latest backup in the Raiden state directory: {name}. Use raiden restore for managed desktop settings"));
    } else {
        report.add(
            "Recovery",
            Skip,
            "No desktop backup found. A first switch creates one",
        );
    }
    let errors = report.checks.iter().filter(|c| c.level == Fail).count();
    let warnings = report.checks.iter().filter(|c| c.level == Warn).count();
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!("Raiden doctor   •   read-only\n");
        for c in report.checks {
            let tag = match c.level {
                Pass => "OK",
                Fail => "FAIL",
                Warn => "WARN",
                Skip => "SKIP",
            };
            println!("{tag:4}  {:16} {}", c.name, c.detail);
        }
        println!("\n{errors} errors, {warnings} warnings");
    }
    anyhow::ensure!(errors == 0, "diagnostics found {errors} errors");
    Ok(())
}
