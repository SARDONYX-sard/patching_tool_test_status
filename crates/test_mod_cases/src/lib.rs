//! Shared test cases for the Patching Tool Test Status mod and its output verifier.

pub mod kind;
pub mod spec;

use kind::Kind;
use spec::{Broken, Case, Format, Species};

/// The same table as in the mod, without reading Skyrim or compiling Papyrus.
#[must_use]
pub fn verification_table() -> String {
    cases_table(&all_cases())
}

/// The species that are tested, and their FNIS kinds.
#[must_use]
pub fn all_cases() -> Vec<Case> {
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
#[must_use]
pub fn part_of(case: &Case) -> &'static str {
    match (case.broken, case.format) {
        // A patcher may stop at it (d-merge does): it must not keep the other cases from being patched.
        (Some(Broken::NoFile), _) => "broken_file",
        (Some(_), _) => "broken",
        (None, Format::Fnis) if case.anim_folder() == "PTSFCP" => "creature_paired",
        (None, Format::Fnis) if case.kind == Kind::RdZ => "fnis_rd_z",
        (None, Format::Fnis) if case.kind == Kind::Ch => "fnis_ch",
        (None, Format::Fnis) if case.kind.is_with_option() => "fnis_options",
        (None, Format::Fnis) => "fnis",
        (None, Format::Nemesis) => "nemesis",
        (None, Format::PandoraPatch) => "pandora",
        (None, Format::PandoraNemesis) => "pns",
        (None, Format::NemesisExt) => "nemesis_ext",
        (None, Format::Nemx) => "nemx",
    }
}

/// All cases, one in each line, for tools that check what a patcher made of them.
#[must_use]
pub fn cases_table(cases: &[Case]) -> String {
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
