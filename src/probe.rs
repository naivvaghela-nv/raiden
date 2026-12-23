use std::{
    env,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Stdio},
};

pub(crate) fn available(name: &str) -> bool {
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
pub(crate) fn probe(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new("/usr/bin/timeout")
        .args(["-k", "1s", "2s", program])
        .args(args)
        .env("LC_ALL", if program == "nmcli" { "C.UTF-8" } else { "C" })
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
