//! Generate the idle state machine and the nested state machines of sequences.
use std::{collections::HashMap, fmt::Write as _};

use super::{ActorFiles, Animation, Entry, ListKind, Step, Value, What, animation_path, clip_name};
use crate::hkb::{self, StateEvents, Transition, Trigger};

/// The events that each FNIS behavior has first. The first one ends an animation: `$DAE$`.
fn fixed_events(return_event: &str, is_character: bool) -> Vec<String> {
    let mut events =
        vec![return_event, "AnimObjectUnequip", "AnimObjLoad", "AnimObjDraw", "HeadTrackingOff", "HeadTrackingOn"];
    if is_character {
        events.extend([
            "StartAnimatedCamera",
            "EndAnimatedCamera",
            "IdleChairSitting",
            "IdleChairGetUp",
            "FNISreserve1",
        ]);
    }
    events.into_iter().map(str::to_owned).collect()
}

/// Indices of the fixed events.
const DEFAULT_EVENT: usize = 0;
const ANIM_OBJECT_UNEQUIP: usize = 1;
const ANIM_OBJ_LOAD: usize = 2;
const ANIM_OBJ_DRAW: usize = 3;
const HEAD_TRACKING_OFF: usize = 4;
const HEAD_TRACKING_ON: usize = 5;
/// The variables that each FNIS behavior has first. Then those of `AnimVar`.
const FIXED_VARIABLES: [(&str, Value); 2] = [("bAnimationDriven", Value::Bool(false)), ("IsFNIS", Value::Int32(0))];
/// Index of `bAnimationDriven`.
const ANIMATION_DRIVEN: &str = "0";

/// Numbers of objects, from `first`.
struct Names(usize);

impl Names {
    fn next(&mut self) -> String {
        let name = format!("#{:04}", self.0);
        self.0 = self.0.saturating_add(1);
        name
    }
}

/// `FNIS_<namespace>_Behavior.hkx` as XML, for the list of `actor`.
#[must_use]
pub fn behavior(namespace: &str, actor: &ActorFiles, entries: &[Entry]) -> String {
    let animations = || {
        entries.iter().filter_map(|entry| match &entry.what {
            What::Animation(animation) => Some(animation),
            _ => None,
        })
    };
    let basics: Vec<&Animation> = animations().filter(|animation| animation.kind.is_basic()).collect();
    let sequences: Vec<&Animation> = animations().filter(|animation| animation.kind.is_sequence()).collect();

    let mut events = fixed_events(actor.return_event, actor.is_character());
    events.extend(basics.iter().map(|animation| animation.event().to_owned()));
    events.extend(sequences.iter().flat_map(|sequence| sequence.steps.iter().map(|step| step.event.clone())));
    events.extend(sequences.iter().map(|sequence| format!("{}_DONE", sequence.last())));
    let sent = basics.iter().chain(&sequences).flat_map(|animation| &animation.sends);
    events.extend(sent.map(|sent| sent.event.clone()));
    let index: HashMap<&str, usize> = events.iter().enumerate().map(|(index, name)| (name.as_str(), index)).collect();
    let own_variables = entries.iter().filter_map(|entry| match &entry.what {
        What::Variable { name, value } => Some((name.as_str(), *value)),
        _ => None,
    });
    let variables: Vec<(&str, Value)> = FIXED_VARIABLES.into_iter().chain(own_variables).collect();

    let mut objects = String::from(
        "<?xml version=\"1.0\" encoding=\"ascii\"?>
<hkpackfile classversion=\"8\" contentsversion=\"hk_2010.2.0-r1\" toplevelobject=\"#0051\">

\t<hksection name=\"__data__\">

",
    );
    objects.push_str(&string_data(&events, &variables));
    objects.push_str(&values_and_data(events.len(), &variables));
    objects.push_str(&hkb::blending_effect("#0200", "FNIS_06sec_BlendTransition"));

    let mut names = Names(1000);
    let graph = Graph { namespace, stops_head: actor.is_character(), index };
    let (mut basic_states, basic_transitions) = graph.basics(&basics, &mut names, &mut objects);
    let (mut root_states, root_transitions) = graph.sequences(&sequences, !basics.is_empty(), &mut names, &mut objects);
    // A namespace of only `pa` and `km`, or of `AA`, still has a behavior, which the patcher adds to the root. A state
    // machine without states would have nothing to start in: one state, that no event goes to.
    if basics.is_empty() && sequences.is_empty() {
        let animation = animation_path(namespace, "unused.hkx");
        objects.push_str(&hkb::state_info("#1000", "Unused", 0, "#1001"));
        objects.push_str(&hkb::clip_generator("#1001", &clip_name(namespace, "unused"), &animation, None, false));
        basic_states.push("#1000".to_owned());
        root_states.push("#0100".to_owned());
    }
    objects.push_str(&hkb::transition_array("#0300", &basic_transitions));
    objects.push_str(&hkb::transition_array("#0301", &root_transitions));
    objects.push_str(&hkb::state_info("#0100", "FNISIdles", 0, "#0101"));
    objects.push_str(&hkb::state_machine("#0101", "FNISIdlesBehavior", 0, &basic_states, Some("#0300"), None));
    let start = if root_states.first().is_some_and(|state| state == "#0100") { 0 } else { 99 };
    objects.push_str(&hkb::state_machine("#0056", "FNIS_RootBehavior", start, &root_states, Some("#0301"), None));
    objects.push_str(&graph_and_root());

    objects.push_str(
        "
\t</hksection>

</hkpackfile>
",
    );
    objects
}

fn transition(event: String, to_state_id: i32, global: bool, to_nested_state_id: Option<i32>) -> Transition {
    Transition { event, to_state_id, effect: "#0200".into(), global, to_nested_state_id }
}
// Sets `bAnimationDriven` as long as `generator` is active, and returns what to use in its place.
fn animation_driven(objects: &mut String, names: &mut Names, event: &str, generator: &str) -> String {
    let driven = [names.next(), names.next(), names.next()];
    let new = hkb::animation_driven(driven.each_ref().map(String::as_str), event, generator, ANIMATION_DRIVEN);
    objects.extend(new);
    let [first, ..] = driven;
    first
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
    fn basics(&self, basics: &[&Animation], names: &mut Names, objects: &mut String) -> (Vec<String>, Vec<Transition>) {
        let mut basic_states = Vec::with_capacity(basics.len());
        let mut basic_transitions = Vec::with_capacity(basics.len());
        for (state_id, animation) in (0..).zip(basics) {
            let Some(Step { event, file, object, .. }) = animation.steps.first() else { continue };
            let [state, clip, triggers] = [names.next(), names.next(), names.next()];
            let (enter, exit, payload) = (names.next(), names.next(), names.next());

            let mut on_enter = Vec::new();
            let mut on_exit = Vec::new();
            if self.stops_head {
                on_enter.push((HEAD_TRACKING_OFF, "null"));
                on_exit.push((HEAD_TRACKING_ON, "null"));
            }
            if let Some(object) = object.as_ref().filter(|_| animation.kind == ListKind::Object) {
                objects.push_str(&hkb::string_payload(&payload, object));
                on_enter.extend([(ANIM_OBJ_LOAD, payload.as_str()), (ANIM_OBJ_DRAW, &payload)]);
                on_exit.push((ANIM_OBJECT_UNEQUIP, "null"));
            }
            let mut state_events = StateEvents::default();
            if !on_enter.is_empty() {
                objects.push_str(&hkb::event_properties(&enter, &on_enter));
                objects.push_str(&hkb::event_properties(&exit, &on_exit));
                state_events = StateEvents { enter: Some(&enter), exit: Some(&exit), transitions: None };
            }

            let generator = animation_driven(objects, names, event, &clip);
            objects.push_str(&hkb::state_info_with(&state, event, state_id, &generator, &state_events));
            objects.push_str(&hkb::clip_generator(
                &clip,
                &clip_name(self.namespace, file),
                &animation_path(self.namespace, file),
                Some(&triggers),
                true,
            ));
            let mut sent = vec![Trigger::before_end(-0.05, DEFAULT_EVENT.to_string())];
            sent.extend(self.sent_triggers(animation));
            objects.push_str(&hkb::clip_triggers(&triggers, &sent));
            basic_states.push(state);
            basic_transitions.push(transition(self.id(event), state_id, true, None));
        }

        (basic_states, basic_transitions)
    }
    fn sequences(
        &self,
        sequences: &[&Animation],
        has_basics: bool,
        names: &mut Names,
        objects: &mut String,
    ) -> (Vec<String>, Vec<Transition>) {
        // Sequences: a state of the root each, with a state machine of their steps.
        let mut root_states = Vec::new();
        let mut root_transitions = Vec::new();
        if has_basics {
            root_states.push("#0100".to_owned());
        }
        for (header_id, sequence) in (99..).zip(sequences) {
            let [header, machine, own_transitions] = [names.next(), names.next(), names.next()];
            let (head_off, head_on) = (names.next(), names.next());
            if self.stops_head {
                objects.push_str(&hkb::event_properties(&head_off, &[(HEAD_TRACKING_OFF, "null")]));
                objects.push_str(&hkb::event_properties(&head_on, &[(HEAD_TRACKING_ON, "null")]));
            }
            let last_index = sequence.steps.len().saturating_sub(1);
            let mut step_states = Vec::with_capacity(sequence.steps.len());
            let mut step_transitions = Vec::with_capacity(sequence.steps.len());
            for (index, (step, step_id)) in sequence.steps.iter().zip(1..).enumerate() {
                let [state, clip, triggers] = [names.next(), names.next(), names.next()];
                let before_end = |event: &str| Trigger::before_end(-0.3, self.id(event));
                let step_triggers = if let Some(next) = sequence.steps.get(index.saturating_add(1)) {
                    vec![before_end(&next.event)]
                } else {
                    let mut last = vec![
                        Trigger::before_end(-0.05, DEFAULT_EVENT.to_string()),
                        before_end(&format!("{}_DONE", step.event)),
                    ];
                    last.extend(self.sent_triggers(sequence));
                    last
                };
                let state_events = StateEvents {
                    enter: (self.stops_head && index == 0).then_some(head_off.as_str()),
                    exit: (self.stops_head && index == last_index).then_some(head_on.as_str()),
                    transitions: Some(&own_transitions),
                };
                objects.push_str(&hkb::state_info_with(&state, &step.event, step_id, &clip, &state_events));
                let path = animation_path(self.namespace, &step.file);
                let clip_name = clip_name(self.namespace, &step.file);
                objects.push_str(&hkb::clip_generator(&clip, &clip_name, &path, Some(&triggers), true));
                objects.push_str(&hkb::clip_triggers(&triggers, &step_triggers));
                step_states.push(state);
                step_transitions.push(transition(self.id(&step.event), step_id, false, None));
            }
            let event = sequence.event();
            objects.push_str(&hkb::transition_array(&own_transitions, &step_transitions));
            objects.push_str(&hkb::state_machine(&machine, &format!("{event}_StM"), 1, &step_states, None, None));
            // Around all steps.
            let generator = animation_driven(objects, names, event, &machine);
            objects.push_str(&hkb::state_info(&header, &format!("{event}_SARoot"), header_id, &generator));
            root_states.push(header);
            root_transitions.push(transition(self.id(event), header_id, true, Some(1)));
        }

        (root_states, root_transitions)
    }
}
fn string_data(events: &[String], variables: &[(&str, Value)]) -> String {
    let names: Vec<&str> = variables.iter().map(|(name, _)| *name).collect();
    format!(
        "\t\t<hkobject name=\"#0052\" class=\"hkbBehaviorGraphStringData\" signature=\"0xc713064e\">
\t\t\t<hkparam name=\"eventNames\" numelements=\"{}\">
{}\t\t\t</hkparam>
\t\t\t<hkparam name=\"attributeNames\" numelements=\"1\">
\t\t\t\t<hkcstring>AttrWM</hkcstring>
\t\t\t</hkparam>
\t\t\t<hkparam name=\"variableNames\" numelements=\"{}\">
{}\t\t\t</hkparam>
\t\t\t<hkparam name=\"characterPropertyNames\" numelements=\"0\"></hkparam>
\t\t</hkobject>
",
        events.len(),
        hkb::strings(events, 4),
        names.len(),
        hkb::strings(&names, 4)
    )
}

fn values_and_data(event_count: usize, variables: &[(&str, Value)]) -> String {
    let mut values = String::new();
    let mut infos = String::new();
    for (_, value) in variables {
        let _ = write!(
            values,
            "\t\t\t\t<hkobject>
\t\t\t\t\t<hkparam name=\"value\">{}</hkparam>
\t\t\t\t</hkobject>
",
            value.word()
        );
        let _ = write!(
            infos,
            "\t\t\t\t<hkobject>
\t\t\t\t\t<hkparam name=\"role\">
\t\t\t\t\t\t<hkobject>
\t\t\t\t\t\t\t<hkparam name=\"role\">ROLE_DEFAULT</hkparam>
\t\t\t\t\t\t\t<hkparam name=\"flags\">0</hkparam>
\t\t\t\t\t\t</hkobject>
\t\t\t\t\t</hkparam>
\t\t\t\t\t<hkparam name=\"type\">VARIABLE_TYPE_{}</hkparam>
\t\t\t\t</hkobject>
",
            value.type_name()
        );
    }
    let variable_count = variables.len();
    format!(
        "\t\t<hkobject name=\"#0053\" class=\"hkbVariableValueSet\" signature=\"0x27812d8d\">
\t\t\t<hkparam name=\"wordVariableValues\" numelements=\"{variable_count}\">
{values}\t\t\t</hkparam>
\t\t\t<hkparam name=\"quadVariableValues\" numelements=\"0\"></hkparam>
\t\t\t<hkparam name=\"variantVariableValues\" numelements=\"0\"></hkparam>
\t\t</hkobject>

\t\t<hkobject name=\"#0054\" class=\"hkbBehaviorGraphData\" signature=\"0x95aca5d\">
\t\t\t<hkparam name=\"attributeDefaults\" numelements=\"1\">
\t\t\t\t0.000000
\t\t\t</hkparam>
\t\t\t<hkparam name=\"variableInfos\" numelements=\"{variable_count}\">
{infos}\t\t\t</hkparam>
\t\t\t<hkparam name=\"characterPropertyInfos\" numelements=\"0\"></hkparam>
\t\t\t<hkparam name=\"eventInfos\" numelements=\"{event_count}\">
{}\t\t\t</hkparam>
\t\t\t<hkparam name=\"wordMinVariableValues\" numelements=\"0\"></hkparam>
\t\t\t<hkparam name=\"wordMaxVariableValues\" numelements=\"0\"></hkparam>
\t\t\t<hkparam name=\"variableInitialValues\">#0053</hkparam>
\t\t\t<hkparam name=\"stringData\">#0052</hkparam>
\t\t</hkobject>
",
        hkb::event_infos(event_count, 4)
    )
}

fn graph_and_root() -> String {
    "\t\t<hkobject name=\"#0055\" class=\"hkbBehaviorGraph\" signature=\"0xb1218f86\">
\t\t\t<hkparam name=\"variableBindingSet\">null</hkparam>
\t\t\t<hkparam name=\"userData\">0</hkparam>
\t\t\t<hkparam name=\"name\">FNISBehavior.hkb</hkparam>
\t\t\t<hkparam name=\"variableMode\">VARIABLE_MODE_DISCARD_WHEN_INACTIVE</hkparam>
\t\t\t<hkparam name=\"rootGenerator\">#0056</hkparam>
\t\t\t<hkparam name=\"data\">#0054</hkparam>
\t\t</hkobject>

\t\t<hkobject name=\"#0051\" class=\"hkRootLevelContainer\" signature=\"0x2772c11e\">
\t\t\t<hkparam name=\"namedVariants\" numelements=\"1\">
\t\t\t\t<hkobject>
\t\t\t\t\t<hkparam name=\"name\">hkbBehaviorGraph</hkparam>
\t\t\t\t\t<hkparam name=\"className\">hkbBehaviorGraph</hkparam>
\t\t\t\t\t<hkparam name=\"variant\">#0055</hkparam>
\t\t\t\t</hkobject>
\t\t\t</hkparam>
\t\t</hkobject>
"
    .to_owned()
}
