// Switching is explicit. A foreground 'raiden start' never edits the desktop.
mod plan;

use anyhow::{Context, Result, bail, ensure};
use plan::Edit;
use std::{
    env, fs,
    os::unix::{fs::MetadataExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

fn hyprctl(op: &str) -> Result<String> {
    let output = Command::new("hyprctl")
        .arg(op)
        .output()
        .context("running hyprctl")?;
    ensure!(
        output.status.success(),
        "hyprctl {op} failed. Run this inside Hyprland"
    );
    Ok(String::from_utf8(output.stdout)?)
}

fn config_errors() -> Result<()> {
    let errors = hyprctl("configerrors")?;
    ensure!(
        errors.trim().is_empty(),
        "Hyprland reports configuration errors. See hyprctl configerrors"
    );
    Ok(())
}

fn reload(lua: &Path) -> Result<()> {
    let verification = Command::new("Hyprland")
        .arg("--verify-config")
        .arg("-c")
        .arg(lua)
        .output()?;
    ensure!(
        verification.status.success()
            && String::from_utf8_lossy(&verification.stdout).contains("config ok"),
        "Hyprland rejected {}. Run Hyprland --verify-config to inspect it",
        lua.display()
    );
    hyprctl("reload")?;
    thread::sleep(Duration::from_millis(300));
    config_errors()
}

// Only consider surfaces on this compositor. Never signal by process name.
fn layers() -> Result<Vec<u32>> {
    let mut ids: Vec<u32> = hyprctl("layers")?
        .lines()
        .filter_map(|line| line.rsplit_once("pid: ")?.1.trim().parse().ok())
        .filter(|p| *p > 1)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ensure!(!ids.is_empty(), "could not identify session layer PIDs");
    Ok(ids)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Bar {
    Waybar,
    Raiden,
}

fn identify(pid: u32, root: &Path) -> Result<Option<Bar>> {
    let proc = PathBuf::from(format!("/proc/{pid}"));
    let Ok(exe) = fs::read_link(proc.join("exe")) else {
        return Ok(None);
    };
    let Some(name) = exe.file_name().and_then(|x| x.to_str()) else {
        return Ok(None);
    };
    if !matches!(name, "waybar" | "ironbar")
        || proc.metadata()?.uid() != fs::metadata("/proc/self")?.uid()
    {
        return Ok(None);
    }
    let raw = fs::read(proc.join("cmdline"))?;
    let args: Vec<_> = raw
        .strip_suffix(&[0])
        .unwrap_or(&raw)
        .split(|b| *b == 0)
        .skip(1)
        .collect();
    if name == "waybar" {
        ensure!(
            args.is_empty(),
            "Waybar uses custom arguments. Refusing to replace it"
        );
        return Ok(Some(Bar::Waybar));
    }
    let config = root.join("bar.toml");
    let css = root.join("bar.css");
    ensure!(
        args == [
            b"-c".as_slice(),
            config.as_os_str().as_encoded_bytes(),
            b"-t",
            css.as_os_str().as_encoded_bytes()
        ],
        "a different Ironbar configuration is running"
    );
    Ok(Some(Bar::Raiden))
}

fn current(root: &Path, kind: Bar) -> Result<Option<u32>> {
    let mut found = None;
    for pid in layers()? {
        if identify(pid, root)? == Some(kind) {
            ensure!(
                found.is_none(),
                "multiple {kind:?} processes on this display"
            );
            found = Some(pid);
        }
    }
    Ok(found)
}

fn ready(pid: u32, kind: Bar, root: &Path) -> Result<bool> {
    Ok(layers()?.contains(&pid)
        && identify(pid, root)? == Some(kind)
        && (kind == Bar::Waybar
            || Command::new("ironbar")
                .args(["bar", "raiden", "get-visible"])
                .output()
                .is_ok_and(|o| o.status.success() && o.stdout.trim_ascii() == b"true")))
}

fn launch(root: &Path, kind: Bar) -> Result<Child> {
    let mut cmd = match kind {
        Bar::Waybar => Command::new("waybar"),
        Bar::Raiden => crate::bar(root)?,
    };
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .with_context(|| format!("starting {kind:?}"))
}

fn switch_bars(root: &Path, desired: Bar) -> Result<()> {
    let old = if desired == Bar::Raiden {
        Bar::Waybar
    } else {
        Bar::Raiden
    };
    let previous = current(root, old)?;
    let mut started = None;
    let handoff = (|| -> Result<()> {
        let pid = if let Some(pid) = current(root, desired)? {
            pid
        } else {
            if desired == Bar::Raiden {
                ensure!(
                    !Command::new("ironbar")
                        .arg("ping")
                        .output()?
                        .status
                        .success(),
                    "another Ironbar session is active"
                );
            }
            started.insert(launch(root, desired)?).id()
        };
        for _ in 0..50 {
            if let Some(child) = started.as_mut() {
                ensure!(
                    child.try_wait()?.is_none(),
                    "{desired:?} exited during startup"
                );
            }
            if ready(pid, desired, root)? {
                if let Some(previous) = previous {
                    ensure!(
                        current(root, old)? == Some(previous),
                        "previous bar changed during switch"
                    );
                    ensure!(
                        Command::new("kill")
                            .args(["-TERM", &previous.to_string()])
                            .status()?
                            .success(),
                        "could not stop the previous bar"
                    );
                }
                return Ok(());
            }
            thread::sleep(Duration::from_millis(100));
        }
        bail!("{desired:?} did not show a bar within five seconds")
    })();
    if handoff.is_err()
        && let Some(mut child) = started
    {
        let _ = child.kill();
        let _ = child.wait();
    }
    handoff
}

fn apply(changes: &[Edit], state: &Path, root: &Path, lua: &Path, target: Bar) -> Result<()> {
    fs::create_dir_all(state)?;
    let lock = fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(state.join("switch.lock"))?;
    lock.try_lock().context("another switch is running")?;
    if changes.is_empty() {
        return switch_bars(root, target);
    }
    let backup = tempfile::Builder::new()
        .prefix("desktop-")
        .tempdir_in(state)?
        .keep();
    fs::set_permissions(
        &backup,
        <fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o700),
    )?;
    for edit in changes {
        edit.save(&backup)?;
    }
    println!("Backups in {}", backup.display());
    let mut count = 0;
    let result = (|| -> Result<()> {
        for edit in changes {
            edit.apply(false)?;
            count += 1;
        }
        reload(lua)?;
        switch_bars(root, target)
    })();
    if let Err(problem) = result {
        let mut restored = true;
        for edit in changes[..count].iter().rev() {
            if let Err(err) = edit.apply(true) {
                eprintln!("Could not restore {} ({err})", edit.path.display());
                restored = false;
            }
        }
        if !restored || reload(lua).is_err() {
            bail!("{problem:#}. Check the backups in {}", backup.display());
        }
        return Err(problem.context("previous configuration restored"));
    }
    Ok(())
}

pub fn run(op: &str, dry: bool) -> Result<()> {
    let home = PathBuf::from(env::var_os("HOME").context("HOME is required")?);
    let xdg = |key: &str, fallback: &str| {
        env::var_os(key)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(fallback))
    };
    let config = xdg("XDG_CONFIG_HOME", ".config");
    let root = config.join("raiden");
    ensure!(
        crate::config::directory()? == root,
        "switching requires the default profile. Unset RAIDEN_CONFIG_DIR"
    );
    let executable = env::current_exe()?;
    // The user-local launcher also supplies private Ironbar and Nu binaries.
    let shim = home.join(".local/bin/raiden");
    let binary = if executable == home.join(".local/share/raiden/raiden") && shim.is_file() {
        shim
    } else {
        executable
    };
    let binary = binary.to_str().context("binary path is not valid UTF-8")?;
    let enable = op == "switch";
    let changes = plan::edits(&config, binary, enable)?;
    if op == "status" {
        println!(
            "Configured desktop: {}",
            if changes.is_empty() {
                "original"
            } else {
                "Raiden (managed directives present)"
            }
        );
        return Ok(());
    }
    let target = if enable { Bar::Raiden } else { Bar::Waybar };
    if enable {
        crate::check(&root)?;
        ensure!(
            root.join("nushell/config.nu").is_file(),
            "run raiden init to install the Nushell profile"
        );
        for tool in ["nu", "kitty"] {
            ensure!(
                Command::new(tool)
                    .arg("--version")
                    .output()
                    .is_ok_and(|o| o.status.success()),
                "missing {tool}"
            );
        }
    }
    println!("Target bar: {target:?}");
    for edit in &changes {
        println!("Update {}", edit.path.display());
    }
    if dry {
        println!("Preview only. No desktop changes.");
        return Ok(());
    }
    if !enable && changes.is_empty() {
        println!("Already restored.");
        return Ok(());
    }
    config_errors()?;
    let state = xdg("XDG_STATE_HOME", ".local/state").join("raiden");
    apply(
        &changes,
        &state,
        &root,
        &config.join("hypr/hyprland.lua"),
        target,
    )?;
    println!("Using {target:?}. Open a new Kitty window to use the selected shell.");
    Ok(())
}
