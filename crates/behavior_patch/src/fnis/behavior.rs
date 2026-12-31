//! Generate the idle state machine and the nested state machines of sequences.

use std::collections::HashMap;

use events::{Animations, DEFAULT_EVENT};

use super::{ActorFiles, Animation, Entry, ListKind, Step, Value, What, animation_path, clip_name};
use crate::hkb::{self, Id, IdMacro, NamedObject, StateEvents, Text, Transition, Trigger, xml_lines};

mod basic;
mod data;
mod events;
mod sequence;

/// `FNIS_<namespace>_Behavior.hkx` as XML, for the list of `actor`: to read or compare it.
/// [`super::fnis_mod`] makes the file from the same objects, without this.
///
/// # Errors
/// An object does not fit to its class.
pub fn behavior(namespace: &str, actor: &ActorFiles, entries: &[Entry]) -> Result<String, String> {
    let mut xml = String::from(HEADER);
    for object in objects(namespace, actor, entries)? {
        hkb::write_object(&mut xml, &object, IdMacro::Standard, 2)?;
    }
    xml.push_str(FOOTER);
    Ok(xml)
}

/// All objects of the behavior. The root is `#0051`.
pub(super) fn objects<'a>(
    namespace: &str,
    actor: &'a ActorFiles,
    entries: &'a [Entry],
) -> Result<Vec<NamedObject<'a>>, String> {
    let animations = Animations::from_entries(entries);
    let events = animations.events(actor);

    let mut objects = Vec::new();
    data::add_tables(&mut objects, &events, entries)?;

    let index = (0..).zip(&events).map(|(id, name)| (name.as_ref(), id)).collect();
    let graph = Graph { namespace, stops_head: actor.is_character(), index };
    graph.add_machines(&mut objects, &animations)?;

    data::add_graph_and_root(&mut objects)?;
    Ok(objects)
}

const HEADER: &str = xml_lines! {
    0 r#"<?xml version="1.0" encoding="ascii"?>"#,
    0 r##"<hkpackfile classversion="8" contentsversion="hk_2010.2.0-r1" toplevelobject="#0051">"##,
    0 "",
      1 r#"<hksection name="__data__">"#,
    0 "",
};

const FOOTER: &str = xml_lines! {
    0 "",
      1 "</hksection>",
    0 "",
    0 "</hkpackfile>",
};

const FIRST_SEQUENCE: i32 = 99;
const IDLE_STATE: &str = "#0100";
const BLEND: &str = "#0200";

/// Index of `bAnimationDriven`.
const ANIMATION_DRIVEN: i32 = 0;

/// Numbers of objects, in serialization order.
struct Names(usize);

impl Names {
    fn next(&mut self) -> String {
        let name = format!("#{:04}", self.0);
        self.0 = self.0.saturating_add(1);
        name
    }
}

struct Machine<'a> {
    states: Vec<Text<'a>>,
    transitions: Vec<Transition<'a>>,
}

impl<'a> Machine<'a> {
    fn with_capacity(count: usize) -> Self {
        Self { states: Vec::with_capacity(count), transitions: Vec::with_capacity(count) }
    }

    fn add(&mut self, state: String, transition: Transition<'a>) {
        self.states.push(state.into());
        self.transitions.push(transition);
    }
}

struct Graph<'g> {
    namespace: &'g str,
    stops_head: bool,
    index: HashMap<&'g str, i32>,
}

impl Graph<'_> {
    fn id(&self, event: &str) -> Id<'static> {
        Id::Index(self.index[event])
    }

    fn sent_triggers<'a>(&self, animation: &Animation) -> impl Iterator<Item = Trigger<'a>> {
        animation.sends.iter().map(|sent| Trigger::new(sent.time, self.id(&sent.event)))
    }

    fn add_machines<'a>(&self, out: &mut Vec<NamedObject<'a>>, animations: &Animations<'a>) -> Result<(), String> {
        out.push(NamedObject::new(BLEND, hkb::blending_effect("FNIS_06sec_BlendTransition")?));

        let mut names = Names(1000);
        let needs_placeholder = animations.basics.is_empty() && animations.sequences.is_empty();
        let idle =
            if needs_placeholder { self.unused_idle(out)? } else { self.basics(&animations.basics, &mut names, out)? };

        let has_idle = needs_placeholder || !animations.basics.is_empty();
        let root = self.sequences(&animations.sequences, has_idle, &mut names, out)?;

        out.push(NamedObject::new("#0300", hkb::transition_array(idle.transitions)?));
        out.push(NamedObject::new("#0301", hkb::transition_array(root.transitions)?));

        let idle_state = hkb::state_info("FNISIdles", 0, "#0101", StateEvents::default())?;
        out.push(NamedObject::new(IDLE_STATE, idle_state));

        let idle_machine = hkb::state_machine("FNISIdlesBehavior", 0, idle.states, Some("#0300".into()), None)?;
        out.push(NamedObject::new("#0101", idle_machine));

        let start = if has_idle { 0 } else { FIRST_SEQUENCE };
        let root_machine = hkb::state_machine("FNIS_RootBehavior", start, root.states, Some("#0301".into()), None)?;
        out.push(NamedObject::new("#0056", root_machine));

        Ok(())
    }

    // Pair-only and AA-only lists still need a start state. No event targets it.
    fn unused_idle<'a>(&self, out: &mut Vec<NamedObject<'a>>) -> Result<Machine<'a>, String> {
        let path = animation_path(self.namespace, "unused.hkx");
        let name = clip_name(self.namespace, "unused");

        out.push(NamedObject::new("#1000", hkb::state_info("Unused", 0, "#1001", StateEvents::default())?));
        out.push(NamedObject::new("#1001", hkb::clip_generator(name, path, None, false)?));

        Ok(Machine { states: vec!["#1000".into()], transitions: Vec::new() })
    }

    fn add_clip<'a>(
        &self,
        out: &mut Vec<NamedObject<'a>>,
        file: &str,
        clip: String,
        triggers: String,
        sent: Vec<Trigger<'a>>,
    ) -> Result<(), String> {
        let name = clip_name(self.namespace, file);
        let path = animation_path(self.namespace, file);

        out.push(NamedObject::new(clip, hkb::clip_generator(name, path, Some(triggers.clone().into()), true)?));
        out.push(NamedObject::new(triggers, hkb::clip_triggers(sent)?));
        Ok(())
    }
}

fn return_trigger<'a>() -> Trigger<'a> {
    Trigger::before_end(-0.05, Id::Index(DEFAULT_EVENT))
}

fn transition(event: Id<'_>, to_state_id: i32, global: bool, to_nested_state_id: Option<i32>) -> Transition<'_> {
    Transition { event, to_state_id, effect: Some(BLEND.into()), global, to_nested_state_id }
}

// Sets `bAnimationDriven` as long as `generator` is active, and returns what to use in its place.
fn animation_driven(
    out: &mut Vec<NamedObject<'_>>,
    names: &mut Names,
    event: &str,
    generator: String,
) -> Result<String, String> {
    let driven = hkb::animation_driven(|| names.next(), event, generator, Id::Index(ANIMATION_DRIVEN))?;

    let outer = driven.generator.name.clone().into_owned();
    out.extend([driven.generator, driven.modifier, driven.bindings]);
    Ok(outer)
}
