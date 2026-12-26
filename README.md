# Patching Tool Test Status

A Skyrim SE mod to see in the game whether a behavior patcher (FNIS, Nemesis, Pandora, d-merge) did its work.
Actors stand in a cell of their own; each plays an animation that one patch added, and the script tells if
the animation ran to its end. `coc PTSFTestCell`, and pull the chain.
Activate an actor (sneaking, if it plays only then) to read the syntax of its patch, and what to look out for.

The same code can write the patches of any other mod: see [`patch_gen`](#patch_gen).

```text
crates/patch_gen       the program: writes the animations of a mod as FNIS, Nemesis and Pandora patches, from a JSON file
crates/behavior_patch  the library that it uses
crates/ptsf_gen        the test mod: which tests there are, the plugin, the fomod. The command `dist` of `patch_gen`
scripts                the Papyrus scripts of the test mod
locales                the texts of the test mod in other languages
```

## patch_gen

```sh
cargo run --release -- example > mymod.json   # an example, to change
cargo run --release -- generate mymod.json    # writes out/fnis, out/nemesis, ...
cargo run --release -- actors                 # who can play an animation
cargo run --release -- generate --help        # all keys of the file
```

```json
{
  "name": "My Mod",
  "code": "mymod",
  "namespace": "MyMod",
  "formats": ["fnis", "nemesis", "pandora", "nemesis_ext"],
  "source": "animations",
  "animations": [
    { "event": "MyWave", "file": "wave.hkx", "sends": [{ "event": "MyWaveDone", "time": 1.8 }] },
    { "type": "kill_move", "actors": ["draugr"], "event": "MyKill", "file": "kill.hkx", "formats": ["fnis", "nemesis"] }
  ]
}
```

The actors, events, paths of the animations, ids of the states, motions and formats can be chosen. What a format cannot
have is an error, never left out silently.

All formats but `fnis` need the behaviors of your game, as a patch has whole objects of them in it. They are read from
its `Skyrim - Animations.bsa`: nothing has to be unpacked, and nothing of the game is in this repository. On Windows the
installed game is found by itself; else give its folder with `--skyrim`.

| Format | Read by | Cannot have |
|---|---|---|
| `fnis` | FNIS, Nemesis (humans), Pandora, d-merge. Pairs of creatures: d-merge | a `path` outside of `Animations` |
| `nemesis` | Nemesis, Pandora, d-merge | new animations of most creatures; what only FNIS has |
| `pandora_nemesis` | Pandora, d-merge | the same |
| `nemesis_ext` | d-merge | what only FNIS has |
| `nemx` | the rewritten Nemesis (2.0) | `motion` of an animation of the game; what only FNIS has |
| `pandora` | Pandora | animations of two actors, `motion`; what only FNIS has |

`pandora_nemesis` has only the animation data in Pandora's syntax. The animation sets are in that of Nemesis: Pandora's own
(`animationsetdatasinglefile/DefaultMale.txt`, files for all sets of a project) is not written, as d-merge does not read it.

## The test mod

Needs Windows and Skyrim SE. Not the Creation Kit: the scripts are compiled by [papyrus_compiler](https://github.com/SARDONYX-sard/papyrus_analyzer).

```sh
cargo dist   # writes dist/, an fomod: zip it, and install it with a mod manager. `cargo dist --help` has options
```

### Languages

The explanations in the game are in English, or in a language of `locales`: `ja-JP.json` is Japanese. The installer asks
for it. To add one, copy a file, name it e.g. `de-DE.json`, and translate its values; the keys are the English texts.
`cargo dist` makes a plugin of each file, and tells which texts are not translated or not used anymore. The results
(`OK`, `NG (...)`) and the log are always in English. The game needs a font with the letters of the language.

### Patchers

It is made for these versions; others may give other results:

| Patcher | Version |
|---|---|
| FNIS | Behavior SE 7.6 |
| Nemesis | v0.84-beta |
| New Nemesis: the rewrite, with `Nemesis_Engine.exe` | 2.0.0, built 2026-12-25 |
| Pandora | preview-dd1fc50 |
| d-merge | later than v3.0.0-beta.1: some FNIS tests (`fu`, `fuo`, `ch`, ...) need fixes that this version does not have |

A patcher that stops at one patch patches nothing at all. So the parts `fnis` and `nemesis` have only what every patcher
that reads them can read, and what stops one of them is an option of its own in the installer, which it greys out:

| Option | Stops |
|---|---|
| Pandora Nemesis syntax | Nemesis (ERR 2004) |
| FNIS RD in degrees (`RD 1.25 90`) | Nemesis (ERR 1088) |
| Creature pa and km | FNIS |
| FNIS chair (`ch`) | New Nemesis (`Invalid xml structure`) |
| FNIS Flyer (a sequence with `MD` and `RD`) | New Nemesis (`Animation order not found`) |

`FNIS options` (`fu` with `-AV`, `-h`, `-st` or a lifting `MD`, and `pa` with `AnimObject/2`) is an option of its own too:
it was not tried with Nemesis v0.84. Pandora does not know `-AV`, and takes `AnimObject/2` as a name.

What Nemesis (v0.84-beta) does not do, so that these tests are NG with it:

- FNIS `pa`: it writes no animation set for it, only for `km`.
- The `MD` and `RD` lines of FNIS lists: it writes the motion for clips named `Nemesis_Basic_Animation_<n>`, but takes the
  `FNIS_<namespace>_Behavior.hkx` of the mod as it is, where the clips have the names of FNIS.
- `$eventID[...]$` of a patch in `0_master/#0725` or `#0789`, the wildcards of the pairs of the game. As it has templates
  for them, it leaves the text, which becomes the event 0, `FootLeft`. So `nemesis_mod` does not patch these two: each pair
  has the wildcard in a state machine of its own.

The new Nemesis reads other patches than v0.84: those of the part New Nemesis (`nemesis_engine/mods/<code>`, `.nemx`), which no
other patcher reads. It needs templates of the behaviors (`meshes/**.nemx`), and stops with `Malformed hkVector4` at those
that have `-nan(ind)` in them. What it does not do, so that these tests are NG with it:

- FNIS `b`, `s`, `so`, `o` and all that is made of them (`md`, `rd`, `t`, `sub`, `k`, `bsa`): it registers the animations and
  writes the motion, but says nothing about `behavior_template.nemx`, which its templates for the states are for and which is
  not there. So there are no events and no states.
- FNIS `s`: not registered either. The template has its `#0029.nemx` in `behaviors/characters` instead of `characters`. A
  sequence with `MD` or `RD` needs the number of the animation, and stops it.
- FNIS `ch`: one of the line numbers of its template (`mt_behavior/#0085.nemx`) is too small by 1.
- FNIS `pa`, `km`: no animation set. It looks for `animationdatasinglefile` twice, never for the folder with the sets.
- FNIS `fuo`: the object stays in the hand at the end. In the options: `-st`, a lifting `MD`, and `AnimObject/2`.
- FNIS `AnimVar`, and lists of creatures. Its alternate animations have variables of other names (`Nemesis_AA...`).
- New Nemesis patches: of the sets of the game, only the first that is changed gets its new animations, and all later ones are
  left out. Here that is the one of `DraugrSkeletonProject`; the draugr of the test is of the other project, and is right.

What Pandora (preview-dd1fc50) does not do, so that these tests are NG with it:

- It does not read the `MD` and `RD` lines of FNIS lists: the actor plays, but does not move or turn.
- A bug: it replaces the list of animation sets of a project (`$header$.txt`) with that of each Nemesis patch, so only the
  last patch keeps its new sets. The parts Nemesis and Pandora Nemesis syntax are two such patches: with both installed,
  `pa` and `km` are NG in one of them, and all else works. Install one alone to see that its `pa` and `km` are right.

## The library

`crates/behavior_patch` can be used without the test mod. Say what the mod adds, and it writes the files:

| You have | Call | Result |
|---|---|---|
| `Vec<Addition>`: an animation for one actor (`Play`) or for two (`Pair`) | `nemesis::nemesis_mod` | a Nemesis patch, one in Pandora's variant of its syntax, or one of d-merge (`Nemesis_EngineExt`) or of the rewritten Nemesis (`.nemx`), which can patch all creatures |
| the same `Vec<Addition>` (`Play` only) | `nemesis::pandora_mod` | a Pandora patch |
| `Vec<fnis::Entry>`: the lines of an FNIS list | `fnis::fnis_mod` | the list and its behavior |

`actors` has the files of each kind of actor. The first two need the game (`GameFiles`).
There is an example in `crates/behavior_patch/src/lib.rs`; `cargo doc -p behavior_patch --open` shows it.

## License

GPL-3.0-or-later, as the crates of serde-hkx-enhanced that it links.
