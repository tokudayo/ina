# Working on Ina

## Development

- Limit local Cargo builds and previews to four jobs. Stable releases use every core. Run the workspace suite with `cargo test --locked --workspace -j 4`. The ignored soak and large tests are for deliberate performance measurements.
- Set `INA_CONFIG_DIR` and `INA_DATA_DIR` to temporary directories when launching a development build to isolate settings, sessions, and plugins.
- Update all Rune dependency revisions and Cargo patch revisions together.
- Run `./packaging/release.sh status` to review commits and version choices. Use `./packaging/release.sh preview` for a local build in `dist/preview/`.
- Publish from a clean, pushed `main` on an Apple silicon Mac with `./packaging/release.sh patch`, `minor` or `major`. Let the script bump the version, test, build, sign, commit, push the tag and main, publish, verify downloads and push the website links. Keep the Sparkle signing key for `dev.ina.Ina` in the login Keychain.
- Run `./packaging/test-release.sh` to exercise the release workflow against a temporary local remote with simulated build, signing and GitHub tools.

## App-wide conventions

- Run blocking Git, filesystem, and language-server work off the UI thread. Report a change from the poll loop only when a redraw is needed.
- Check for unsaved edits before replacing, unloading, or closing a document. Confirm before overwriting a file that changed on disk.
- Keep the Rune root stable across renders to preserve overlays. Use shared controls and theme colours from `src/ui.rs` and virtualize long lists.
- Route shortcuts and palette commands through the same configurable action.

## Measuring memory

Measure with the window visible using `footprint <pid>` or `vmmap -summary <pid>`. Record idle and active drawing separately, along with window size and hardware. Include child processes when measuring a session with language servers.
