//! Write objects and array additions to Nemesis-style patch files.

use std::fmt::Write as _;

use super::{Edits, Machine, ModInfo, Syntax, Templates};
use crate::{
    Files,
    actors::ActorFiles,
    hkb::{self, xml_lines},
    vanilla::{self, Behavior},
};

/// The files of a mod for Nemesis, as they are made.
pub(super) struct Patches<'a> {
    pub(super) files: Files,
    /// e.g. `Nemesis_Engine/mod/mymod`
    pub(super) root: String,
    pub(super) code: &'a str,
    pub(super) syntax: Syntax,
}

impl<'a> Patches<'a> {
    pub(super) fn new(info: &ModInfo<'a>, syntax: Syntax) -> Self {
        let code = info.code;
        let root = format!("{}/{code}", syntax.mods());

        let mut files = Files::new();
        files.insert(format!("{root}/info.ini"), info_ini(info).into_bytes());

        Self { files, root, code, syntax }
    }

    fn add_characters(
        &mut self,
        actor: &ActorFiles,
        templates: &Templates,
        animations: &[String],
    ) -> Result<(), String> {
        if animations.is_empty() || !self.syntax.can_patch_characters(actor) {
            return Ok(());
        }

        let paths = hkb::strings(animations, 4);
        for (file, (_, behavior)) in actor.characters.iter().zip(&templates.characters) {
            let place = self.syntax.place_of(actor, file);
            self.append(&place, behavior, &templates.character_data, "animationNames", &paths)?;
        }

        Ok(())
    }

    /// A whole object for the patches at `place`, see [`Syntax::place_of`].
    fn object(&mut self, place: &str, name: &str, xml: String) {
        let root = &self.root;

        if self.syntax == Syntax::Nemx {
            let all = self.files.entry(format!("{root}/{place}")).or_default();
            all.extend_from_slice(xml.as_bytes());
            all.push(b'\n');
        } else {
            self.files.insert(format!("{root}/{place}/{name}.txt"), xml.into_bytes());
        }
    }

    /// `lines` at the end of an array of an object of the game.
    fn append(&mut self, place: &str, behavior: &Behavior, name: &str, field: &str, lines: &str) -> Result<(), String> {
        let object = behavior.object(name).ok_or_else(|| format!("{place}: no object {name}"))?;
        let object = vanilla::nemesis_object(object);
        let block = self.syntax.marked(self.code, lines);

        let is_nemx = self.syntax == Syntax::Nemx;
        let append = if is_nemx { vanilla::nemx_append } else { vanilla::nemesis_append };
        self.object(place, name, append(&object, field, &block)?);
        Ok(())
    }

    pub(super) fn add_actor(
        &mut self,
        actor: &ActorFiles,
        templates: &Templates,
        edits: Edits<'_>,
    ) -> Result<(), String> {
        let master = &templates.master;
        let place = self.syntax.place_of(actor, actor.master);

        let events = hkb::strings(&edits.events, 4);
        self.append(&place, master, &templates.string_data, "eventNames", &events)?;

        let infos = hkb::event_infos(edits.events.len(), 4);
        self.append(&place, master, &templates.graph_data, "eventInfos", &infos)?;

        for machine in edits.machines {
            self.add_machine(&place, templates, machine)?;
        }

        for object in &edits.objects {
            let mut xml = String::new();
            hkb::write_object(&mut xml, object, self.syntax.id_macro(), 2)?;
            self.object(&place, &object.name, xml);
        }

        self.add_characters(actor, templates, &edits.animations)
    }

    fn add_machine(&mut self, place: &str, templates: &Templates, machine: Machine<'_>) -> Result<(), String> {
        let mut states = String::new();
        for state in &machine.states {
            let _ = writeln!(states, xml_lines!(4 "{}"), state);
        }
        self.append(place, &templates.master, machine.name, "states", &states)?;

        if machine.transitions.is_empty() {
            return Ok(());
        }

        let target = templates.wildcards(machine.name)?;
        let mut xml = String::new();
        for transition in machine.transitions {
            hkb::write_element(&mut xml, &hkb::transition(transition)?, self.syntax.id_macro(), 4)?;
        }

        self.append(place, &templates.master, target, "transitions", &xml)
    }
}

fn info_ini(info: &ModInfo<'_>) -> String {
    format!("name={}\nauthor={}\nsite=null\nauto=null\n", info.name, info.author)
}
