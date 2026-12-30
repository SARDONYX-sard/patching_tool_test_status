//! What the game shows when a test actor is asked: the syntax of the patch, what it proves, and what to look out for.
//!
//! A message box has room for about 12 lines, and takes `<` for the start of a tag.
use behavior_patch::fnis;
use localization::{Key, Locale};

use crate::{
    kind::{Kind, Test},
    spec::{Broken, Case, Format},
};

/// The note of a case.
#[must_use]
pub fn note(case: &Case, locale: &Locale) -> String {
    const LOOK_FOR: Key = Key::TestModNoteLookFor;
    let mut lines = vec![syntax(case), format!("{}: {}", locale.get(LOOK_FOR), locale.get(case.motion()))];
    lines.extend(of_kind(case).into_iter().chain(of_format(case)).map(|text| locale.get(text).to_owned()));
    lines.join("\n")
}

/// What is in the patch, as an author would write it.
fn syntax(case: &Case) -> String {
    if case.format == Format::Fnis {
        // The motion of each step of a sequence is the same: once is enough, a message box has not much room.
        let mut lines: Vec<String> = case.fnis_entries().iter().flat_map(|entry| fnis::lines(&entry.what)).collect();
        let mut shown = std::collections::HashSet::new();
        lines.retain(|line| shown.insert(line.clone()));
        return lines.join("\n");
    }
    let files = case.species.files;
    let (mods, code) = match case.format {
        Format::PandoraPatch => ("Pandora_Engine/mod", case.format.code()),
        Format::NemesisExt => ("Nemesis_EngineExt/mod", case.format.code()),
        Format::Nemx => ("nemesis_engine/mods", case.format.code()),
        _ => ("Nemesis_Engine/mod", if case.broken.is_some() { "ptsfx" } else { case.format.code() }),
    };
    let machine = match (case.kind, files.pairs) {
        (Kind::Km, Some(place)) => place.kill_moves,
        (Kind::Pa, Some(place)) => place.paired,
        _ => files.root_state_machine,
    };
    let event = case.start_event();
    let event = if case.kind.is_paired() { format!("pa_{event} / {event}") } else { event };
    format!("{mods}/{code}\nstate in {machine}, wildcard on {event}\nclip sends {}", case.done_event())
}

/// If the mod of a list has its `FNIS_<namespace>_Behavior.hkx`, as all mods for FNIS do, Nemesis takes it as it is.
const NOT_NEMESIS: Key = Key::TestModNoteNemesisMotion;

/// Only its flag `-md` is known to Pandora, not these lines.
const NOT_PANDORA: Key = Key::TestModNotePandoraMotion;

fn of_kind(case: &Case) -> Vec<Key> {
    let is_fnis = case.format == Format::Fnis;
    match case.broken {
        Some(Broken::NoFile) => {
            return vec![Key::TestModNoteMissingFile];
        }
        Some(Broken::NoAnimationPath) => {
            return vec![Key::TestModNoteMissingPath];
        }
        Some(Broken::NoTransition) => {
            return vec![Key::TestModNoteMissingTransition];
        }
        None => {}
    }
    match case.kind {
        Kind::B if case.game_animation().is_some() => {
            vec![Key::TestModNoteVanillaClip]
        }
        Kind::B => vec![],
        Kind::Md | Kind::Rd | Kind::RdZ | Kind::MdRd | Kind::SMdRd => of_motion(case.kind),
        Kind::S | Kind::So => vec![Key::TestModNoteSequence],
        Kind::O if is_fnis => vec![Key::TestModNoteFnisObject],
        Kind::O => vec![Key::TestModNoteObject, Key::TestModNoteMissingPayload],
        Kind::T if is_fnis => vec![Key::TestModNoteTriggers],
        Kind::T => vec![Key::TestModNoteTriggers, Key::TestModNoteTriggerPayload],
        Kind::Ofa => vec![Key::TestModNoteOffset],
        Kind::Sub => vec![Key::TestModNoteSubfolder, NOT_NEMESIS, NOT_PANDORA],
        Kind::Known => vec![Key::TestModNoteKnown],
        Kind::Bsa => vec![Key::TestModNoteArchive],
        Kind::Fu => vec![Key::TestModNoteFurnitureIdle, Key::TestModNoteFurnitureChange],
        Kind::Fuo => vec![Key::TestModNoteFurnitureIdle, Key::TestModNoteFurnitureKeep],
        Kind::FuAv => vec![Key::TestModNoteSeatedVariable, Key::TestModNotePandoraAv],
        Kind::FuH => vec![Key::TestModNoteHeadTracking],
        Kind::FuSt => {
            vec![Key::TestModNoteKeepObject]
        }
        Kind::FuLift => vec![Key::TestModNoteFootIk],
        Kind::PaO => vec![Key::TestModNotePairObjects],
        Kind::Ch => vec![Key::TestModNoteChair],
        Kind::Pa | Kind::Km => vec![Key::TestModNotePairedIdle, Key::TestModNoteAnimationSet],
        Kind::AnimVar => vec![Key::TestModNoteVariable],
        Kind::Aa => vec![Key::TestModNoteAlternate],
    }
}

/// The kinds whose test is the motion of the animation data.
fn of_motion(kind: Kind) -> Vec<Key> {
    match kind {
        Kind::Md => vec![Key::TestModNoteMd, NOT_NEMESIS, NOT_PANDORA],
        Kind::Rd => vec![Key::TestModNoteRd, NOT_NEMESIS, NOT_PANDORA],
        Kind::RdZ => vec![Key::TestModNoteDegrees, NOT_PANDORA, Key::TestModNoteNemesisDegrees],
        // Six lines of the list leave no room for the reasons, which md and rd have.
        Kind::MdRd => vec![Key::TestModNoteMoveTurn],
        Kind::SMdRd => {
            vec![Key::TestModNoteSequenceMotion]
        }
        _ => vec![],
    }
}

fn of_format(case: &Case) -> Vec<Key> {
    // The states of these leave to their default by a transition of their own.
    const WAY_BACK: Key = Key::TestModNoteReturnState;
    const FNIS_WAY_BACK: Key = Key::TestModNoteGlobalReturn;
    const LAST_SETS_ONLY: Key = Key::TestModNotePandoraSets;
    const ONLY_NEMX: Key = Key::TestModNoteNemx;
    let has_way_back = case.species.files.return_state.is_some() && !case.kind.is_paired();
    match case.format {
        Format::Fnis if case.is_creature_pair() => vec![Key::TestModNoteCreaturePairs],
        Format::Fnis if matches!(case.kind.test(), Test::Variable | Test::Alternate) => vec![],
        Format::Fnis if matches!(case.kind, Kind::Pa | Kind::PaO) => {
            vec![Key::TestModNoteNemesisPairs]
        }
        Format::Fnis if has_way_back => vec![FNIS_WAY_BACK],
        Format::PandoraNemesis if case.kind.is_paired() => {
            vec![Key::TestModNotePandoraPairFormat, LAST_SETS_ONLY]
        }
        Format::Nemesis if case.kind.is_paired() => vec![LAST_SETS_ONLY],
        Format::PandoraNemesis => {
            vec![Key::TestModNotePandoraFormat, Key::TestModNoteNemesisSets]
        }
        Format::NemesisExt if has_way_back => vec![Key::TestModNoteDMerge, WAY_BACK],
        Format::NemesisExt => vec![Key::TestModNoteDMerge],
        Format::Nemx if has_way_back => vec![ONLY_NEMX, WAY_BACK],
        Format::Nemx => vec![ONLY_NEMX],
        Format::Nemesis | Format::PandoraPatch if has_way_back => vec![WAY_BACK],
        Format::Fnis | Format::Nemesis | Format::PandoraPatch => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_box_can_show_all_notes() {
        let locales = crate::locale::all().unwrap();
        for case in crate::all_cases() {
            for locale in &locales {
                let note = note(&case, locale);
                // The letters of Japanese are twice as wide.
                let width: usize = note.chars().map(|letter| if letter.is_ascii() { 1 } else { 2 }).sum();
                assert!(width < 700 && note.lines().count() <= 10, "{}: {width} {note}", case.label());
                assert!(!note.contains(['<', '>']), "{}: {note}", case.label());
            }
        }
    }

    #[test]
    fn the_syntax_is_that_of_the_list() {
        let case = Case { species: &crate::spec::CHARACTER, format: Format::Fnis, kind: Kind::O, broken: None };
        let line = "o -a,TPTSF_Fnis_o_done/2.70 PTSF_Fnis_o ptsf_fnis_o.hkx AnimObjectIronDagger\n";
        let note = note(&case, &Locale::english());
        assert!(note.starts_with(line), "{note}");
    }
}
