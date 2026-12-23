# Diagnose a desktop

Run `raiden doctor` from Kitty or a text console. Run `raiden doctor --json` for a machine-readable report on standard output. The same checks run in both modes.

| Result | Meaning |
| --- | --- |
| OK | The check passed. |
| WARN | An optional tool is missing, disabled or unreachable. |
| FAIL | A required profile check or a live Hyprland configuration check failed. The command exits with status 1. |
| SKIP | The environment does not support this check. |

The doctor checks TOML, required files, Ironbar validation, configured action programs, common static Hyprland bindings, the visible bar, audio, SwayNC, NetworkManager, BlueZ and desktop backups. It gives each external probe a two-second timeout. It never runs your actions, sources the Nushell profile, changes settings, reloads the compositor or makes internet requests. CSS presence is checked separately from GTK rendering.

Outside Hyprland, some live checks are skipped. Use `Hyprland --verify-config` to inspect Lua locally. A Wi-Fi connection does not establish internet access. An inactive service can be intentional.

Reports use fixed descriptions in place of raw logs, configuration contents, host paths, network names and device addresses. Review reports before sharing. The latest backup name refers to a directory under `$XDG_STATE_HOME/raiden` or `~/.local/state/raiden`. Check the [recovery guide](switch.md) before restoring. The restore command reverses managed directives, not system upgrades.
