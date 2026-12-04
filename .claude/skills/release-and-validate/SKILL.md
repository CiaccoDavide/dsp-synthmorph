---
name: release-and-validate
description: Bundle, install and validate the Synthmorph CLAP/VST3 plugin and prepare a release. Use when asked to build the plugin, test it in a host, or ship a version.
---

# Release and validate

## Build
```sh
cargo xtask bundle synthmorph --release             # this machine's architecture
cargo xtask bundle-universal synthmorph --release   # arm64 + x86_64, for distribution
```
The output is `target/bundled/Synthmorph.clap`, `Synthmorph.vst3` and `Synthmorph.app` (standalone).

## Install (macOS)
```sh
scripts/install-macos.sh     # copies to ~/Library/Audio/Plug-Ins/{CLAP,VST3}
```

## Validate
```sh
scripts/validate.sh          # clap-validator + pluginval (strictness 8)
```
- The script lists known nih-plug issues that it reports without failing. Everything else must pass.
- Install the validators as the script's header says if they are missing (pluginval goes to /Applications/pluginval.app).
- At 1.0.0 both pass: clap-validator 32 passed, 8 skipped, plus the 4 known `state-*` items; pluginval SUCCESS at strictness 8.
- `param-conversions` needs every param's text to parse back (`specs::parse`). A new param with a new unit or display form needs `parse` to read it: `every_value_reads_back_from_its_text` fails otherwise.
- Also load the plugin in a real host (Reaper, Bitwig, Live). Play MIDI on two channels, automate a macro, save and reopen the project (the UI state, preset name and selected part persist), and switch engines while notes ring.

## Release checklist
1. `cargo test --workspace --release`, `cargo test -p synth-core --test no_alloc` and a clean `cargo clippy --workspace --all-targets --release`.
2. Bump `version` in the workspace `Cargo.toml` and add a `CHANGELOG.md` entry.
3. Regenerate the samples and gallery, and the manual if any (`docs-and-demos` skill). Retake the README screenshot.
4. Build universal bundles, install them, and run `scripts/validate.sh`.
5. Report the version, the validator results, the host test notes and the bundle paths. Commit, tag or publish only when the user asks.
