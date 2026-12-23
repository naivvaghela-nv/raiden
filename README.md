# Raiden

A configurable Rust desktop shell for Arch Linux and Hyprland. Raiden uses [Ironbar](https://github.com/JakeStanger/ironbar) for workspaces, a calendar, audio, battery and SwayNC. The bar runs in the foreground. Raiden hands off to Ironbar after validation, so there is no second background supervisor.

| Default | Matugen |
| --- | --- |
| ![Raiden controls with golden accents](docs/default.png) | ![Raiden controls with a mint palette](docs/mint.png) |

## Switch an existing desktop

After installing Raiden and initializing a profile, run `raiden switch` to change the bar, launcher and new Kitty sessions. Preview with `raiden switch --dry-run` and undo with `raiden restore`. See the [supported Hyprland layout and recovery guide](docs/switch.md).

## Try it

Build with stable Rust (1.89 or newer), Cargo, a system linker, pkg-config, GTK 4.16+ and gtk4-layer-shell. Install Ironbar with the clock, workspaces, battery, volume and notifications modules. The examples use JetBrainsMono Nerd Font, PipeWire with PulseAudio compatibility and SwayNC.

```sh
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
raiden init
raiden check
raiden start
```

Run from a Wayland session. Stop the bar with Ctrl+C. Starting Raiden alongside Waybar adds another bar. Your compositor settings, shortcuts and login shell stay as they are.

## Launcher and controls

Click the bolt or run `raiden apps`. Search by name or type a few letters in order. For example, `ffx` matches Firefox. The gear or `raiden panel` opens audio, media, notification and reload actions. Both commands work without the bar. The picker exits after use and discovers applications only when the Applications tab opens.

| Input | Action |
| --- | --- |
| Tab | Switch between applications and controls |
| ↑ / ↓ or scroll | Move through results |
| Enter or click | Run the selected item |
| Escape or click outside | Close |

The default controls use `wpctl`, `playerctl` and `swaync-client`. You can replace or reorder them in `raiden.toml`. Commands use an executable followed by literal arguments. The special argument `@raiden` resolves to the running binary.

```toml
[[actions]]
name = "Open files"
icon = "folder-symbolic"
command = ["dolphin"]
```

## Terminal

With [Nushell](https://www.nushell.sh/) installed, run `raiden term` in your terminal. The first control opens it in Kitty. This is an optional Nushell profile with a short prompt, fuzzy completions and separate SQLite history. Type `exit` to return to your usual shell. You can leave Zsh as your login shell.

Inside the profile, use `rd apps`, `rd panel`, `rd check` or `rd reload`. Use `rd config` to change into the current profile directory. Keep any local history files out of version control.

## Customize

Raiden reads `$XDG_CONFIG_HOME/raiden`, normally `~/.config/raiden`. Set `RAIDEN_CONFIG_DIR` to try a separate profile. Run `raiden init` to create missing files. It preserves edits to existing files.

| File | Purpose |
| --- | --- |
| [bar.toml](config/bar.toml) | Native Ironbar modules, edges, margins, clock format and workspace favorites |
| [bar.css](config/bar.css) | Bar, workspace, calendar and popup styling |
| [raiden.toml](config/raiden.toml) | Favorite desktop IDs, panel actions, width and visible rows |
| [launcher.css](config/launcher.css) | Search, tabs, results and keyboard hints |
| [nushell/config.nu](config/nushell/config.nu) | Prompt, history, completions and desktop shortcuts |
| [palette.css](config/palette.css) | Colors and fonts |

Launcher changes apply the next time it opens. Keep the bar name `raiden`. Run `raiden check` to validate the TOML and stylesheet paths with Ironbar, then `raiden reload` from another terminal in the same session. GTK parses the styles when the UI opens. Only run profiles you trust. Ironbar modules can run commands.

## Optional Matugen colors

Back up your palette before enabling automatic generation. Copy [matugen.css](integrations/matugen.css) to `~/.config/matugen/templates/raiden.css` and add this entry to your Matugen config.

```toml
[templates.raiden]
input_path = "~/.config/matugen/templates/raiden.css"
output_path = "~/.config/raiden/palette.css"
```

Generate your theme as usual. Reopen the launcher and restart the bar with Ctrl+C and `raiden start`. Ironbar 0.19.1 watches the main stylesheet and can miss changes to an imported palette on reload. To revert, remove the template entry and restore your saved palette.

## Optional Hyprland startup

The [Lua startup snippet](integrations/hyprland.lua) is for Hyprland 0.57+. Put the binary on your session PATH first. After testing manually, you can add the snippet to your Lua configuration. If you already start a bar on login, choose which startup line to keep. The snippet adds no keybindings. To revert, restore your previous startup lines.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

[MIT license](LICENSE)
