//! Generate the idle state machine and the nested state machines of sequences.

use std::collections::HashMap;

use events::{Animations, DEFAULT_EVENT};

use super::{ActorFiles, Animation, Entry, ListKind, Step, Value, What, animation_path, clip_name};
use crate::hkb::{self, StateEvents, Transition, Trigger, xml_lines};

mod basic;
mod data;
mod events;
mod sequence;

/// `FNIS_<namespace>_Behavior.hkx` as XML, for the list of `actor`.
#[must_use]
pub fn behavior(namespace: &str, actor: &ActorFiles, entries: &[Entry]) -> String {
    let animations = Animations::from_entries(entries);
    let events = animations.events(actor);

    let mut xml = String::from(HEADER);
    data::write_tables(&mut xml, &events, entries);

    let index = events.iter().enumerate().map(|(id, name)| (name.as_ref(), id)).collect();
    let graph = Graph { namespace, stops_head: actor.is_character(), index };
    graph.write_machines(&mut xml, &animations);

    xml.push_str(data::graph_and_root());
    xml.push_str(FOOTER);
    xml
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

/// Index of `bAnimationDriven`.
const ANIMATION_DRIVEN: &str = "0";

/// Numbers of objects, in serialization order.
struct Names(usize);

impl Names {
    fn next(&mut self) -> String {
        let name = format!("#{:04}", self.0);
        self.0 = self.0.saturating_add(1);
        name
    }
}

struct Machine {
    states: Vec<String>,
    transitions: Vec<Transition>,
}

impl Machine {
    fn with_capacity(count: usize) -> Self {
        Self { states: Vec::with_capacity(count), transitions: Vec::with_capacity(count) }
    }

    fn add(&mut self, state: String, transition: Transition) {
        self.states.push(state);
        self.transitions.push(transition);
    }
}

struct Graph<'a> {
    namespace: &'a str,
    stops_head: bool,
    index: HashMap<&'a str, usize>,
}

impl Graph<'_> {
    fn id(&self, event: &str) -> String {
        self.index[event].to_string()
    }

    fn sent_triggers<'a>(&'a self, animation: &'a Animation) -> impl Iterator<Item = Trigger> + 'a {
        animation.sends.iter().map(|sent| Trigger::new(sent.time, self.id(&sent.event)))
    }

    fn write_machines(&self, out: &mut String, animations: &Animations<'_>) {
        out.push_str(&hkb::blending_effect("#0200", "FNIS_06sec_BlendTransition"));

        let mut names = Names(1000);
        let needs_placeholder = animations.basics.is_empty() && animations.sequences.is_empty();
        let idle =
            if needs_placeholder { self.unused_idle(out) } else { self.basics(&animations.basics, &mut names, out) };

        let has_idle = needs_placeholder || !animations.basics.is_empty();
        let root = self.sequences(&animations.sequences, has_idle, &mut names, out);

        out.push_str(&hkb::transition_array("#0300", &idle.transitions));
        out.push_str(&hkb::transition_array("#0301", &root.transitions));

        out.push_str(&hkb::state_info(IDLE_STATE, "FNISIdles", 0, "#0101"));
        out.push_str(&hkb::state_machine("#0101", "FNISIdlesBehavior", 0, &idle.states, Some("#0300"), None));

        let start = if has_idle { 0 } else { FIRST_SEQUENCE };
        out.push_str(&hkb::state_machine("#0056", "FNIS_RootBehavior", start, &root.states, Some("#0301"), None));
    }

    // Pair-only and AA-only lists still need a start state. No event targets it.
    fn unused_idle(&self, out: &mut String) -> Machine {
        let path = animation_path(self.namespace, "unused.hkx");
        let name = clip_name(self.namespace, "unused");

        out.push_str(&hkb::state_info("#1000", "Unused", 0, "#1001"));
        out.push_str(&hkb::clip_generator("#1001", &name, &path, None, false));

        Machine { states: vec!["#1000".into()], transitions: Vec::new() }
    }

    fn write_clip(&self, out: &mut String, file: &str, clip: &str, triggers: &str, sent: &[Trigger]) {
        let name = clip_name(self.namespace, file);
        let path = animation_path(self.namespace, file);

        out.push_str(&hkb::clip_generator(clip, &name, &path, Some(triggers), true));
        out.push_str(&hkb::clip_triggers(triggers, sent));
    }
}

fn return_trigger() -> Trigger {
    Trigger::before_end(-0.05, DEFAULT_EVENT.to_string())
}

fn transition(event: String, to_state_id: i32, global: bool, to_nested_state_id: Option<i32>) -> Transition {
    Transition { event, to_state_id, effect: "#0200".into(), global, to_nested_state_id }
}

// Sets `bAnimationDriven` as long as `generator` is active, and returns what to use in its place.
fn animation_driven(objects: &mut String, names: &mut Names, event: &str, generator: &str) -> String {
    let driven = hkb::animation_driven(|| names.next(), event, generator, ANIMATION_DRIVEN);

    objects.push_str(&driven.generator.xml);
    objects.push_str(&driven.modifier.xml);
    objects.push_str(&driven.bindings.xml);

    driven.generator.name
}
