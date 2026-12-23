use crate::probe::{available, owns_name, probe};
use anyhow::{Context, Result, bail, ensure};
use std::{
    io::{self, IsTerminal},
    os::unix::process::CommandExt,
    process::Command,
};

#[derive(Clone, Copy)]
pub enum Control {
    Network,
    Bluetooth,
}

pub enum State {
    Ready,
    Inactive,
    Error,
    Unavailable,
}

impl Control {
    pub fn label(self) -> &'static str {
        match self {
            Self::Network => "Network",
            Self::Bluetooth => "Bluetooth",
        }
    }

    // Only return fixed strings. Neither device identities nor service output
    // should end up in reports shared while troubleshooting.
    pub fn status(self) -> (State, &'static str) {
        use State::*;
        let (bus_name, inactive) = match self {
            Self::Network => (
                "org.freedesktop.NetworkManager",
                "NetworkManager inactive. Check systemctl status NetworkManager",
            ),
            Self::Bluetooth => (
                "org.bluez",
                "BlueZ inactive. Check systemctl status bluetooth",
            ),
        };
        match owns_name("--system", bus_name) {
            None => return (Unavailable, "System bus unavailable. Check busctl --system"),
            Some(false) => return (Error, inactive),
            Some(true) => {}
        }
        match self {
            Self::Network if !available("nmcli") => (Error, "Missing nmcli. Check networkmanager"),
            Self::Network => match probe("nmcli", &["-g", "STATE", "general"]).as_deref() {
                Some("connected") => (Ready, "NetworkManager reports connected"),
                Some("connected (local only)") => {
                    (Inactive, "NetworkManager reports local access only")
                }
                Some("connected (site only)") => {
                    (Inactive, "NetworkManager reports site access only")
                }
                Some("disconnected") => (
                    Inactive,
                    "NetworkManager reports disconnected. Run raiden network",
                ),
                Some("connecting") => (Inactive, "NetworkManager is connecting"),
                Some("disconnecting") => (Inactive, "NetworkManager is disconnecting"),
                Some("asleep") => (Inactive, "Networking is disabled. Check nmcli networking"),
                _ => (Error, "Cannot read network state. Check nmcli general"),
            },
            Self::Bluetooth if !available("bluetoothctl") => {
                (Error, "Missing bluetoothctl. Check bluez-utils")
            }
            Self::Bluetooth => {
                let output = probe("bluetoothctl", &["show"]).unwrap_or_default();
                match output
                    .lines()
                    .find_map(|line| line.trim().strip_prefix("Powered: "))
                {
                    Some("yes") => (Ready, "BlueZ adapter powered on"),
                    Some("no") => (
                        Inactive,
                        "Bluetooth is off. Check rfkill or run raiden bluetooth",
                    ),
                    _ => (
                        Error,
                        "No responsive adapter. Check bluetoothctl list and rfkill",
                    ),
                }
            }
        }
    }

    pub fn print_status(self) -> Result<()> {
        let (state, detail) = self.status();
        match state {
            State::Error | State::Unavailable => bail!("{detail}"),
            State::Ready | State::Inactive => println!("{} • {detail}", self.label()),
        }
        Ok(())
    }

    pub fn open(self) -> Result<()> {
        ensure!(
            io::stdin().is_terminal() && io::stdout().is_terminal(),
            "Use a terminal for controls or run raiden {} status",
            self.label().to_ascii_lowercase()
        );
        let program = match self {
            Self::Network if available("nmtui") => "nmtui",
            Self::Network => bail!("Missing nmtui. Check the networkmanager package"),
            Self::Bluetooth if available("bluetui") => "bluetui",
            Self::Bluetooth if available("bluetoothctl") => {
                eprintln!("Bluetui unavailable. Opening bluetoothctl. Type help or quit.");
                "bluetoothctl"
            }
            Self::Bluetooth => bail!("Check the bluetui or bluez-utils package"),
        };
        Err(Command::new(program).exec()).with_context(|| format!("cannot open {program}"))
    }
}
