//! Text format consumed by FNIS for Modders.

use std::fmt::{Display, Write as _};

use super::{Animation, Entry, ListKind, Step, What};
use crate::Motion;

/// The lines of a definition, e.g. `b -a,TMyWave_done/2.70 MyWave wave.hkx`.
#[must_use]
pub fn lines(what: &What) -> Vec<String> {
    match what {
        What::Animation(animation) => animation_lines(animation),
        What::Variable { name, value } => vec![format!("AnimVar {name} {} {}", value.type_name(), value.word())],
        What::Alternate { prefix, groups } => {
            let sets = groups.iter().map(|(group, slots)| format!("AAset {group} {slots}"));
            std::iter::once(format!("AAprefix {prefix}")).chain(sets).collect()
        }
    }
}

fn animation_lines(animation: &Animation) -> Vec<String> {
    let motion: Vec<_> = animation.motion.iter().flat_map(|m| motion_lines(m, animation.z_angles)).collect();
    let mut lines = Vec::with_capacity(animation.steps.len());

    for (index, step) in animation.steps.iter().enumerate() {
        lines.push(step_line(animation, step, index));
        lines.extend_from_slice(&motion);
    }

    lines
}

fn step_line(animation: &Animation, step: &Step, index: usize) -> String {
    let kind = animation.kind;
    let prefix = if index == 0 { kind.name() } else { "+" };
    let objects = Objects::for_step(kind, step, index);

    let mut line = String::from(prefix);
    write_options(&mut line, animation, step, index, objects.present());

    let _ = write!(line, " {} {}", step.event, step.file);
    objects.append_to(&mut line);
    line
}

#[derive(Default)]
struct Objects<'a> {
    first: Option<&'a str>,
    second: Option<&'a str>,
}

impl<'a> Objects<'a> {
    fn for_step(kind: ListKind, step: &'a Step, index: usize) -> Self {
        if !kind.has_objects() || (kind == ListKind::Chair && index != 0) {
            return Self::default();
        }

        Self { first: step.object.as_deref(), second: step.object_of_second.as_deref().filter(|_| kind.is_paired()) }
    }

    fn present(&self) -> bool {
        self.first.is_some() || self.second.is_some()
    }

    fn append_to(&self, line: &mut String) {
        if let Some(first) = self.first {
            let _ = write!(line, " {first}");
        }

        if let Some(second) = self.second {
            let _ = write!(line, " {second}/2");
        }
    }
}

// The first option starts with " -". Later ones share the same comma-separated field.
struct Options<'a> {
    line: &'a mut String,
    separator: &'static str,
}

impl Options<'_> {
    fn push(&mut self, option: impl Display) {
        let _ = write!(self.line, "{}{option}", self.separator);
        self.separator = ",";
    }
}

fn write_options(line: &mut String, animation: &Animation, step: &Step, index: usize, has_objects: bool) {
    let kind = animation.kind;
    let last = index == animation.steps.len().saturating_sub(1);
    let mut options = Options { line, separator: " -" };

    // Acyclic clips advance or return to idle. Chairs omit this flag.
    if kind != ListKind::Chair && (index == 0 || last || kind.is_sequence()) {
        options.push("a");
    }

    // The list kind 'o' already implies the object flag.
    if has_objects && kind != ListKind::Object {
        options.push("o");
    }

    for option in &step.options {
        options.push(option);
    }

    if animation.known {
        options.push("k");
    }
    if animation.in_archive {
        options.push("bsa");
    }

    if kind.is_paired() {
        options.push(format_args!("D{:.1}", animation.duration));
    }

    if last {
        for sent in &animation.sends {
            options.push(format_args!("T{}/{:.2}", sent.event, sent.time));
        }
    }
}

/// `MD` and `RD`, below the line of their animation. FNIS stops at an `RD` without an `MD` before it: a motion that
/// only turns gets one that stays in its place.
fn motion_lines(motion: &Motion, z_angles: bool) -> impl Iterator<Item = String> + '_ {
    let end = motion.turns.last().filter(|_| motion.moves.is_empty());
    let stays = end.map(|(time, _)| format!("MD {time:.2} 0 0 0"));
    let moves = motion.moves.iter().map(|(time, [x, y, z])| format!("MD {time:.2} {x} {y} {z}")).chain(stays);

    let turns = motion.turns.iter().map(move |(time, degrees)| {
        let turn = if z_angles { degrees.to_string() } else { crate::quaternion(*degrees) };
        format!("RD {time:.2} {turn}")
    });

    moves.chain(turns)
}

/// `FNIS_<namespace>_List.txt`. `AnimVar` first, as FNIS wants.
#[must_use]
pub fn list(title: &str, entries: &[Entry]) -> String {
    let mut out = format!("' {title}\nVersion V1.0\n");

    // Two borrowed passes preserve declaration order without partitioning into two vectors.
    let variable = |entry: &&Entry| matches!(entry.what, What::Variable { .. });
    for entry in entries.iter().filter(variable).chain(entries.iter().filter(|e| !variable(e))) {
        let _ = writeln!(out, "\n' {}", entry.comment);
        for line in lines(&entry.what) {
            out.push_str(&line);
            out.push('\n');
        }
    }

    out
}
