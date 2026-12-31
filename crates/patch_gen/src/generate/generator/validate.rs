//! Validate input before opening game archives or writing any patches.
use std::collections::HashSet;

use super::{Format, Generator, Item, ItemType, ModFile, list_file, steps_of};
impl Generator {
    /// Those of the whole file.
    pub(super) fn problems(&self) -> Vec<String> {
        let ModFile { name, author, code, formats, .. } = &self.file;
        let mut problems = Vec::new();
        let mut check = |ok: bool, what: std::fmt::Arguments<'_>| {
            if !ok {
                problems.push(what.to_string());
            }
        };
        let is_line = |text: &str| !text.contains(char::is_control);
        check(is_line(name) && is_line(author), format_args!("`name`, `author`: must be one line"));
        check(!formats.is_empty(), format_args!("`formats`: there is none"));
        let is_word = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric());
        check(
            is_word(code) && (4..=6).contains(&code.len()) && code != "vanilla",
            format_args!("`code`: `{code}` must have 4 to 6 letters or digits, as Nemesis wants it"),
        );
        let namespace = self.namespace();
        let is_name = !namespace.is_empty() && namespace.chars().all(|c| c.is_ascii_alphanumeric() || "_-".contains(c));
        check(is_name, format_args!("`namespace`: `{namespace}` may have letters, digits, `_` and `-`"));

        let fnis_only = !self.file.variables.is_empty() || !self.file.alternates.is_empty();
        check(
            !fnis_only || formats.contains(&Format::Fnis),
            format_args!("`variables`, `alternates`: only the format `fnis` has them"),
        );
        let variables = self.file.variables.iter().map(|one| (&one.actors, &one.name));
        for (actors, word) in variables.chain(self.file.alternates.iter().map(|one| (&one.actors, &one.prefix))) {
            check(is_token(word), format_args!("`{word}`: no spaces, and only ASCII"));
            for actor in actors {
                if let Err(what) = self.actor(actor) {
                    check(false, format_args!("`{word}`: {what}"));
                }
            }
        }
        for group in self.file.alternates.iter().flat_map(|one| &one.groups) {
            check(is_token(&group.name), format_args!("`{}`: no spaces, and only ASCII", group.name));
            for file in &group.files {
                check(is_relative(file), format_args!("`{file}`: not a path in the folder of the mod"));
            }
        }

        // An event starts one animation of an actor.
        for &format in formats {
            let mut known = HashSet::new();
            for (item, item_name) in self.items(format) {
                for (actor, step) in item.actors.iter().flat_map(|actor| steps_of(item).map(move |s| (actor, s))) {
                    let is_new = known.insert((actor, step.event.to_ascii_lowercase()));
                    check(is_new, format_args!("{item_name}: `{actor}` has the event `{}` twice", step.event));
                }
            }
        }
        problems
    }

    /// Those of an animation in a format. A format never leaves out something silently.
    pub(super) fn problems_in(&self, format: Format, item: &Item) -> Vec<String> {
        let mut problems = Vec::new();
        let mut check = |ok: bool, what: &str| {
            if !ok {
                problems.push(what.to_owned());
            }
        };
        let is_pair = matches!(item.kind, ItemType::Paired | ItemType::KillMove);
        let is_play = item.kind == ItemType::Play;

        let is_single = item.event.is_some() && (item.file.is_some() != item.path.is_some()) && item.steps.is_empty();
        let is_list = item.event.is_none() && item.file.is_none() && item.path.is_none() && !item.steps.is_empty();
        check(is_single || is_list, "needs `event` with either `file` or `path`, or else `steps`");
        check(
            steps_of(item).nth(1).is_none() || !(is_play || is_pair || item.kind == ItemType::OffsetArm),
            "this type has one animation, not `steps`",
        );
        check(!item.actors.is_empty(), "`actors`: there is none");
        for text in steps_of(item)
            .map(|step| step.event)
            .chain(item.sends.iter().map(|sent| sent.event.as_str()))
            .chain(item.clip.as_deref())
        {
            if !is_token(text) {
                check(false, &format!("`{text}`: no spaces, commas or slashes, and only ASCII"));
            }
        }
        for text in item.sends.iter().filter_map(|sent| sent.payload.as_ref()).chain(&item.object) {
            if !is_token(text) {
                check(false, &format!("`{text}`: no spaces, and only ASCII"));
            }
        }
        if item.object.is_some() {
            check(is_play || item.kind == ItemType::Chair, "`object`: only for `play` and `chair`");
        }
        for file in steps_of(item).map(|step| step.file).chain(item.path.as_deref()) {
            if !is_relative(file) {
                check(false, &format!("`{file}`: a path without spaces, that ends with .hkx"));
            }
        }
        check(item.register || item.path.is_some(), "`register`: false is only for a `path`");
        check(!is_pair || item.path.is_none() || item.register, "`register`: a pair needs it");
        check(is_play || item.motion.is_none(), "`motion`: only for `play`");
        check(is_play || item.clip.is_none(), "`clip`: only for `play`");
        check_timing(item, &mut check);
        check_format(item, format, &mut check);
        self.check_actors(item, format, &mut check);
        problems
    }
    fn check_actors(&self, item: &Item, format: Format, check: &mut impl FnMut(bool, &str)) {
        let in_format = |what: &str| format!("{what}. Leave the format `{}` out with `formats`", format.name());
        let is_fnis = format == Format::Fnis;
        let is_pair = matches!(item.kind, ItemType::Paired | ItemType::KillMove);
        for name in &item.actors {
            let actor = match self.actor(name) {
                Ok(actor) => actor,
                Err(what) => {
                    check(false, &what);
                    continue;
                }
            };
            check(!is_pair || is_fnis || actor.pairs.is_some(), &in_format(&format!("`{name}` has no pairs")));
            let is_nemesis = matches!(format, Format::Nemesis | Format::PandoraNemesis);
            check(
                !is_nemesis || actor.nemesis_knows_characters || !item.register,
                &in_format(&format!(
                    "Nemesis cannot add animations to `{name}`: use `nemesis_ext`, or a `path` that the game has with \
                     `register: false`"
                )),
            );
        }
    }
}
fn check_timing(item: &Item, check: &mut impl FnMut(bool, &str)) {
    let times = item.sends.iter().map(|sent| sent.time);
    let motion = item
        .motion
        .iter()
        .flat_map(|motion| motion.moves.iter().map(|one| one.time).chain(motion.turns.iter().map(|one| one.time)));
    if let Some(motion) = &item.motion {
        let in_order =
            motion.moves.is_sorted_by(|a, b| a.time < b.time) && motion.turns.is_sorted_by(|a, b| a.time < b.time);
        check(in_order, "`motion`: each `time` must be later than the one before");
    }
    let duration = item.duration.unwrap_or(f32::MAX);
    check(duration > 0.0, "`duration`: must be more than 0");
    check(times.chain(motion).all(|time| (0.0..=duration).contains(&time)), "a `time` is not within the `duration`");
}
fn check_format(item: &Item, format: Format, check: &mut impl FnMut(bool, &str)) {
    let mut check = |valid: bool, what: &str| {
        if !valid {
            check(false, &format!("{what}. Leave the format `{}` out with `formats`", format.name()));
        }
    };
    let is_fnis = format == Format::Fnis;
    let is_pair = matches!(item.kind, ItemType::Paired | ItemType::KillMove);
    let is_play = item.kind == ItemType::Play;
    if is_fnis {
        check(
            item.path.as_deref().is_none_or(|path| list_file(path).is_some()),
            "`path`: FNIS plays only files in `Animations`",
        );
        check(item.sends.iter().all(|sent| sent.payload.is_none()), "`payload`: an FNIS list has none");
    } else {
        check(is_play || is_pair, "this type is only in FNIS");
        check(item.object.is_none() || is_play, "`object`: only for `play`");
    }
    if format == Format::Pandora {
        check(!is_pair, "a Pandora patch cannot have animations of two actors");
        check(item.motion.is_none(), "`motion`: a Pandora patch cannot have it");
    }
    if format == Format::Nemx {
        check(
            item.motion.is_none() || item.register,
            "`motion`: an animation of the game has one already, of the same number",
        );
    }
}
/// Can it be a word in a line of an FNIS list, in XML, and in the name of a file?
fn is_token(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_graphic() && !r#"<>&"',/\:*?|$#"#.contains(c))
}

/// Does it stay in the folder it is in?
fn is_relative(file: &str) -> bool {
    let mut parts = file.split(['/', '\\']);
    file.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("hkx"))
        && parts.all(|part| part != ".." && part != "." && is_token(part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animation_paths_accept_uppercase_but_reject_parent_components() {
        assert!(is_relative("folder/Wave.HKX"));
        assert!(!is_relative("../Wave.hkx"));
        assert!(!is_relative("Wave.hkx.bak"));
    }
}
