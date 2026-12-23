# Install on Arch Linux

Raiden is early software. Use a regular user account and a working Hyprland session. The launcher can run on its own with a compatible Wayland layer shell.

## Dependencies

| Capability | Packages or tools |
| --- | --- |
| Build | `base-devel`, `git`, stable `rust` (1.89+), `gtk4` (4.16+), `gtk4-layer-shell` |
| Bar | `ironbar` with workspaces, clock, volume, battery and notifications |
| Audio, notifications and media | `pipewire-pulse`, `wireplumber`, `swaync`, `playerctl` |
| Files | `yazi` and `kitty` for the launcher action |
| Terminal | `nushell`, `kitty`, optional `thefuck` for corrections |
| Network controls | `networkmanager` with NetworkManager running, `kitty` for Wi-Fi credential prompts and advanced controls |
| Bluetooth controls | `bluez`, `bluez-utils`, the Bluetooth service, a pairing agent and optional `bluetui` |
| Desktop switch | Hyprland 0.57 Lua, an existing Waybar setup, Kitty, Nushell and the [supported directives](switch.md) |
| Appearance | `ttf-jetbrains-mono-nerd` for the default icons and optional Matugen |

Install the packages you need during a full Arch system upgrade. See [Arch system maintenance](https://wiki.archlinux.org/title/System_maintenance) before updating. Avoid partial upgrades.

## Build and try

```sh
git clone https://github.com/naivvaghela-nv/raiden.git
cd raiden
cargo build --release --locked
./target/release/raiden init
./target/release/raiden check
./target/release/raiden apps
```

Run `./target/release/raiden start` to preview the bar. Waybar stays active during this preview. Press Ctrl+C to close the extra bar. Start SwayNC before the bar if you use notifications.

## Install for your account

Choose a permanent executable path before using the desktop switch. For a fresh installation with Cargo, add `~/.local/bin` to your session PATH and run the following from the checkout.

```sh
cargo install --locked --path . --root "$HOME/.local"
raiden --version
raiden switch --dry-run
```

If you already have a custom launcher at that path, keep it and update its backing executable instead. The example assumes Ironbar and Nushell are on PATH.

## Troubleshooting

- **Missing GTK library during build** — Check `pkg-config --modversion gtk4 gtk4-layer-shell-0`.
- **Missing controls** — Check whether each configured executable is available on PATH. Check that SwayNC is running.
- **Switch rejected** — Compare your layout with the [supported lines](switch.md). You can run the bar and launcher separately on other layouts.
- **Palette unchanged** — Reopen the launcher. For a standalone bar, restart it after editing imported CSS.
- **Return to the old desktop** — Run `raiden restore` while the executable is still available. Existing terminal windows keep their current shell. For a preview, Ctrl+C and `exit` are enough.
