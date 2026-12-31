//! File layout and placeholders for each patch syntax.

use crate::actors::ActorFiles;

/// The variants of the format of Nemesis patches.
///
/// ```text
///          folder             a behavior                                        its animation data
/// Nemesis  Nemesis_Engine     trollbehavior/ (Nemesis knows it by name)         of Nemesis
/// Pandora  Nemesis_Engine     trollbehavior/                                    of Pandora
/// Ext      Nemesis_EngineExt  meshes/actors/troll/behaviors/trollbehavior.bin/  of Nemesis
/// Nemx     nemesis_engine     meshes/actors/troll/behaviors/trollbehavior.nemx  of its own
/// ```
///
/// and what is in them:
///
/// ```text
///          added lines                                     a new object  the number of an event
/// Nemx     <!-- MOD_CODE_OPEN ~mymod~ --> .. MOD_CODE_CLOSE  #mymod~0      $@EventID[name]$
/// others   <!-- MOD_CODE ~mymod~ OPEN --> .. CLOSE           #mymod$0      $eventID[name]$
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    Nemesis,
    /// That of Pandora for the animation data, which d-merge reads too. Nemesis stops at it (ERR 2004).
    ///
    /// The animation sets stay in that of Nemesis. Pandora has one of its own for them too, a list of
    /// files for all sets of a project (`animationsetdatasinglefile/DefaultMale.txt`) or for one
    /// (`DefaultMale/<set>.txt`), but d-merge does not read it.
    Pandora,
    /// Only d-merge reads it. A behavior or character file has its path, so that any can be patched: see
    /// [`ActorFiles::nemesis_knows_characters`].
    Ext,
    /// The rewrite of Nemesis (2.0) reads only this, and nothing else does. A behavior is one file with all that is
    /// changed in it, at its path, so that any can be patched.
    Nemx,
}

impl Syntax {
    /// The folder with the mods.
    pub(super) const fn mods(self) -> &'static str {
        match self {
            Self::Nemesis | Self::Pandora => "Nemesis_Engine/mod",
            Self::Ext => "Nemesis_EngineExt/mod",
            Self::Nemx => "nemesis_engine/mods",
        }
    }

    /// Where the patches of a file of an actor are in the mod: a folder with a file for each object, or the one file.
    pub(super) fn place_of(self, actor: &ActorFiles, file: &str) -> String {
        let whole = |extension| format!("{}.{extension}", actor.path(file.strip_suffix(".hkx").unwrap_or(file)));

        match self {
            Self::Nemesis | Self::Pandora => stem(file).to_owned(),
            Self::Ext => whole("bin"),
            Self::Nemx => whole("nemx"),
        }
    }

    /// The name of the new object `index` of a mod.
    pub(super) fn object_name(self, code: &str, index: usize) -> String {
        match self {
            Self::Nemesis | Self::Pandora | Self::Ext => format!("#{code}${index}"),
            Self::Nemx => format!("#{code}~{index}"),
        }
    }

    /// `$eventID[name]$`: the patcher writes the number of the event in the merged behavior.
    pub(super) fn event_id(self, name: &str) -> String {
        match self {
            Self::Nemesis | Self::Pandora | Self::Ext => format!("$eventID[{name}]$"),
            Self::Nemx => format!("$@EventID[{name}]$"),
        }
    }

    pub(super) fn variable_id(self, name: &str) -> String {
        match self {
            Self::Nemesis | Self::Pandora | Self::Ext => format!("$variableID[{name}]$"),
            Self::Nemx => format!("$@VariableID[{name}]$"),
        }
    }

    /// Lines between the markers of the mod `code`.
    pub(crate) fn marked(self, code: &str, lines: &str) -> String {
        let lines = lines.strip_suffix('\n').unwrap_or(lines);

        match self {
            Self::Nemesis | Self::Pandora | Self::Ext => {
                format!("<!-- MOD_CODE ~{code}~ OPEN -->\n{lines}\n<!-- CLOSE -->\n")
            }
            Self::Nemx => format!("<!-- MOD_CODE_OPEN ~{code}~ -->\n{lines}\n<!-- MOD_CODE_CLOSE -->\n"),
        }
    }

    /// Whether the event of a pair is in its own state machine, and not in the wildcards of the game (`#0725`, `#0789`).
    ///
    /// Nemesis has templates for these two (FNIS `pa` and `km`). In an object of a template it writes the numbers of
    /// `$eventID[...]$` only between its own markers: that of a mod stays as text, and the number becomes 0. That is
    /// `FootLeft`: each step of a human would start the pair.
    pub(super) fn pair_has_own_wildcard(self, actor: &ActorFiles) -> bool {
        matches!(self, Self::Nemesis) && actor.is_character()
    }

    pub(super) const fn can_patch_characters(self, actor: &ActorFiles) -> bool {
        matches!(self, Self::Ext | Self::Nemx) || actor.nemesis_knows_characters
    }
}

/// `characters female/defaultfemale.hkx` -> `defaultfemale`
#[must_use]
pub fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".hkx").unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_of_the_patched_files() {
        let troll = &crate::actors::TROLL;
        assert_eq!(Syntax::Nemesis.place_of(troll, troll.master), "trollbehavior");
        assert_eq!(Syntax::Ext.place_of(troll, "characters/troll.hkx"), "meshes/actors/troll/characters/troll.bin");
        let place = "meshes/actors/troll/behaviors/trollbehavior.nemx";
        assert_eq!(Syntax::Nemx.place_of(troll, troll.master), place);
        assert!(Syntax::Ext.can_patch_characters(troll) && !Syntax::Pandora.can_patch_characters(troll));
    }
}
