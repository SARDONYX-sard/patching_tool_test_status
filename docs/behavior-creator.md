# Creating behavior patches with patch_gen

Use the standard build of `patch_gen` to turn one JSON description into patches for multiple tools.
Run these commands from the directory where you want to work.

## Create your first patch

```sh
patch_gen example > mymod.json
patch_gen actors
patch_gen schema > mod.schema.json
```

Edit `mymod.json` to match your actors and animation files. For the example below,
place `wave.hkx` and `kill.hkx` in the `animations/` directory.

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

```sh
patch_gen generate mymod.json
```

Check the generated directories under `out/`, one per format. The generator reports
unsupported combinations as errors. Use `patch_gen generate --help` for path options.

## Choosing a format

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

## JSON Schema

Run `patch_gen schema > mod.schema.json` to generate a Draft 2020-12 schema from the Rust input
types. Put the schema next to your mod JSON and add `"$schema": "./mod.schema.json"` at the top
level for editor completion. The CLI ignores that reference. It checks format compatibility,
actor names, event conflicts and animation timing when you run `generate`.

[Project overview](../README.md) · [Building from source](develop.md)
