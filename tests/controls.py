"""Exercise the shipped panel commands and Nushell shortcuts with fake clients."""
import os
from pathlib import Path
import pty
from shutil import which
from subprocess import run
from tempfile import TemporaryDirectory
import tomllib

binary = Path("target/release/raiden").resolve()
nu = which("nu")
assert nu

with TemporaryDirectory() as tmp:
    profile = Path(tmp)
    env = {"PATH": tmp, "HOME": str(Path.home()), "RAIDEN_CONFIG_DIR": tmp,
           "RAIDEN_EXE": str(binary)}
    run([binary, "init"], env=env, capture_output=True, check=True)
    actions = tomllib.loads((profile / "raiden.toml").read_text())["actions"]
    config = profile / "nushell"
    marker = profile / "invoked"

    def client(name):
        exe = profile / name
        exe.write_text('#!/bin/sh\n[ "$#" = 0 ] || exit 1\necho ' + name + ' > "$RAIDEN_CONFIG_DIR/invoked"\n')
        exe.chmod(0o755)

    def verify(args, name):
        marker.write_text("")
        master, slave = pty.openpty()
        try:
            run(args, stdin=slave, stdout=slave, env=env, timeout=5, check=True)
            assert marker.read_text().strip() == name, args
        finally:
            os.close(slave)
            os.close(master)

    for control, name in [("network", "nmtui"), ("bluetooth", "bluetoothctl"),
                          ("bluetooth", "bluetui")]:
        client(name)
        assert any(a["command"] == ["kitty", "@raiden", control] for a in actions)
        verify([binary, control], name)
        verify([nu, "--config-home", config, "--config", config / "config.nu",
                "-c", f"rd {control}"], name)
    print("Network and Bluetooth dispatch passed")
