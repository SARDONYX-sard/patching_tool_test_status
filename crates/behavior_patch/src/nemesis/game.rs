//! Lookup of vanilla objects needed by each actor's patches.

use std::collections::{BTreeMap, btree_map::Entry};

use super::stem;
use crate::{GameFiles, actors::ActorFiles, anim_sets::AnimSets, vanilla::Behavior};

/// The behaviors of one kind of actor, and the names of the objects that are patched.
#[derive(Debug)]
pub(super) struct Templates {
    pub(super) master: Behavior,
    /// `defaultmale`, ...
    pub(super) characters: Vec<(String, Behavior)>,
    pub(super) string_data: String,
    pub(super) graph_data: String,
    pub(super) character_data: String,
}

impl Templates {
    fn read(files: &GameFiles, actor: &ActorFiles) -> Result<Self, String> {
        let read = |file: &str| Behavior::read(files, &actor.path(file));
        let master = read(actor.master)?;

        let characters = actor
            .characters
            .iter()
            .map(|file| {
                let behavior = read(file)?;
                Ok::<_, String>((stem(file).to_owned(), behavior))
            })
            .collect::<Result<Vec<_>, _>>()?;

        let missing = |what: &str| format!("{}: no {what} in the behaviors", actor.name);
        let string_data =
            master.first_of_class("hkbBehaviorGraphStringData").ok_or_else(|| missing("string data"))?.to_owned();
        let graph_data = master.first_of_class("hkbBehaviorGraphData").ok_or_else(|| missing("graph data"))?.to_owned();

        // The clips end with it: an event that the creature does not know would never end them.
        master
            .index_in(&string_data, "eventNames", actor.return_event)
            .ok_or_else(|| missing(&format!("event `{}`", actor.return_event)))?;

        let character_data = characters
            .first()
            .and_then(|(_, file)| file.first_of_class("hkbCharacterStringData"))
            .ok_or_else(|| missing("character"))?
            .to_owned();

        Ok(Self { master, characters, string_data, graph_data, character_data })
    }

    /// The object with the wildcard transitions of a state machine.
    pub(super) fn wildcards(&self, machine: &str) -> Result<&str, String> {
        let name = self.master.field(machine, "wildcardTransitions").filter(|name| name.starts_with('#'));
        name.ok_or_else(|| format!("no wildcard transitions of {machine}"))
    }

    pub(super) fn has_event(&self, event: &str) -> bool {
        self.master.index_in(&self.string_data, "eventNames", event).is_some()
    }
}

/// The files of the game that the patches are made from, of the actors that they are for.
#[derive(Debug)]
pub struct Game {
    pub(super) templates: BTreeMap<&'static str, Templates>,
    pub(super) sets: AnimSets,
}

impl Game {
    /// # Errors
    /// A file is missing, or does not have the objects.
    pub fn read(files: &GameFiles, actors: impl IntoIterator<Item = &'static ActorFiles>) -> Result<Self, String> {
        let mut templates = BTreeMap::new();
        for actor in actors {
            if let Entry::Vacant(entry) = templates.entry(actor.name) {
                entry.insert(Templates::read(files, actor)?);
            }
        }

        Ok(Self { templates, sets: AnimSets::read(files)? })
    }

    pub(super) fn templates(&self, actor: &ActorFiles) -> Result<&Templates, String> {
        self.templates.get(actor.name).ok_or_else(|| format!("the behaviors of {} were not read", actor.name))
    }
}
