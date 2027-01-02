# Patching Tool Test Status

Test Skyrim SE behavior patches in game with FNIS, Nemesis, Pandora or d-merge.
Each actor plays a patched animation. A script reports whether it finished.

## Run the test

1. Install the test mod, select the parts for your patcher and run the patcher.
2. Open the Skyrim console, enter `coc PTSFTestCell` and pull the chain in the test cell.
3. Activate an actor to see the patch syntax and expected behavior. Sneak to inspect an actor that normally starts a test on activation.

## Guides

- [Behavior creators](docs/behavior-creator.md) — Generate patches from JSON with `patch_gen` and choose compatible formats.
- [Developers and testers](docs/develop.md) — Build the test mod with `cargo testmod`, inspect HKX output with `verify` and check known patcher issues.

## License

[GPL-3.0-or-later](LICENSE)
