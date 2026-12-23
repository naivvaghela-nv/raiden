"""Nushell bridge to TheFuck. Never replay input to manufacture stderr."""
import os
from pathlib import Path
import re
import shutil
import sys

# Optionally use a private Arch package extraction alongside the local binary.
local = Path.home() / ".local/share/raiden" / f"python{sys.version_info.major}.{sys.version_info.minor}"
if local.is_dir():
    sys.path.insert(0, str(local))
os.environ["TF_SHELL"] = "bash"  # Only split a single, validated command name.
try:
    from thefuck.rules import cd_cs, cd_parent, sl_ls
    from thefuck.types import Command
    from thefuck.utils import get_close_matches
except ImportError:
    sys.exit(3)

SUBCOMMANDS = {
    "git": "add bisect blame branch checkout cherry-pick clone commit config diff fetch grep init log merge mv pull push rebase remote reset restore revert rm show stash status switch tag version worktree",
    "cargo": "add build check clean clippy doc fetch fmt help init install new remove run search test tree update",
    "raiden": "apps bluetooth check cronos doctor files init network panel reload restore settings start status switch term uninstall",
}
COMMON = "git cd ls pwd mkdir cat python python3 cargo raiden npm pip pacman yay grep find echo clear touch mv cp ssh".split()
WORD = re.compile(r"[A-Za-z0-9_][A-Za-z0-9._+-]*")


def executables():
    for directory in os.get_exec_path():
        if not os.path.isabs(directory):
            continue
        try:
            with os.scandir(directory) as entries:
                for entry in entries:
                    if WORD.fullmatch(entry.name) and entry.is_file() and os.access(entry.path, os.X_OK):
                        yield entry.name
        except OSError:
            continue


def suggest(line):
    if len(line) > 4096 or any(ord(ch) < 32 for ch in line) or any(ch in line for ch in "|;`<>"):
        return None
    first, gap, rest = line.partition(" ")
    if not WORD.fullmatch(first):
        return None
    command = Command(first, "")
    for rule in (sl_ls, cd_cs, cd_parent):
        if rule.match(command):
            return rule.get_new_command(command) + gap + rest
    if first in SUBCOMMANDS and rest:
        sub, sep, args = rest.partition(" ")
        choices = SUBCOMMANDS[first].split()
        if sub in choices or not WORD.fullmatch(sub):
            return None
        match = get_close_matches(sub, choices, n=1, cutoff=0.66)
        if match:
            return first + gap + match[0] + sep + args
    if len(first) < 3 or shutil.which(first):
        return None
    common = [c for c in COMMON if sorted(c) == sorted(first)]
    candidates = set(executables()) | {"cd", "ls", "open", "help", "exit", "where"}
    best = get_close_matches(first, candidates.intersection(common), n=1)
    if not best:
        best = get_close_matches(first, candidates, n=1, cutoff=0.74)
    return best[0] + gap + rest if best else None


if __name__ == "__main__":
    suggestion = suggest(sys.stdin.read(4098).removesuffix("\n"))
    if suggestion:
        print(suggestion, end="")
