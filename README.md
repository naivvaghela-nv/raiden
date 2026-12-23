<div align="center">

# ⚡ Raiden

**A Rust desktop shell for Hyprland on Arch Linux**

[Install](docs/install.md) · [Switch & restore](docs/switch.md) · [Configure](docs/configuration.md) · [Contribute](CONTRIBUTING.md) · [Changes](CHANGELOG.md)

</div>

Raiden brings your workspaces, applications, audio controls and notifications together. Use individual parts on demand or switch your bar, launcher and new Kitty windows together.

| Default palette | Matugen palette |
| :---: | :---: |
| ![Raiden controls with golden accents](docs/assets/default.png) | ![Raiden controls with mint accents](docs/assets/mint.png) |

## First run

Follow the [Arch installation guide](docs/install.md) to build Raiden and check dependencies. Then try the launcher without changing your desktop.

```sh
raiden init
raiden check
raiden apps
```

**Ready to switch?** Run `raiden switch` from a supported Hyprland session. It backs up your settings, keeps your existing keys and checks that the new bar appears. Preview with `raiden switch --dry-run`. Undo with `raiden restore`. Read the [compatible layouts and recovery procedure](docs/switch.md) first.

## Commands

| Command | What happens |
| --- | --- |
| `raiden start` | Run the [Ironbar](https://github.com/JakeStanger/ironbar) desktop bar in the foreground. Stop with Ctrl+C. |
| `raiden apps` | Search installed apps. Try `ffx` for Firefox. |
| `raiden panel` | Open controls, including native Wi-Fi and Bluetooth panels. Press Tab to switch to applications. |
| `raiden network panel` | View nearby Wi-Fi access points, request a scan, connect or disconnect. |
| `raiden bluetooth panel` | View known devices, request discovery, pair, connect or disconnect. |
| [`raiden network`](docs/configuration.md#network-and-bluetooth) | Manage connections in nmtui. Use `raiden network status` for a read-only check. |
| [`raiden bluetooth`](docs/configuration.md#network-and-bluetooth) | Manage devices in Bluetui or bluetoothctl. Use `raiden bluetooth status` to check adapter power. |
| `raiden settings` | Adjust launcher layout, wallpaper and sound or open Wi-Fi and Bluetooth controls. |
| `raiden uninstall` | Search removable Arch packages and review a single-package transaction. |
| [`raiden cronos`](docs/cronos.md) | Start a persistent Rust terminal session. Press Ctrl+B, then d to detach. |
| `raiden files` | Open [Yazi](https://yazi-rs.github.io/) here. The Files action opens it in Kitty. |
| `raiden term` | Open an isolated [Nushell](https://www.nushell.sh/) session. Use [`fuck` or `rd fix`](docs/configuration.md#command-correction) to edit a typo. Type `exit` to return. |
| `raiden reload` | Validate and reload the running Raiden bar. |
| [`raiden doctor`](docs/doctor.md) | Check the profile, desktop, services and recovery options. Add `--json` for scripts. |
| `raiden status` | Check which desktop configuration is selected. |

## Make it yours

Edit the TOML and CSS in `~/.config/raiden`. You can [reorder controls, pin apps and change colors](docs/configuration.md) without rebuilding. The launcher and controls exit after use. Ironbar runs the bar and SwayNC handles notifications.

## Project

- [Research on Arch onboarding and recovery](docs/research/arch-onboarding.md)
- [Architecture and source map](docs/development/architecture.md)
- [Contribution and testing guide](CONTRIBUTING.md)
- [Conduct](CODE_OF_CONDUCT.md) · [Security](SECURITY.md) · [MIT license](LICENSE)
