# Cronos sessions

Open **Terminal multiplexer** in Controls, run `raiden cronos create demo`, or type `rd cronos` in a regular Raiden terminal. New panes run the isolated Nushell profile. A plain `raiden term` remains available for short sessions. Run the standalone `cronos` binary directly for your login shell.

Press Ctrl+B, release it, then use a key below.

| Key | Action |
| --- | --- |
| `\|` or `-` | Add a pane. The latest split arranges all panes in columns or rows. |
| o / Tab / p | Focus next / next / previous |
| z | Zoom the focused pane or restore the layout |
| [ / ] | Scroll half a screen back or forward |
| x | Close the current pane |
| d | Detach while leaving shells running |
| k | End the entire session |
| Ctrl+B | Send Ctrl+B to the shell |

Use `raiden cronos list` from a second terminal, then `raiden cronos attach demo` or use the numeric session ID. The same target syntax works for `raiden cronos kill demo`. Duplicate names require the ID. Close panes with `exit` for a graceful shutdown. Closing the last pane ends the session.

This Linux implementation follows the [original Cronos project](https://github.com/naivvaghela-nv/terminal-multiplexer). Each Rust session has a private socket under the user's runtime directory, with one attached client at a time. It supports eight panes, 1,000 scrollback lines per pane and a 200 × 600 cell viewport. Detached sessions block on activity. The parser tracks terminal cells and the renderer sends changed rows. Colors follow the terminal’s ANSI palette.

The Rust and C editions use separate sockets. Existing C sessions stay with their original client. Terminal applications requiring graphics protocols, mouse reporting or extended keyboard events may work better in plain Kitty. Closing a terminal leaves its session running until the last pane exits, the session is killed or the OS ends user processes.
