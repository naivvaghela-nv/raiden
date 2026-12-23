# Configure Raiden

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

### Command correction

Raiden uses selected [TheFuck](https://github.com/nvbn/thefuck) rules and its spelling matcher in Nushell. On Arch, install `thefuck` and `nushell` during a full upgrade. Run `raiden init` to create missing files. Existing users can merge the correction section from [config.nu](../config/nushell/config.nu) into their profile after backing it up. Start a new `raiden term` session.

1. Try `gti --version`. Unknown commands can show a spelling hint.
2. Type `fuck` or `rd fix`. The replacement appears on the editable command line.
3. Review it and press Enter to run it, or Ctrl+C to cancel.

The helper checks the previous command from the current session. It preserves arguments and handles common executable typos, Git, Cargo and Raiden subcommands, `cs`, `sl` and `cd..`. It skips multiline commands, pipelines and redirects. It never runs the input to capture errors or automatically accepts a suggestion. This is a limited adapter. Rules that require replaying a failed command are excluded. To disable it, remove the correction section of your Raiden profile or restore your prior copy.

## Customize

Raiden reads `$XDG_CONFIG_HOME/raiden`, normally `~/.config/raiden`. Set `RAIDEN_CONFIG_DIR` to try a separate profile. Run `raiden init` to create missing files. It preserves edits to existing files.

| File | Purpose |
| --- | --- |
| [bar.toml](../config/bar.toml) | Native Ironbar modules, edges, margins, clock format and workspace favorites |
| [bar.css](../config/bar.css) | Bar, workspace, calendar and popup styling |
| [raiden.toml](../config/raiden.toml) | Favorite desktop IDs, panel actions, width and visible rows |
| [launcher.css](../config/launcher.css) | Search, tabs, results and keyboard hints |
| [nushell/config.nu](../config/nushell/config.nu) | Prompt, history, completions and desktop shortcuts |
| [palette.css](../config/palette.css) | Colors and fonts |

Launcher changes apply the next time it opens. Keep the bar name `raiden`. Run `raiden check` to validate the TOML and stylesheet paths with Ironbar, then `raiden reload` from another terminal in the same session. GTK parses the styles when the UI opens. Only run profiles you trust. Ironbar modules can run commands.

## Optional Matugen colors

Back up your palette before enabling automatic generation. Copy [matugen.css](../integrations/matugen.css) to `~/.config/matugen/templates/raiden.css` and add this entry to your Matugen config.

```toml
[templates.raiden]
input_path = "~/.config/matugen/templates/raiden.css"
output_path = "~/.config/raiden/palette.css"
```

Generate your theme as usual. Reopen the launcher and restart the bar with Ctrl+C and `raiden start`. Ironbar 0.19.1 watches the main stylesheet and can miss changes to an imported palette on reload. To revert, remove the template entry and restore your saved palette.

## Optional Hyprland startup

The [Lua startup snippet](../integrations/hyprland.lua) is for Hyprland 0.57+. Put the binary on your session PATH first. Use this only for a standalone bar. If you used `raiden switch`, skip this snippet. After testing manually, you can add the snippet to your Lua configuration. If you already start a bar on login, choose which startup line to keep. The snippet adds no keybindings. To revert, restore your previous startup lines.
