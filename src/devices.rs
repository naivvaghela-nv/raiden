// The panel runs these blocking calls on worker threads. Only the local panel
// receives SSIDs and device names. Doctor and status keep their own redaction.
use crate::{connectivity::Control, probe::probe};
use gtk::{
    gio,
    glib::{Variant, variant::ObjectPath},
};
use std::{
    collections::HashMap,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

type Outcome<T> = Result<T, &'static str>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Wifi {
        bssid: String,
        interface: String,
        active: bool,
    },
    Bluetooth {
        path: String,
        method: &'static str,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub detail: String,
    pub connected: bool,
    pub action: Action,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub summary: String,
    pub rows: Vec<Row>,
    pub can_scan: bool,
}

fn title(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(100)
        .collect()
}

// nmcli's terse mode quotes both colons and backslashes with a backslash.
fn access_point(line: &str) -> Option<Row> {
    let mut fields = vec![String::new()];
    let mut escaped = false;
    for c in line.chars() {
        if escaped {
            fields.last_mut()?.push(c);
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == ':' {
            fields.push(String::new());
        } else {
            fields.last_mut()?.push(c);
        }
    }
    let [used, bssid, ssid, signal, security, interface] = fields.as_slice() else {
        return None;
    };
    let signal = signal.parse::<u8>().ok()?;
    if escaped
        || signal > 100
        || !matches!(used.trim(), "" | "*")
        || bssid.len() != 17
        || !bssid
            .split(':')
            .all(|v| v.len() == 2 && v.bytes().all(|c| c.is_ascii_hexdigit()))
        || interface.is_empty()
        || interface.starts_with('-')
        || interface.chars().any(char::is_control)
    {
        return None;
    }
    let name = title(ssid);
    if name.trim().is_empty() {
        return None;
    }
    let active = used.trim() == "*";
    let security = match security.as_str() {
        "" | "--" => "Open",
        v => v,
    };
    let state = if active { "Connected  ·  " } else { "" };
    Some(Row {
        name,
        detail: format!(
            "{state}{signal}%  ·  {}  ·  {}",
            title(security),
            &bssid[9..]
        ),
        connected: active,
        action: Action::Wifi {
            bssid: bssid.clone(),
            interface: interface.clone(),
            active,
        },
    })
}

fn wifi() -> Outcome<Snapshot> {
    let disabled =
        probe("nmcli", &["radio", "wifi"]).ok_or("NetworkManager unavailable")? != "enabled";
    if disabled {
        return Ok(Snapshot {
            summary: "Wi-Fi is off or unavailable".into(),
            rows: vec![],
            can_scan: false,
        });
    }
    let list = probe(
        "nmcli",
        &[
            "-t",
            "-f",
            "IN-USE,BSSID,SSID,SIGNAL,SECURITY,DEVICE",
            "device",
            "wifi",
            "list",
            "--rescan",
            "no",
        ],
    )
    .ok_or("Cannot read Wi-Fi networks")?;
    let mut rows: Vec<_> = list.lines().filter_map(access_point).collect();
    rows.sort_by_key(|r| !r.connected);
    let summary = match rows.first().filter(|r| r.connected) {
        Some(r) => format!("Connected to {}", r.name),
        None => format!("{} visible access points", rows.len()),
    };
    Ok(Snapshot {
        summary,
        rows,
        can_scan: true,
    })
}

type Properties = HashMap<String, Variant>;
type Objects = HashMap<ObjectPath, HashMap<String, Properties>>;
const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";

fn bus() -> Outcome<gio::DBusConnection> {
    gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE)
        .map_err(|_| "System bus unavailable")
}

fn call(
    bus: &gio::DBusConnection,
    path: &str,
    interface: &str,
    method: &str,
    timeout: i32,
) -> Result<Variant, gtk::glib::Error> {
    bus.call_sync(
        Some("org.bluez"),
        path,
        interface,
        method,
        None,
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        timeout,
        gio::Cancellable::NONE,
    )
}

fn objects(bus: &gio::DBusConnection) -> Outcome<Objects> {
    call(
        bus,
        "/",
        "org.freedesktop.DBus.ObjectManager",
        "GetManagedObjects",
        3000,
    )
    .ok()
    .and_then(|v| v.get::<(Objects,)>())
    .map(|o| o.0)
    .ok_or("Cannot reach BlueZ. Check the Bluetooth service.")
}

fn flag(props: &Properties, name: &str) -> bool {
    props
        .get(name)
        .and_then(Variant::get::<bool>)
        .unwrap_or(false)
}

fn adapters(objects: &Objects) -> Vec<&ObjectPath> {
    objects
        .iter()
        .filter_map(|(k, v)| flag(v.get(ADAPTER)?, "Powered").then_some(k))
        .collect()
}

fn bluetooth(objects: &Objects) -> Snapshot {
    let adapters = adapters(objects);
    let mut rows = Vec::new();
    for (path, interfaces) in objects {
        let Some(device) = interfaces.get(DEVICE) else {
            continue;
        };
        if !adapters
            .iter()
            .any(|a| path.starts_with(&format!("{}/", a.as_str())))
        {
            continue;
        }
        let connected = flag(device, "Connected");
        let paired = flag(device, "Paired");
        let (state, method) = if connected {
            ("Connected", "Disconnect")
        } else if paired {
            ("Paired", "Connect")
        } else {
            ("Unpaired", "Pair")
        };
        let name = device
            .get("Alias")
            .and_then(Variant::str)
            .map(title)
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| "Bluetooth device".into());
        let id = device
            .get("Address")
            .and_then(Variant::str)
            .and_then(|s| s.get(9..))
            .map(title)
            .unwrap_or_default();
        rows.push(Row {
            name,
            connected,
            detail: format!("{state}  ·  {id}"),
            action: Action::Bluetooth {
                path: path.as_str().into(),
                method,
            },
        });
    }
    rows.sort_by(|a, b| b.connected.cmp(&a.connected).then(a.name.cmp(&b.name)));
    let summary = if adapters.is_empty() {
        "No powered Bluetooth adapter".into()
    } else {
        format!(
            "{} connected  ·  {} known devices",
            rows.iter().filter(|r| r.connected).count(),
            rows.len()
        )
    };
    Snapshot {
        summary,
        rows,
        can_scan: !adapters.is_empty(),
    }
}

pub fn read(control: Control) -> Outcome<Snapshot> {
    match control {
        Control::Network => wifi(),
        Control::Bluetooth => Ok(bluetooth(&objects(&bus()?)?)),
    }
}

pub fn scan(control: Control) -> Outcome<&'static str> {
    match control {
        Control::Network => {
            probe("nmcli", &["device", "wifi", "rescan"])
                .ok_or("Scan failed. Check Wi-Fi power and permissions.")?;
            thread::sleep(Duration::from_secs(2));
        }
        Control::Bluetooth => {
            let bus = bus()?;
            let objects = objects(&bus)?;
            let started: Vec<_> = adapters(&objects)
                .into_iter()
                .filter(|a| call(&bus, a, ADAPTER, "StartDiscovery", 3000).is_ok())
                .collect();
            if started.is_empty() {
                return Err("Discovery unavailable. Check Bluetooth power.");
            }
            thread::sleep(Duration::from_secs(8));
            for a in started {
                let _ = call(&bus, a, ADAPTER, "StopDiscovery", 3000);
            }
        }
    }
    Ok("Scan complete")
}

impl Action {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Wifi { active: true, .. } => "Disconnect",
            Self::Wifi { .. } => "Connect",
            Self::Bluetooth { method, .. } => method,
        }
    }
    pub fn run(&self) -> Outcome<&'static str> {
        match self {
            Self::Wifi {
                bssid,
                interface,
                active,
            } => {
                if !wifi()?.rows.iter().any(|row| &row.action == self) {
                    return Err("Network changed. Select it again.");
                }
                if *active {
                    probe("nmcli", &["--wait", "1", "device", "disconnect", interface])
                        .ok_or("Could not disconnect. Check network status.")?;
                } else {
                    // NetworkManager owns all credential prompts and storage.
                    let mut child = Command::new("kitty")
                        .args([
                            "--hold", "nmcli", "--ask", "device", "wifi", "connect", bssid,
                            "ifname", interface,
                        ])
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                        .map_err(|_| "Cannot open Kitty")?;
                    thread::spawn(move || {
                        let _ = child.wait();
                    });
                    return Ok("Follow the NetworkManager prompt in Kitty");
                }
            }
            Self::Bluetooth { path, method } => {
                let bus = bus()?;
                call(&bus, path, DEVICE, method, 60000).map_err(|_| {
                    if *method == "Pair" {
                        "Pairing failed. Check the pairing agent or use Advanced."
                    } else {
                        "Bluetooth request failed. Check the device."
                    }
                })?;
            }
        }
        Ok("Request completed")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gtk::glib::variant::ToVariant;

    #[test]
    fn wifi_uses_the_access_point_instead_of_untrusted_names() {
        let row = access_point(r"*:02\:11\:22\:33\:44\:55:Cafe\: A\\B:76:WPA2:wlan0").unwrap();
        assert_eq!(row.name, r"Cafe: A\B");
        assert!(row.connected);
        assert_eq!(
            row.action,
            Action::Wifi {
                bssid: "02:11:22:33:44:55".into(),
                interface: "wlan0".into(),
                active: true
            }
        );
        let idle = access_point(r" :02\:11\:22\:33\:44\:55:Guest:55::wlan0").unwrap();
        assert!(!idle.connected && idle.detail.contains("Open"));
        for bad in [
            r":02\:11\:22\:33\:44\:55::42:WPA2:wlan0",
            r":--help:Cafe:42:WPA2:wlan0",
            r":02\:11\:22\:33\:44\:55:Cafe:102:WPA2:wlan0",
            r":02\:11\:22\:33\:44\:55:Cafe:50:WPA2:--help",
        ] {
            assert!(access_point(bad).is_none());
        }
    }

    #[test]
    fn bluez_devices_follow_adapter_power_and_pairing_state() {
        let mut data = Objects::new();
        let adapter = ObjectPath::try_from("/org/bluez/hci0").unwrap();
        let device = ObjectPath::try_from("/org/bluez/hci0/dev_02_11_22_33_44_55").unwrap();
        data.entry(device.clone())
            .or_default()
            .entry(DEVICE.into())
            .or_default()
            .insert("Alias".into(), "Headphones".to_variant());
        assert!(bluetooth(&data).rows.is_empty());
        data.entry(adapter)
            .or_default()
            .entry(ADAPTER.into())
            .or_default()
            .insert("Powered".into(), true.to_variant());
        for (property, expected) in [
            ("Trusted", "Pair"),
            ("Paired", "Connect"),
            ("Connected", "Disconnect"),
        ] {
            data.get_mut(&device)
                .unwrap()
                .get_mut(DEVICE)
                .unwrap()
                .insert(property.into(), true.to_variant());
            let snapshot = bluetooth(&data);
            assert_eq!(snapshot.rows[0].action.label(), expected);
            assert_eq!(snapshot.rows[0].name, "Headphones");
        }
    }

    #[test]
    #[ignore = "requires a live NetworkManager and BlueZ session"]
    fn read_only_services() {
        let wifi = wifi().unwrap();
        let blue = bluetooth(&objects(&bus().unwrap()).unwrap());
        println!(
            "Wi-Fi rows {} • Bluetooth rows {}",
            wifi.rows.len(),
            blue.rows.len()
        );
    }
}
