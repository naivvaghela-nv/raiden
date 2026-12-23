"""Exercise the shipped Nushell profile without reading user history."""
import json
from pathlib import Path
from shutil import copytree
from subprocess import run
from tempfile import TemporaryDirectory

with TemporaryDirectory() as profile:
    folder = Path(profile) / "nushell"
    copytree("config/nushell", folder)
    result = run([
        "nu", "--config-home", folder, "--config", folder / "config.nu", "-c",
        """[ "gti status" "git statsu" "cs 'my files'" "sl" "cd.." "cargo buidl" "raiden doctro" "raiden netwrok status" "raiden bluetooh" "git status" "gti status; echo bad" ]
           | each {|line| rd suggest $line } | to json -r"""
    ], capture_output=True, text=True, check=True)
    actual = json.loads(result.stdout)
    assert actual == ["git status", "git status", "cd 'my files'", "ls", "cd ..",
                      "cargo build", "raiden doctor", "raiden network status", "raiden bluetooth", "", ""], actual
    print("Nushell corrections passed")
