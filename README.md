# Patching Tool Test Status

A Skyrim SE mod to see in the game whether a behavior patcher (FNIS, Nemesis, Pandora, d-merge) did its work.
Actors stand in a cell of their own; each plays an animation that one patch added, and the script tells if
the animation ran to its end. `coc PTSFTestCell`, and pull the chain.

Nothing of the game or of other mods is in this repository: the generator makes the mod from the files of the
game of the user.

```text
crates/behavior_patch  a library that writes patches for FNIS, Nemesis and Pandora; knows nothing of this mod
crates/ptsf_gen     the generator of this mod: which tests there are, the plugin, the fomod
scripts/source      the Papyrus scripts
```

## Build

Needs Windows, Rust, Skyrim SE with the Creation Kit (for its Papyrus compiler; unpack `Data/Scripts.zip`), and
`hkxc` of [serde-hkx-enhanced](https://github.com/SARDONYX-sard/serde-hkx-enhanced/releases).

```sh
hkxc bsa unpack "<Skyrim>/Data/Skyrim - Animations.bsa" -o target/vanilla
cargo run --release   # writes dist/, an fomod: zip it, and install it with a mod manager
```

`cargo run --release -- --help` shows all options. They can be in a JSON file too. All keys are optional, a path is
relative to the folder of the file, and an option of the command line wins:

```json
{
  "skyrim": "D:/Steam/steamapps/common/Skyrim Special Edition",
  "vanilla": "target/vanilla",
  "scripts": "scripts",
  "out": "dist",
  "work": "target/build"
}
```

```sh
cargo run --release -- --print-config > ptsf.json   # the settings that are used now, to start from
cargo run --release -- --config ptsf.json
```

## Patches of your own

`crates/behavior_patch` can be used without the test mod. Say what the mod adds, and it writes the files:

| You have | Call | Result |
|---|---|---|
| `Vec<Addition>`: an animation for one actor (`Play`) or for two (`Pair`) | `nemesis::nemesis_mod` | a Nemesis patch, one in Pandora's variant of its syntax, or one of d-merge (`Nemesis_EngineExt`), which can patch all creatures |
| the same `Vec<Addition>` (`Play` only) | `nemesis::pandora_mod` | a Pandora patch |
| `Vec<fnis::Entry>`: the lines of an FNIS list | `fnis::fnis_mod` | the list and its behavior |

`actors` has the files of each kind of actor. The first two need the unpacked files of the game (`Game::read`).
There is an example in `crates/behavior_patch/src/lib.rs`; `cargo doc -p behavior_patch --open` shows it.

## License

GPL-3.0-or-later, as the crates of serde-hkx-enhanced that it links.
