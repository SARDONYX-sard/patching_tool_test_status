//! What the game shows when a test actor is asked: the syntax of the patch, what it proves, and what to look out for.
//!
//! A message box has room for about 12 lines, and takes `<` for the start of a tag.
use behavior_patch::fnis;

use crate::{
    kind::{Kind, Test},
    locale::Locale,
    spec::{Broken, Case, Format},
};

/// The note of a case.
#[must_use]
pub fn note(case: &Case, locale: &Locale) -> String {
    const LOOK_FOR: &str = "Look for";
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
const NOT_NEMESIS: &str = "NG with Nemesis: it writes the motion for a clip Nemesis_Basic_Animation_1, _2, ..., but the behavior of the FNIS mod has the name above. The actor stays.";

/// Only its flag `-md` is known to Pandora, not these lines.
const NOT_PANDORA: &str = "Pandora does not read the MD and RD lines of FNIS lists: the actor stays.";

fn of_kind(case: &Case) -> Vec<&'static str> {
    let is_fnis = case.format == Format::Fnis;
    match case.broken {
        Some(Broken::NoFile) => {
            return vec!["Broken on purpose: the file is missing. A patcher may stop at it."];
        }
        Some(Broken::NoAnimationPath) => {
            return vec!["Broken on purpose: not in animationNames. The events come, but nothing moves."];
        }
        Some(Broken::NoTransition) => {
            return vec!["Broken on purpose: no transition. NG is right."];
        }
        None => {}
    }
    match case.kind {
        Kind::B if case.game_animation().is_some() => {
            vec!["Nemesis cannot add animations to this creature: the state plays one of the game."]
        }
        Kind::B => vec![],
        Kind::Md | Kind::Rd | Kind::RdZ | Kind::MdRd | Kind::SMdRd => of_motion(case.kind),
        Kind::S | Kind::So => vec!["Each step ends into the next one: the done event is sent by the last."],
        Kind::O if is_fnis => vec!["Entering the state sends AnimObjLoad and AnimObjDraw, with the object as payload."],
        Kind::O => vec![
            "Entering the state sends AnimObjLoad and AnimObjDraw with the payload (hkbStringEventPayload) AnimObjectIronDagger.",
            "OK but no dagger: the payload was lost.",
        ],
        Kind::T if is_fnis => vec!["OK only if all triggers came in order. The sound (a hammer) must be heard."],
        Kind::T => vec![
            "OK only if all triggers came in order. The sound (a hammer) must be heard.",
            "AnimObjLoad, AnimObjDraw are triggers with a payload: the dagger comes and goes while it plays.",
        ],
        Kind::Ofa => vec!["FNIS drops the triggers of an offset arm: only a person can tell."],
        Kind::Sub => vec![
            "The file is in a folder of the mod, and so is the clip: PTSF_sub\\ptsf_fnis_sub. If the arm moves but the actor stays, the patcher wrote the name without the folder.",
            NOT_NEMESIS,
            NOT_PANDORA,
        ],
        Kind::Known => vec!["-k: the game has the animation already. The patcher must not look for it in the mod."],
        Kind::Bsa => vec![
            "-bsa only tells FNIS not to look for the file. If the events come but nothing moves, the patcher left it out of animationNames, as only -k should.",
        ],
        Kind::Fu => vec![
            "The Idles of the plugin have the events. Without a furniture nothing would play.",
            "Each animation shows its own object, and takes it away. Hands empty while the arms are up: NG.",
        ],
        Kind::Fuo => vec![
            "The Idles of the plugin have the events. Without a furniture nothing would play.",
            "The second and the third animation have the same object, so it stays in between, and goes at the end.",
        ],
        Kind::FuAv => vec![
            "OK only if the script reads PTSF_FnisSeated as on while the actor sits. FNIS adds the variable to mt_behavior for -AV.",
            "NG with Pandora: it does not know -AV.",
        ],
        Kind::FuH => vec![
            "Head tracking is off in the whole furniture; with -h in one animation, only in the others. Walk around the chair.",
        ],
        Kind::FuSt => {
            vec!["-st of the last animation: AnimObjectUnequip is not sent at its end. Empty hands after it: NG."]
        }
        Kind::FuLift => vec![
            "An MD with z more than 1 lifts the actor, so FNIS switches bHumanoidFootIKEnable off: else the feet are pulled to the ground. OK if the script reads it as off.",
        ],
        Kind::PaO => vec![
            "AnimObjects of pa and km are of the first actor, or with /1; with /2 of the second. Both in one hand, or none: NG.",
        ],
        Kind::Ch => vec!["Sent while sitting. After the first animation the others come by chance. IdleStop ends it."],
        Kind::Pa | Kind::Km => vec![
            "An Idle with pa_EVENT starts it; the game sends EVENT to the target.",
            "Both actors need the file in an animation set (animationsetdatasinglefile): else they only stand or fall.",
        ],
        Kind::AnimVar => vec![
            "The behavior of the mod has the variable; d-merge adds it to 0_master too. Scripts read it with GetAnimationVariableInt.",
        ],
        Kind::Aa => vec![
            "Each time you activate it, the next idle: two slots, then that of the game. They are played if the variable FNISaa_mtidle has their number.",
        ],
    }
}

/// The kinds whose test is the motion of the animation data.
fn of_motion(kind: Kind) -> Vec<&'static str> {
    match kind {
        Kind::Md => vec![
            "MD is in animationdatasinglefile, found by the NAME OF THE CLIP: namespace_file, not the event.",
            NOT_NEMESIS,
            NOT_PANDORA,
        ],
        Kind::Rd => vec![
            "RD is in the same data as MD. Without bAnimationDriven in the state, the actor does not turn.",
            NOT_NEMESIS,
            NOT_PANDORA,
        ],
        Kind::RdZ => vec![
            "RD with one number, degrees around the vertical axis. FNIS, d-merge and the new Nemesis read it.",
            NOT_PANDORA,
            "Nemesis stops at it (ERR 1088): it wants the 4 numbers of a quaternion, as the test rd has them.",
        ],
        // Six lines of the list leave no room for the reasons, which md and rd have.
        Kind::MdRd => vec!["Moves and turns at the same time. As md and rd, NG with Nemesis and Pandora."],
        Kind::SMdRd => {
            vec!["Each step has a motion of its own: both must move. As md and rd, NG with Nemesis and Pandora."]
        }
        _ => vec![],
    }
}

fn of_format(case: &Case) -> Vec<&'static str> {
    // The states of these leave to their default by a transition of their own.
    const WAY_BACK: &str = "The state needs its own transition back on returnToDefault: without, it plays only once.";
    const FNIS_WAY_BACK: &str =
        "FNIS makes returnToDefault global in this creature. Without: OK once, NG if the same test is played again.";
    const LAST_SETS_ONLY: &str = "NG with Pandora, if the pairs of Nemesis and of Pandora Nemesis syntax are both installed? A bug of Pandora: of all patches that add animation sets ($header$.txt), only the last one keeps them.";
    const ONLY_NEMX: &str = "A .nemx patch: only the rewritten Nemesis (2.0) reads it.";
    let has_way_back = case.species.files.return_state.is_some() && !case.kind.is_paired();
    match case.format {
        Format::Fnis if case.is_creature_pair() => vec!["Lines of creatures for pa and km: only d-merge reads them."],
        Format::Fnis if matches!(case.kind.test(), Test::Variable | Test::Alternate) => vec![],
        Format::Fnis if matches!(case.kind, Kind::Pa | Kind::PaO) => {
            vec!["NG with Nemesis: it adds the animations of km to an animation set, but not those of pa."]
        }
        Format::Fnis if has_way_back => vec![FNIS_WAY_BACK],
        Format::PandoraNemesis if case.kind.is_paired() => {
            vec!["Nemesis stops at it (ERR 2004), as its animation data is in the syntax of Pandora.", LAST_SETS_ONLY]
        }
        Format::Nemesis if case.kind.is_paired() => vec![LAST_SETS_ONLY],
        Format::PandoraNemesis => {
            vec![
                "Its animation data is in the syntax of Pandora: Nemesis stops at it (ERR 2004).",
                "Its animation sets are in that of Nemesis: d-merge does not read Pandora's for them.",
            ]
        }
        Format::NemesisExt if has_way_back => vec!["Only d-merge reads it.", WAY_BACK],
        Format::NemesisExt => vec!["Only d-merge reads it."],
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
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locales");
        let locales = Locale::read_all(&folder).unwrap();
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
