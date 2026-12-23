mod config;
mod connectivity;
mod devices;
mod doctor;
mod probe;
mod search;
mod session;
mod ui;

use anyhow::{Context, Result, bail, ensure};
use std::{
    env, fs,
    os::unix::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
};

const USAGE: &str = "Raiden • Wayland desktop shell

  raiden switch     Use Raiden for the bar, launcher and new Kitty sessions
  raiden restore    Bring back the previous desktop and Kitty shell
  raiden doctor     Diagnose this desktop without changing it (optional --json)
  raiden network    Open nmtui, or add panel for Wi-Fi controls or status for a report
  raiden bluetooth  Open Bluetui or bluetoothctl, or add panel or status
  raiden status     Show the configured desktop
  raiden init       Create missing configuration files, preserving edits
  raiden check      Validate the launcher and Ironbar configuration
  raiden start      Run the desktop bar in the foreground
  raiden apps       Search installed applications
  raiden panel      Open desktop controls
  raiden reload     Apply configuration to the running Raiden bar
  raiden settings   Open desktop preferences
  raiden uninstall  Review explicitly installed Arch packages
  raiden cronos     Create a persistent terminal, or pass list, attach or kill
  raiden files      Open Yazi in this terminal
  raiden term       Start an isolated Nushell session in this terminal

Preview switch or restore with --dry-run. Both use the default profile.
Set RAIDEN_CONFIG_DIR to use a different profile.";

fn command(program: &str, root: &Path) -> Result<Command> {
    let mut cmd = Command::new(program);
    cmd.env("RAIDEN_EXE", env::current_exe()?)
        .env("RAIDEN_CONFIG_DIR", root);
    Ok(cmd)
}

fn bar(root: &Path) -> Result<Command> {
    let mut cmd = command("ironbar", root)?;
    cmd.arg("-c")
        .arg(root.join("bar.toml"))
        .arg("-t")
        .arg(root.join("bar.css"));
    Ok(cmd)
}

fn check(root: &Path) -> Result<()> {
    config::Settings::load(root)?;
    let bar_config: toml::Table = fs::read_to_string(root.join("bar.toml"))?.parse()?;
    ensure!(
        bar_config.get("name").and_then(|v| v.as_str()) == Some("raiden"),
        "bar.toml must set name = \"raiden\" to identify this bar"
    );
    for file in ["palette.css", "bar.css", "launcher.css"] {
        ensure!(root.join(file).is_file(), "missing {file}");
    }
    let status = bar(root)?
        .arg("-vv")
        .status()
        .context("cannot run ironbar")?;
    ensure!(status.success(), "Ironbar rejected the configuration");
    Ok(())
}

fn run() -> Result<()> {
    let mut args = env::args().skip(1);
    let op = args.next().unwrap_or_else(|| "help".into());
    if op == "cronos" {
        let sibling = env::current_exe()?.with_file_name("cronos");
        let mut cmd = if sibling.is_file() {
            Command::new(sibling)
        } else {
            Command::new("cronos")
        };
        return Err(cmd
            .args(args)
            .env("RAIDEN_EXE", env::current_exe()?)
            .env("RAIDEN_CONFIG_DIR", config::directory()?)
            .exec())
        .context("cannot run cronos");
    }
    let control = match op.as_str() {
        "network" => Some(connectivity::Control::Network),
        "bluetooth" => Some(connectivity::Control::Bluetooth),
        _ => None,
    };
    if let Some(control) = control {
        return match (args.next().as_deref(), args.next()) {
            (None, None) => control.open(),
            (Some("status"), None) => control.print_status(),
            (Some("panel"), None) => ui::connections::open(&config::directory()?, control),
            _ => bail!("usage: raiden {op} [status|panel]"),
        };
    }
    if op == "doctor" {
        let json = match args.next().as_deref() {
            None => false,
            Some("--json") => true,
            _ => bail!("usage: raiden doctor [--json]"),
        };
        ensure!(args.next().is_none(), "usage: raiden doctor [--json]");
        return doctor::run(&config::directory()?, json);
    }
    if matches!(op.as_str(), "switch" | "restore" | "status") {
        let dry = match args.next().as_deref() {
            None => false,
            Some("--dry-run") if op != "status" => true,
            _ => bail!("unexpected option\n{USAGE}"),
        };
        ensure!(args.next().is_none(), "too many arguments");
        return session::run(&op, dry);
    }
    ensure!(args.next().is_none(), "expected one command\n{USAGE}");
    match op.as_str() {
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            return Ok(());
        }
        "-V" | "--version" => {
            println!("raiden {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        _ => {}
    }
    let root = config::directory()?;
    match op.as_str() {
        "init" => config::init(&root),
        "check" => {
            check(&root)?;
            println!("Configuration OK • {}", root.display());
            Ok(())
        }
        "start" => {
            check(&root)?;
            let occupied = Command::new("ironbar")
                .arg("ping")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()?;
            ensure!(!occupied.success(), "an Ironbar session is already running");
            Err(bar(&root)?.exec()).context("cannot start ironbar")
        }
        "reload" => {
            check(&root)?;
            let status = Command::new("ironbar")
                .args(["bar", "raiden", "get-visible"])
                .stdout(Stdio::null())
                .status()?;
            ensure!(status.success(), "no running Raiden bar");
            Err(Command::new("ironbar").arg("reload").exec()).context("cannot reload ironbar")
        }
        "apps" | "panel" => ui::open(&root, config::Settings::load(&root)?, op == "panel"),
        "settings" => ui::settings::open(&root),
        "uninstall" => ui::packages::open(&root),
        "files" => Err(command("yazi", &root)?
            .env("YAZI_CONFIG_HOME", root.join("yazi"))
            .exec())
        .context("cannot start the file manager (install yazi)"),
        "term" => {
            let home = root.join("nushell");
            let profile = home.join("config.nu");
            ensure!(
                profile.is_file(),
                "missing {} (try raiden init)",
                profile.display()
            );
            Err(command("nu", &root)?
                .arg("--config-home")
                .arg(&home)
                .arg("--config")
                .arg(profile)
                .exec())
            .context("cannot start nu (install nushell)")
        }
        _ => bail!("unknown command {op}\n{USAGE}"),
    }
}

fn main() -> std::process::ExitCode {
    if let Err(error) = run() {
        eprintln!("raiden: {error:#}");
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
