//! Makes the mod Patching Tool Test Status from nothing but the files of the game of the user.
//!
//! It is the command `dist` of `patch_gen`, see [`Options`].
//!
//! Each part is a folder of `--out`, like a mod of Mod Organizer, and an option of the fomod:
//!
//! ```text
//! dist/core      the scripts
//! dist/core_en-US, core_ja-JP, ...  the plugin in a language of `locales`: one of them
//! dist/fnis      FNIS lists, behaviors and animations
//! dist/fnis_options  an FNIS list with options that few mods use: a patcher may not know them
//! dist/fnis_rd_z an FNIS list with the angles of `RD` in degrees: Nemesis stops at it
//! dist/fnis_ch   an FNIS list with a chair (`ch`): the rewritten Nemesis stops at it
//! dist/fnis_flyer  an FNIS list with the namespace and events of FNIS Flyer: it takes the place of that mod's
//! dist/nemesis   Nemesis patches and animations
//! dist/nemx      patches of the rewritten Nemesis, and animations
//! dist/pandora   Pandora patches and animations
//! dist/pns       Nemesis patches with Pandora syntax, and animations
//! dist/broken    cases broken on purpose
//! dist/broken_file  an FNIS list with a missing animation: a patcher may stop at it
//! dist/creature_paired  `pa` and `km` of a human and a creature: the lines of the creatures, that only d-merge
//!                reads, and those of the human
//! dist/fomod     the installer: `dist` is the package
//! ```
mod fomod;
mod kind;
mod locale;
mod note;
mod papyrus;
mod plugin;
mod spec;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use behavior_patch::{
    Addition, Files, Game, GameFiles, ModInfo, Syntax, anim, fnis, game_files::installed_skyrim, hkx_io, nemesis,
};
use kind::Kind;
use locale::Locale;
use spec::{Broken, Case, Format, Species};

/// The files of each part of the mod, by its folder.
type Parts = BTreeMap<String, Files>;

/// The species that are tested, and their FNIS kinds.
fn all_cases() -> Vec<Case> {
    let mut cases = spec::cases(&spec::CHARACTER, &Kind::ALL, true);
    // The creatures with kill moves that d-merge can add to (its `creature_paired.rs`).
    let with_kill_moves = |species: &Species| !matches!(species.files.name, "deer" | "skeever" | "chicken");
    for species in std::iter::once(&spec::TROLL).chain(spec::MORE_CREATURES) {
        let mut kinds = vec![Kind::B, Kind::S, Kind::Md, Kind::Rd];
        if with_kill_moves(species) {
            kinds.extend([Kind::Pa, Kind::Km]);
        }
        cases.extend(spec::cases(species, &kinds, false));
    }
    for species in spec::PAIR_CREATURES {
        cases.extend([Kind::Pa, Kind::Km].map(|kind| Case { species, format: Format::Fnis, kind, broken: None }));
    }
    cases
}

/// The part of the mod that a case is in.
fn part_of(case: &Case) -> &'static str {
    match (case.broken, case.format) {
        // A patcher may stop at it (d-merge does): it must not keep the other cases from being patched.
        (Some(Broken::NoFile), _) => "broken_file",
        (Some(_), _) => "broken",
        (None, Format::Fnis) if case.anim_folder() == "PTSFCP" => "creature_paired",
        (None, Format::Fnis) if case.kind == Kind::RdZ => "fnis_rd_z",
        (None, Format::Fnis) if case.kind == Kind::Ch => "fnis_ch",
        (None, Format::Fnis) if case.kind.is_with_option() => "fnis_options",
        // The files have the paths of those of the real mod: only for who does not have it.
        (None, Format::Fnis) if case.kind.is_flyer() => "fnis_flyer",
        (None, Format::Fnis) => "fnis",
        (None, Format::Nemesis) => "nemesis",
        (None, Format::PandoraPatch) => "pandora",
        (None, Format::PandoraNemesis) => "pns",
        (None, Format::NemesisExt) => "nemesis_ext",
        (None, Format::Nemx) => "nemx",
    }
}

/// Where the files of the game are, and where the mod goes.
#[derive(Debug, clap::Args)]
pub struct Options {
    /// The game [default: as the registry of Windows has it]
    #[arg(short, long, value_name = "DIR")]
    skyrim: Option<PathBuf>,

    /// Read the behaviors and skeletons from here: `Skyrim - Animations.bsa`, or a folder with its unpacked `meshes`
    /// [default: the archive of the game]
    #[arg(long, value_name = "PATH")]
    vanilla: Option<PathBuf>,

    /// The folder `scripts` of the repository
    #[arg(long, value_name = "DIR", default_value = "scripts")]
    scripts: PathBuf,

    /// The folder `locales` of the repository: a file for each language but English
    #[arg(long, value_name = "DIR", default_value = "locales")]
    locales: PathBuf,

    /// Where the mod goes. The folders of its parts in it (`core`, `fnis`, ...) are replaced
    #[arg(short, long, value_name = "DIR", default_value = "dist")]
    out: PathBuf,

    /// For files that are needed only while the mod is made
    #[arg(long, value_name = "DIR", default_value = "target/build")]
    work: PathBuf,
}

/// Makes the mod.
///
/// # Errors
/// A file of the game is missing, or a script does not compile.
pub fn generate(options: &Options) -> Result<(), String> {
    let out = &options.out;
    let skyrim = options.skyrim.clone().or_else(installed_skyrim);
    let skyrim = skyrim.ok_or("Skyrim Special Edition was not found: give its folder with --skyrim")?;
    let game = &GameFiles::open(options.vanilla.as_ref().unwrap_or(&skyrim))?;

    let cases = all_cases();
    let locales = Locale::read_all(&options.locales)?;
    let mut parts = Parts::new();
    add_animations(game, &cases, &mut parts)?;
    add_fnis(&cases, &mut parts)?;
    add_patches(game, &cases, &mut parts)?;
    add_core(&cases, options, &locales, &skyrim, &mut parts)?;
    parts.insert("fomod".to_owned(), fomod::files(&locales));
    for problem in locales.iter().flat_map(Locale::problems) {
        eprintln!("{problem}");
    }

    for (part, files) in &parts {
        write_part(&out.join(part), files)?;
    }
    let table = cases_table(&cases);
    std::fs::write(out.join("cases.tsv"), table).map_err(|error| format!("cases.tsv: {error}"))?;
    let targets = pandora_targets(&cases);
    std::fs::write(out.join("pandora_targets.tsv"), targets)
        .map_err(|error| format!("pandora_targets.tsv: {error}"))?;
    println!("{} cases, written to {}", cases.len(), out.display());
    Ok(())
}

/// One animation for each format of each species. Broken cases use those of their format.
fn add_animations(files: &GameFiles, cases: &[Case], parts: &mut Parts) -> Result<(), String> {
    let mut skeletons: BTreeMap<&str, rig::Skeleton> = BTreeMap::new();
    for case in cases {
        if case.broken == Some(Broken::NoFile) || case.game_animation().is_some() {
            continue;
        }
        let species: &Species = case.species;
        if !skeletons.contains_key(species.files.name) {
            skeletons.insert(species.files.name, hkx_io::read_skeleton(files, species.files)?);
        }
        // The first actor of an animation for two is a human.
        if case.kind.is_paired() && !skeletons.contains_key(spec::CHARACTER.files.name) {
            let human = spec::CHARACTER.files;
            skeletons.insert(human.name, hkx_io::read_skeleton(files, human)?);
        }
        let skeleton = &skeletons[species.files.name];
        let human = skeletons.get(spec::CHARACTER.files.name);
        let animations =
            case_animations(case, skeleton, human).map_err(|error| format!("{}: {error}", case.label()))?;
        let part = parts.entry(part_of(case).to_owned()).or_default();
        for (file, bytes) in animations {
            let file = file.replace('\\', "/");
            // The human of a pair has the same file.
            if case.is_creature_pair() {
                let folder = spec::CHARACTER.files.folder;
                part.insert(format!("meshes/{folder}/animations/{}/{file}", case.anim_folder()), bytes.clone());
            }
            part.insert(format!("meshes/{}/animations/{}/{file}", species.files.folder, case.anim_folder()), bytes);
        }
    }
    Ok(())
}

/// The animation files of a case: one for each line of its list, for two actors for `pa` and `km`.
///
/// `human`: the skeleton of the first actor of `pa` and `km`.
fn case_animations(
    case: &Case,
    skeleton: &rig::Skeleton,
    human: Option<&rig::Skeleton>,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let species = case.species;
    let (duration, base) = (spec::DURATION, species.base);
    if case.kind == Kind::B {
        let animation = anim::make(skeleton, base, (species.motions)(case.format), duration)?;
        return Ok(vec![(case.anim_file(), hkx_io::animation_to_hkx(&animation, skeleton)?)]);
    }
    if case.kind.is_paired() {
        let human = human.ok_or("no skeleton of the first actor")?;
        let (animation, tracks) = pair_animation(case, skeleton, human)?;
        return Ok(vec![(case.anim_file(), hkx_io::animation_to_hkx(&animation, &tracks)?)]);
    }
    let mut files = Vec::new();
    for step in 0..case.kind.steps() {
        if let Some(poses) = kind::seat_poses(case.kind, step) {
            let animation = anim::make_moves(skeleton, base, poses, duration)?;
            files.push((case.step_file(step), hkx_io::animation_to_hkx(&animation, skeleton)?));
            continue;
        }
        if case.kind == Kind::Aa {
            let (poses, body) = kind::alternate_moves(step);
            let animation = anim::Actor { skeleton, base, poses, body }.animation(duration)?;
            files.push((case.step_file(step), hkx_io::animation_to_hkx(&animation, skeleton)?));
            continue;
        }
        let aims = if species.files.is_character() {
            kind::arms(case.kind, step)
        } else {
            // A sequence of a creature: its motion of another format first. The last step is that of `b`.
            let last = step.saturating_add(1) == case.kind.steps();
            (species.motions)(if last { Format::Fnis } else { Format::PandoraNemesis })
        };
        let animation = anim::make(skeleton, base, aims, duration)?;
        files.push((case.step_file(step), hkx_io::animation_to_hkx(&animation, skeleton)?));
    }
    Ok(files)
}

/// `pa`: both turn around with raised arms. `km`: the first strikes, the second falls. With the arms of the format,
/// and moving the whole body, so that nothing else looks like it.
fn pair_animation(
    case: &Case,
    skeleton: &rig::Skeleton,
    human: &rig::Skeleton,
) -> Result<(rig::Animation, rig::Skeleton), String> {
    let (duration, species) = (spec::DURATION, case.species);
    let rest = anim::Pose { place: None, aims: &[] };
    let of_human = [(spec::CHARACTER.motions)(case.format)];
    let of_second = [(species.motions)(case.format)];
    let (first_up, second_up) = (anim::Pose { aims: &of_human, ..rest }, anim::Pose { aims: &of_second, ..rest });
    let raised = |up| [(0.0, rest), (0.4, up), (2.3, up), (duration, rest)];
    let forward = [kind::strike_arms(case.format)];
    let striking = anim::Pose { aims: &forward, ..rest };
    let strike = kind::STRIKE_TIMES.into_iter().zip([rest, rest, striking, striking, rest]).collect::<Vec<_>>();
    let fall = kind::fall(species);
    let (first_raised, second_raised, still) = (raised(first_up), raised(second_up), [(0.0, rest)]);

    let is_kill_move = case.kind == Kind::Km;
    let first = anim::Actor {
        skeleton: human,
        base: spec::CHARACTER.base,
        poses: if is_kill_move { &strike } else { &first_raised },
        body: if is_kill_move { kind::STRIKE } else { kind::PAIR_TURN },
    };
    let second = anim::Actor {
        skeleton,
        base: species.base,
        poses: if is_kill_move { &still } else { &second_raised },
        body: if is_kill_move { &fall } else { kind::PAIR_TURN },
    };
    anim::make_paired(first, second, duration, kind::second_actor_forward(species))
}

const TITLE: &str = "Patching Tool Test Status";

/// For each FNIS namespace and species: the list, and the behavior.
fn add_fnis(cases: &[Case], parts: &mut Parts) -> Result<(), String> {
    let mut groups: BTreeMap<(String, &str), (&Species, Vec<Case>)> = BTreeMap::new();
    let mut add = |species: &'static Species, case: &Case| {
        groups.entry((case.anim_folder(), species.files.name)).or_insert((species, Vec::new())).1.push(*case);
    };
    for case in cases.iter().filter(|case| case.format == Format::Fnis) {
        add(case.species, case);
        if case.is_creature_pair() {
            add(&spec::CHARACTER, case);
        }
    }
    for ((namespace, _), (species, group)) in groups {
        let title = format!("{TITLE}: test animations of {namespace}. Written by ptsf_gen.");
        let entries: Vec<fnis::Entry> = group.iter().flat_map(Case::fnis_entries).collect();
        let files = fnis::fnis_mod(&namespace, &title, species.files, &entries)?;
        parts.entry(part_of(&group[0]).to_owned()).or_default().extend(files);
    }
    Ok(())
}

/// The mod code of a case: broken cases are a mod of their own, to leave them out easily.
fn code_of(case: &Case) -> &'static str {
    match case.broken {
        Some(_) => "ptsfx",
        None => case.format.code(),
    }
}

/// The first state id of the states of a mod code. Far from those of the game and of FNIS, and not the same for two
/// codes.
fn first_state_id(code: &str) -> i32 {
    match code {
        "ptsfn" => 0x5054_0000,
        "ptsfp" => 0x5054_1000,
        "ptsfs" => 0x5054_2000,
        "ptsfe" => 0x5054_4000,
        "ptsfr" => 0x5054_5000,
        _ => 0x5054_3000, // ptsfx
    }
}

/// The formats but FNIS: one mod code for each, and one for the broken ones.
fn add_patches(files: &GameFiles, cases: &[Case], parts: &mut Parts) -> Result<(), String> {
    let mut groups: BTreeMap<&str, Vec<Case>> = BTreeMap::new();
    for case in cases.iter().filter(|case| case.format != Format::Fnis) {
        groups.entry(code_of(case)).or_default().push(*case);
    }
    let game = Game::read(files, groups.values().flatten().map(|case| case.species.files))?;
    for (code, group) in groups {
        let first = &group[0];
        let name = match first.broken {
            Some(_) => format!("{TITLE} - broken on purpose"),
            None => format!("{TITLE} - {}", first.format.label()),
        };
        let info = ModInfo { code, name: &name, author: TITLE, first_state_id: first_state_id(code) };
        let additions: Vec<Addition> = group.iter().map(Case::addition).collect();
        let files = match first.format {
            Format::PandoraPatch => nemesis::pandora_mod(&info, &additions, &game)?,
            Format::PandoraNemesis => nemesis::nemesis_mod(&info, &additions, &game, Syntax::Pandora)?,
            Format::NemesisExt => nemesis::nemesis_mod(&info, &additions, &game, Syntax::Ext)?,
            Format::Nemx => nemesis::nemesis_mod(&info, &additions, &game, Syntax::Nemx)?,
            _ => nemesis::nemesis_mod(&info, &additions, &game, Syntax::Nemesis)?,
        };
        parts.entry(part_of(first).to_owned()).or_default().extend(files);
    }
    Ok(())
}

/// All cases, one in each line, for tools that check what a patcher made of them.
fn cases_table(cases: &[Case]) -> String {
    let header =
        ["part", "species", "folder", "format", "broken", "kind", "start", "done", "clip", "animation", "motion"];
    let mut out = header.join("\t");
    out.push_str(
        "\tnemesis_characters\tmaster\tcharacters\tanim_data\treturn\tstep_events\tstep_files\tdone_trigger\tobject\ttriggers\tobject_of_second\n",
    );
    for case in cases {
        let row = [
            part_of(case).to_owned(),
            case.species.files.name.to_owned(),
            case.species.files.folder.to_owned(),
            case.format.tag().to_owned(),
            case.broken.map_or("", Broken::tag).to_owned(),
            case.kind.name().to_owned(),
            case.start_event(),
            case.done_event(),
            case.clip_name(),
            case.anim_game_path(),
            case.motion_data().is_some().to_string(),
            case.species.files.nemesis_knows_characters.to_string(),
            case.species.files.master.to_owned(),
            case.species.files.characters.join(";"),
            case.species.files.anim_data.join(";"),
            case.species.files.return_event.to_owned(),
            // Of each line of the list
            (0..case.kind.steps()).map(|step| case.step_event(step)).collect::<Vec<_>>().join(";"),
            case.game_animation().map_or_else(
                || {
                    let path = |step| format!("Animations\\{}\\{}", case.anim_folder(), case.step_file(step));
                    (0..case.kind.steps()).map(path).collect::<Vec<_>>().join(";")
                },
                |animation| format!("Animations\\{}", animation.path),
            ),
            case.kind.has_done_trigger().to_string(),
            (0..case.kind.steps()).map(|step| case.kind.object(step).unwrap_or_default()).collect::<Vec<_>>().join(";"),
            case.trigger_events().join(";"),
            case.kind.object_of_second().unwrap_or_default().to_owned(),
        ];
        out.push_str(&row.join("\t"));
        out.push('\n');
    }
    out
}

/// The behavior of the game that each patch file of Pandora is for: `<patch name>\t<path in meshes>`.
///
/// A name is not enough to find it: `wolfbehavior.hkx` is in `behaviors` and in `behaviors wolf` of `canine`.
fn pandora_targets(cases: &[Case]) -> String {
    let mut lines = std::collections::BTreeSet::new();
    for case in cases.iter().filter(|case| case.format == Format::PandoraPatch) {
        let species = case.species;
        for file in std::iter::once(species.files.master).chain(species.files.characters.iter().copied()) {
            let stem = file.rsplit('/').next().unwrap_or(file).trim_end_matches(".hkx");
            lines.insert(format!("{stem}\t{}/{file}\n", species.files.folder));
        }
    }
    lines.into_iter().collect()
}

/// The plugins with the test cell, one for each language, and the scripts.
fn add_core(
    cases: &[Case],
    options: &Options,
    locales: &[Locale],
    skyrim: &Path,
    parts: &mut Parts,
) -> Result<(), String> {
    let (scripts, work) = (&options.scripts, &options.work);
    std::fs::create_dir_all(work).map_err(|error| format!("{}: {error}", work.display()))?;
    for locale in locales {
        let xml = plugin::xml(cases, locale);
        let part = parts.entry(locale.part()).or_default();
        part.insert(plugin::FILE_NAME.to_owned(), plugin::to_esp(&xml)?);

        let path = work.join(format!("plugin_{}.xml", locale.part()));
        std::fs::write(&path, &xml).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    let core = parts.entry("core".to_owned()).or_default();
    papyrus::add(&scripts.join("source"), &scripts.join("stubs"), skyrim, work, core)
}

fn write_part(folder: &Path, files: &Files) -> Result<(), String> {
    if folder.exists() {
        std::fs::remove_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    }
    for (path, bytes) in files {
        let path = folder.join(path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        std::fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the bone `toward` of an aim is, from the bone, at the middle of the animation.
    fn direction_at_middle(skeleton: &rig::Skeleton, animation: &rig::Animation, aim: &anim::Aim) -> [f32; 3] {
        let at = anim::bone_positions(skeleton, animation, animation.frame_count() / 2);
        let (from, to) = (at[aim.bone], at[aim.toward]);
        let v = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let length = v.iter().map(|c| c * c).sum::<f32>().sqrt();
        v.map(|c| c / length)
    }

    #[test]
    fn the_states_of_the_mod_codes_have_ids_of_their_own() {
        let mut ids = ["ptsfn", "ptsfp", "ptsfs", "ptsfe", "ptsfr", "ptsfx"].map(first_state_id);
        ids.sort_unstable();
        // More than the cases of any code.
        assert!(ids.windows(2).all(|pair| pair[1] - pair[0] >= 0x1000));
    }

    /// The game reads `floatBlockOffsets` of each block, and crashes if it is empty.
    fn assert_float_block_offsets(document: &mut hkx::Document<'_>) {
        let ids: Vec<_> = document.objects().map(|(id, _)| id).collect();
        let spline = ids
            .into_iter()
            .find(|&id| document.get_mut(id).is_some_and(|object| object.class.name == "hkaSplineCompressedAnimation"));
        let object = document.get_mut(spline.unwrap()).unwrap();
        let Some(hkx::Value::Pod(data)) = object.get_mut("data") else { panic!("no data") };
        let end = data.len();
        let Some(hkx::Value::Pod(offsets)) = object.get_mut("floatBlockOffsets") else { panic!("no offsets") };
        // One block. As in the animations of the game: the end of the transforms, before the padding of the data.
        let offset = usize::try_from(u32::from_le_bytes(offsets[..].try_into().unwrap())).unwrap();
        assert_eq!((offset % 4, offset.next_multiple_of(16)), (0, end));
    }

    /// The animations of the game's skeletons, written as hkx and read again: each arm points where its
    /// format says. Needs the game; without it, it does nothing.
    #[test]
    fn arms_point_where_the_format_says_after_a_round_trip() {
        let Ok(files) = GameFiles::find(None) else { return };
        for species in
            [&spec::CHARACTER, &spec::TROLL].into_iter().chain(spec::MORE_CREATURES).chain(spec::PAIR_CREATURES)
        {
            let skeleton = hkx_io::read_skeleton(&files, species.files).unwrap();
            for format in Format::ALL {
                let aims = (species.motions)(format);
                let animation = anim::make(&skeleton, species.base, aims, spec::DURATION).unwrap();
                let bytes = hkx_io::animation_to_hkx(&animation, &skeleton).unwrap();
                let mut document = hkx::read_bytes(&bytes).unwrap();
                assert_float_block_offsets(&mut document);
                let read = rig_hkx::read_animations(&document, &skeleton).unwrap().remove(0);
                for aim in aims {
                    let [x, y, z] = direction_at_middle(&skeleton, &read, aim);
                    let [dx, dy, dz] = aim.direction;
                    let length = (dx * dx + dy * dy + dz * dz).sqrt();
                    let cosine = (x * dx + y * dy + z * dz) / length;
                    assert!(cosine > 0.98, "{} {format:?} {}: {x} {y} {z}", species.files.name, aim.bone);
                }
            }
        }
    }
}

#[cfg(test)]
mod paired_tests {
    use std::collections::HashMap;

    use super::*;

    fn skeleton_of(species: &Species) -> Option<rig::Skeleton> {
        let files = GameFiles::find(None).ok()?;
        Some(hkx_io::read_skeleton(&files, species.files).unwrap())
    }

    /// The creatures that a Nemesis patch gives no animation play one that is in their character file, and to its end.
    #[test]
    fn the_animations_of_the_game_are_as_the_game_has_them() {
        let Ok(game) = GameFiles::find(None) else { return };
        for case in all_cases() {
            let files = case.species.files;
            let is_nemesis = matches!(case.format, Format::Nemesis | Format::PandoraNemesis);
            let Some(animation) = case.game_animation() else {
                assert!(!is_nemesis || files.nemesis_knows_characters, "{}: cannot be registered", case.label());
                continue;
            };
            for character in files.characters {
                let character = behavior_patch::vanilla::Behavior::read(&game, &files.path(character)).unwrap();
                let data = character.first_of_class("hkbCharacterStringData").unwrap();
                let known = character.index_in(data, "animationNames", &case.anim_game_path());
                assert!(known.is_some(), "{}: {}", files.name, animation.path);
            }
            let bytes = game.read(&files.path(&format!("animations/{}", animation.path))).unwrap();
            let xml = hkx::write_xml(&hkx::read_bytes(&bytes).unwrap()).unwrap();
            let (_, duration) = xml.split_once("<hkparam name=\"duration\">").unwrap();
            let duration: f32 = duration.split_once('<').unwrap().0.parse().unwrap();
            assert!((duration - animation.duration).abs() < 0.001, "{}: {duration}", files.name);
        }
    }

    /// A paired animation is read again as two, one for each actor, as those of the game are.
    #[test]
    fn a_paired_animation_has_two_actors() {
        let Some(skeleton) = skeleton_of(&spec::CHARACTER) else { return };
        let case = Case { species: &spec::CHARACTER, format: Format::Fnis, kind: Kind::Pa, broken: None };
        let (animation, tracks) = pair_animation(&case, &skeleton, &skeleton).unwrap();
        let bytes = hkx_io::animation_to_hkx(&animation, &tracks).unwrap();
        let mut document = hkx::read_bytes(&bytes).unwrap();
        // The game finds the track of each actor by these, and crashes without them.
        let ids: Vec<_> = document.objects().map(|(id, _)| id).collect();
        let offsets = ids.into_iter().find_map(|id| match document.get_mut(id)?.get_mut("transformOffsets") {
            Some(hkx::Value::Pod(offsets)) => Some(offsets.len()),
            _ => None,
        });
        assert_eq!(offsets, Some(4 * tracks.bones.len()));
        let actors = rig_hkx::read_animations(&document, &skeleton).unwrap();
        assert_eq!(actors.len(), 2);
        assert_eq!(tracks.bones.len(), 2 * skeleton.bones.len() + 3);
    }

    /// The heights of the bones of an actor at a time, without its top bone.
    fn heights<'a>(actor: &anim::Actor<'a>, time: f32) -> Result<HashMap<&'a str, f32>, String> {
        let animation = actor.animation(spec::DURATION)?;
        let at = anim::bone_positions(actor.skeleton, &animation, anim::frame_at(time));
        let bones = actor.skeleton.bones.iter().filter(|bone| bone.parent.is_some());
        Ok(bones.map(|bone| (bone.name.as_str(), at[bone.name.as_str()][2])).collect())
    }

    /// The alternate idles are loops without a jump, and nobody takes them for the idle of the game: the head moves far.
    #[test]
    fn the_alternate_idles_are_loops_that_move_far() {
        let Some(skeleton) = skeleton_of(&spec::CHARACTER) else { return };
        for slot in 0..kind::alternate::SLOTS.len() {
            let (poses, body) = kind::alternate_moves(slot);
            let actor = anim::Actor { skeleton: &skeleton, base: spec::CHARACTER.base, poses, body };
            let animation = actor.animation(spec::DURATION).unwrap();
            let at = |frame| anim::bone_positions(&skeleton, &animation, frame);
            let distance = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt();
            let last = animation.frame_count() - 1;
            let (start, end) = (at(0), at(last));
            assert!(start.iter().all(|(bone, place)| distance(*place, end[bone]) < 0.1), "slot {slot}: jumps");

            let head = "NPC Head [Head]";
            let far = (0..=last).map(|frame| distance(at(frame)[head], start[head])).fold(0.0, f32::max);
            assert!(far > 80.0, "slot {slot}: the head moves only {far}");
        }
    }

    /// The victim of each `km` lies on the floor at the end, not in it, and its arms or its neck are down.
    #[test]
    fn the_second_actor_of_a_kill_move_lies_down() {
        for species in all_cases().iter().filter(|case| case.kind == Kind::Km).map(|case| case.species) {
            let Some(skeleton) = skeleton_of(species) else { return };
            let fall = kind::fall(species);
            let still = [(0.0, anim::Pose { place: None, aims: &[] })];
            let actor = anim::Actor { skeleton: &skeleton, base: species.base, poses: &still, body: &fall };
            let (before, after) = (heights(&actor, 0.0).unwrap(), heights(&actor, spec::DURATION).unwrap());
            let low = |heights: &HashMap<&str, f32>| heights.values().copied().fold(f32::INFINITY, f32::min);
            assert!((low(&after) - low(&before)).abs() < 0.1, "{}: not on the floor", species.files.name);
            // An arm or the neck. Not the highest bone: some have one in the air, only to mark a place.
            let bone = (species.motions)(Format::Fnis)[0].bone;
            let part = (after[bone] - low(&after)) / (before[bone] - low(&before));
            // Or it lies on its back with its feet in the air.
            let foot = before.iter().min_by(|a, b| a.1.total_cmp(b.1)).map(|(name, _)| *name).unwrap();
            let feet_up = after[foot] - low(&after) > 0.5 * (before[bone] - low(&before));
            assert!(part < 0.65 || feet_up, "{}: `{bone}` is still at {part} of its height", species.files.name);
        }
    }

    /// Sitting: the hips on the seat, the feet on the floor; the hand that eats at the head.
    #[test]
    fn a_seated_actor_fits_a_chair() {
        let Some(skeleton) = skeleton_of(&spec::CHARACTER) else { return };
        let poses = kind::seat_poses(Kind::Ch, 0).unwrap();
        let animation = anim::make_moves(&skeleton, spec::CHARACTER.base, poses, spec::DURATION).unwrap();
        let at = |frame, bone| anim::bone_positions(&skeleton, &animation, frame)[bone];

        for frame in [0, 45] {
            let [_, _, hips] = at(frame, "NPC COM [COM ]");
            assert!((hips - 39.0).abs() < 0.1, "{hips}");
            for foot in ["NPC R Foot [Rft ]", "NPC L Foot [Lft ]"] {
                let [_, y, z] = at(frame, foot);
                assert!((0.0..12.0).contains(&z) && y > 20.0, "{foot}: {y} {z}");
            }
        }
        let distance = |frame| {
            let (hand, head) = (at(frame, "NPC R Hand [RHnd]"), at(frame, "NPC Head [Head]"));
            hand.iter().zip(head).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt()
        };
        assert!(distance(0) > 35.0 && distance(45) < 20.0, "{} {}", distance(0), distance(45));
    }
}
