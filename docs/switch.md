# Switch a Hyprland desktop

Run these commands from your normal account inside Hyprland. Install Raiden at a stable path and run `raiden init` once before switching. New sessions will use the same executable path.

```sh
raiden switch --dry-run
raiden switch
```

The preview lists affected files. The second command applies the change now and at future logins.

| Component | With Raiden | After `raiden restore` |
| --- | --- | --- |
| Bar | Ironbar with the Raiden profile | Waybar |
| Existing launcher key | Raiden application search | Original Rofi or Walker command |
| New Kitty windows | Raiden’s Nushell profile | Original Kitty shell |
| Desktop controls | Gear button or `raiden panel` | Original controls remain available |

Use `raiden status` to inspect the configuration. Open a **new Kitty window** to try the terminal. Existing shells and the system login shell are untouched. SwayNC still serves notifications. Wallpaper tools, locks, power actions, other shortcuts and the optional Matugen color integration stay as configured.

## Supported layout

This first adapter targets Hyprland 0.57 Lua configurations that define a menu variable, use it for a launcher binding and start Waybar directly. It recognizes these lines with optional indentation.

```lua
local menu = "rofi -show drun"
-- Inside your existing hyprland.start callback
hl.exec_cmd("pgrep -x waybar >/dev/null || waybar")
```

The alternatives `local menu = "walker"` and `hl.exec_cmd("waybar")` also work. Kitty must have one explicit `shell` line. The same applies to `matugen/templates/kitty.conf` if present. The adapter expects regular files and the default Raiden profile. It refuses ambiguous directives, custom Waybar arguments and unrelated Ironbar sessions. Do not combine the switch with a second bar autostart snippet.

## Recovery

```sh
raiden restore --dry-run
raiden restore
```

The switch preserves original directives in comments. Restore uses those comments so unrelated edits survive. If you change a managed directive manually, review the corresponding comment before trying again.

Both operations save copies of affected files to a private folder under `$XDG_STATE_HOME/raiden` (usually `~/.local/state/raiden`). Raiden checks the Lua configuration, reloads Hyprland and waits for the new bar to appear before signaling the old one. If validation or startup fails, it attempts to restore the previous files and reload them.

If Hyprland cannot start, use a TTY to compare the original backup from the switch with the active files. The backup names are `hyprland.lua`, `kitty.conf` and, if present, `kitty-template.conf`. Their destinations under your configuration directory are `hypr/hyprland.lua`, `kitty/kitty.conf` and `matugen/templates/kitty.conf`. Save any subsequent edits before restoring. Run `Hyprland --verify-config` to check the repaired configuration.
