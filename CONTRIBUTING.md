# Contributing to Raiden

Start with the [architecture guide](docs/development/architecture.md). Use the [issue forms](https://github.com/naivvaghela-nv/raiden/issues/new/choose) for bugs or feature ideas. For sensitive reports, read [Security](SECURITY.md) first.

## Make one focused change

1. Follow the [build instructions](docs/install.md) and create a branch from `main`.
2. Keep one subject per commit. Include its tests and documentation with it.
3. Run `scripts/check` at the repository root. It checks formatting, Clippy, unit tests, the isolated switch test and a release build. For the Nushell profile, also run `python3 tests/corrections.py` and `python3 tests/controls.py` with Nushell and TheFuck installed.
4. For UI changes, exercise both tabs, arrow keys, Enter, Escape and pointer dismissal in a Wayland session. Attach cropped screenshots without personal content.
5. Explain the change, test environment and any migration or rollback steps in your pull request.

Use `RAIDEN_CONFIG_DIR` for disposable profiles when testing ordinary commands. The desktop switch always uses the default profile. Its integration test supplies a separate home and dummy bars. Never run a switch against a contributor’s live session as part of a test suite.

Keep credentials, local history, private paths and personal dotfiles out of examples. Contributions follow the [MIT license](LICENSE) and [code of conduct](CODE_OF_CONDUCT.md).
