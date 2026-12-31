//! Shared test cases for the Patching Tool Test Status mod and its output verifier.

mod table;
pub use table::cases_table;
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
        let kinds: &[Kind] = if with_kill_moves(species) {
            &[Kind::B, Kind::S, Kind::Md, Kind::Rd, Kind::Pa, Kind::Km]
        } else {
            &[Kind::B, Kind::S, Kind::Md, Kind::Rd]
        };
        cases.extend(spec::cases(species, kinds, false));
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
