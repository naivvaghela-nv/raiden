# How Raiden runs

The CLI dispatches one command per process. Starting the bar validates the active profile and replaces the CLI process with Ironbar. Clicking the launcher or controls button starts a new Raiden process. Its GTK window uses the Wayland overlay layer and closes after selection or Escape.

| Path | Responsibility |
| --- | --- |
| [src/main.rs](../../src/main.rs) | Parse commands, validate bar configuration and hand off to Ironbar or Nu |
| [src/config.rs](../../src/config.rs) | Read settings and embed defaults from [config](../../config) |
| [src/ui.rs](../../src/ui.rs) | Discover desktop applications with GIO and reuse visible GTK rows |
| [src/search.rs](../../src/search.rs) | Score exact matches, prefixes, words, substrings and ordered subsequences |
| [src/session.rs](../../src/session.rs) | Coordinate backups, configuration validation, bar handoff and rollback |
| [src/session/plan.rs](../../src/session/plan.rs) | Recognize and update supported directives while preserving other edits |
| [integrations](../../integrations) | Optional Hyprland Lua and Matugen templates |
| [tests](../../tests) | Exercise the switch in a disposable home with simulated desktop processes |

## Configuration lifecycle

`raiden init` creates only missing files. When changing embedded defaults, test with a new profile as well as an existing profile. Recompilation alone does not update existing user settings.

Applications launch through GIO. Actions use literal argument arrays. Ironbar configuration and Nushell profiles can execute commands. Never load an untrusted profile while inspecting a report.

## Session lifecycle

The switch builds a plan from the existing files. Before applying it, Raiden takes a lock and saves originals in a private state directory. It compares each file again before atomically replacing it. The compositor must accept the result and expose a layer from the replacement bar before Raiden signals the old process. Restore works from the original directives recorded alongside the new ones. Full backups are for manual recovery.

## Performance checks

Measure launcher and panel startup separately. Report the compositor, renderer, app count, sample size and whether the caches were warm. A Wayland buffer submission measures a different point in time from a visible frame. Check that no picker process remains after dismissal.
