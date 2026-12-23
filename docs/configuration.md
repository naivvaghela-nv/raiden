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

## Settings

Open **Settings** from the launcher, controls or `rd settings`. Choose an image to run your executable `$XDG_CONFIG_HOME/hypr/apply-theme.sh` wallpaper hook with one local file path. This hook must be installed separately and should run Matugen. The audio buttons use WirePlumber to change the default device by five percentage points or toggle mute.

Set a launcher width and row count, then save. The editor preserves TOML comments, makes a `raiden.toml.before-*` backup next to the profile and refuses stale edits. To undo, restore the matching backup to `raiden.toml` and reopen the launcher.

## Files

**Files** opens [Yazi](https://yazi-rs.github.io/) in Kitty. Use `raiden files` or `rd files` to stay in your current terminal. Press `q` to return. Yazi reads its isolated profile from the `yazi` subdirectory of your Raiden profile. Reorder or remove `@files` in favorites to customize the shortcut. Other applications keep their system file associations.

## Network and Bluetooth

Open `raiden panel` and choose **Network settings and Wi-Fi** or **Bluetooth devices**. The native GTK windows also open directly with `raiden network panel` and `raiden bluetooth panel`. Press Escape to close. Choose **Advanced** to open the terminal manager in Kitty.

The windows read local state every five seconds while open. **Scan** requests a Wi-Fi rescan or eight seconds of Bluetooth discovery on powered adapters. Scanning is manual. A confirmation dialog defaults to Cancel before changing a connection or pairing. The panel displays nearby names and partial device addresses. Avoid sharing screenshots containing private details.

- **Wi-Fi** shows signal strength, security and a suffix to distinguish access points with the same name. **Connect** starts NetworkManager’s `nmcli --ask` in Kitty for the selected access point. Complete any credential prompts there. Raiden never handles the password. **Disconnect** takes the selected Wi-Fi interface offline. Use **Advanced** for hidden networks, saved profiles, Ethernet and more complex settings.
- **Bluetooth** reads devices directly from BlueZ. Select **Pair** and verify any code with your system’s [Bluetooth pairing agent](https://bluez.readthedocs.io/en/latest/device-api/). You may need to select **Connect** after pairing. If no agent is running, use **Advanced** for pairing. Closing the window does not undo a submitted request.

The terminal commands remain available from a text console.

| Command | Purpose |
| --- | --- |
| `raiden network` | Choose **Activate a connection** to join Wi-Fi or switch connections, or **Edit a connection** to manage saved profiles in [nmtui](https://networkmanager.pages.freedesktop.org/NetworkManager/NetworkManager/nmtui.html). |
| `raiden bluetooth` | Manage devices in [Bluetui](https://github.com/pythops/bluetui). If unavailable, Raiden opens the interactive BlueZ client `bluetoothctl`. Type `help` or `quit` there. |
| `raiden network status` | Read the NetworkManager state without making an internet request. |
| `raiden bluetooth status` | Check power on the default adapter without starting discovery. |

Raiden’s Nushell shortcuts are `rd network` and `rd bluetooth`. Both accept `status` or `panel`. Status checks use the same local queries as [doctor](doctor.md). They omit network and device names and addresses. Exit code 0 means the state was readable, including offline or powered off. Exit code 1 means the check failed. Interactive tools display local details and can change settings.

If you use a different network manager, replace the action in `raiden.toml` with your preferred tool. Existing profiles keep their settings during `raiden init`. Back up your profile and merge the new actions from [raiden.toml](../config/raiden.toml) and the connection styles at the end of [launcher.css](../config/launcher.css). Merge the shortcuts from [config.nu](../config/nushell/config.nu) if your profile lacks them.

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

Back up your Matugen config, palette and existing Yazi theme. Copy [matugen.css](../integrations/matugen.css) and [matugen-yazi.toml](../integrations/matugen-yazi.toml) to `~/.config/matugen/templates/raiden.css` and `raiden-yazi.toml` respectively. Create `~/.config/raiden/yazi` and merge [these entries](../integrations/matugen.toml) into your Matugen config once.

Run your usual wallpaper workflow. Open GTK windows watch the generated palette. The post-hook touches the main bar stylesheet so Ironbar sees the change to its import. Yazi reads its generated theme when launched. Terminal tools inherit the terminal palette. Map Kitty color 5 and 13 to Matugen primary, and 1 and 9 to error for the Nushell prompt. Reload Kitty colors in your wallpaper hook. Third-party programs that draw fixed colors can override those defaults.

To revert, restore your Matugen config, palette and any saved Yazi theme. Touch `bar.css` and restart terminal programs for the changes to appear.

## Optional Hyprland startup

The [Lua startup snippet](../integrations/hyprland.lua) is for Hyprland 0.57+. Put the binary on your session PATH first. Use this only for a standalone bar. If you used `raiden switch`, skip this snippet. After testing manually, you can add the snippet to your Lua configuration. If you already start a bar on login, choose which startup line to keep. The snippet adds no keybindings. To revert, restore your previous startup lines.

## Installed packages

Open **Settings → Installed packages**, `raiden uninstall` or `rd uninstall`. The list is based on `pacman -Qet` and excludes selected core packages. This includes eligible AUR packages installed through pacman. It does not cover Flatpaks, manually copied executables or packages with dependents.

Review checks a read-only pacman removal plan against the selected name and version. **Review in Kitty** opens a terminal for interactive sudo and pacman's final confirmation. Read the transaction carefully. Removing a driver or desktop tool can affect other programs even when the dependency check succeeds. Cancel there to keep it. No recursive removal or deletion of home-directory data is requested. Reopen the list to refresh it.
