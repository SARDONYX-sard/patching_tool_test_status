//! Write verification rows directly to the final TSV. Empty list elements preserve step indices.
use std::fmt::Write as _;

use super::{Broken, Case, part_of};

const HEADER: &str = concat!(
    "part\tspecies\tfolder\tformat\tbroken\tkind\tstart\tdone\tclip\tanimation\tmotion",
    "\tnemesis_characters\tmaster\tcharacters\tanim_data\treturn\tstep_events\tstep_files",
    "\tdone_trigger\tobject\ttriggers\tobject_of_second\n"
);

/// One row per test, in the same order as the generated mod.
#[must_use]
pub fn cases_table(cases: &[Case]) -> String {
    let mut out = String::from(HEADER);
    for case in cases {
        identity(&mut out, case);
        actor_files(&mut out, case);
        steps(&mut out, case);
    }
    out
}

fn identity(out: &mut String, case: &Case) {
    let files = case.species.files;
    let _ = write!(
        out,
        "{}\t{}\t{}\t{}\t{}\t{}\t",
        part_of(case),
        files.name,
        files.folder,
        case.format.tag(),
        case.broken.map_or("", Broken::tag),
        case.kind.name()
    );
    let _ = write!(
        out,
        "{}\t{}\t{}\t{}\t{}\t",
        case.start_event(),
        case.done_event(),
        case.clip_name(),
        case.anim_game_path(),
        case.motion_data().is_some()
    );
}

fn actor_files(out: &mut String, case: &Case) {
    let files = case.species.files;
    let _ = write!(out, "{}\t{}\t", files.nemesis_knows_characters, files.master);
    list(out, files.characters);
    list(out, files.anim_data);
    let _ = write!(out, "{}\t", files.return_event);
}

fn steps(out: &mut String, case: &Case) {
    let steps = 0..case.kind.steps();
    list(out, steps.clone().map(|i| case.step_event(i)));
    if let Some(animation) = case.game_animation() {
        let _ = write!(out, "Animations\\{}\t", animation.path);
    } else {
        for i in steps.clone() {
            if i > 0 {
                out.push(';');
            }
            let _ = write!(out, "Animations\\{}\\{}", case.anim_folder(), case.step_file(i));
        }
        out.push('\t');
    }
    let _ = write!(out, "{}\t", case.kind.has_done_trigger());
    list(out, steps.map(|i| case.kind.object(i).unwrap_or_default()));
    list(out, case.trigger_events());
    let _ = writeln!(out, "{}", case.kind.object_of_second().unwrap_or_default());
}

fn list(out: &mut String, items: impl IntoIterator<Item = impl AsRef<str>>) {
    for (i, item) in items.into_iter().enumerate() {
        if i > 0 {
            out.push(';');
        }
        out.push_str(item.as_ref());
    }
    out.push('\t');
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn object_slots_do_not_shift_when_a_step_is_empty() {
        let mut out = String::new();
        list(&mut out, ["", "Sword", ""]);
        assert_eq!(out, ";Sword;\t");
    }
}
