//! FNIS: the list, and the behavior that FNIS for modders would make from it.
//!
//! A mod of FNIS has both: the patcher (FNIS for users, Pandora, d-merge) adds the behavior to the root
//! state machine, and the paths of the list to the character. The behavior is made here as
//! `GenerateFNISforModders` makes it (see its `templates/FNIS_Behavior_TEMPLATE.txt`), for the kinds that
//! are in it: `b`, `o`, `s` and `so`. The patcher makes the states of the others from the list.
//!
//! ```text
//! #0051 hkRootLevelContainer
//!   #0055 hkbBehaviorGraph  (data: #0054 -> #0053 values, #0052 names)
//!     #0056 hkbStateMachine FNIS_RootBehavior          wildcards #0301: first event of a sequence -> it
//!       #0100 state FNISIdles (id 0)
//!         #0101 hkbStateMachine FNISIdlesBehavior      wildcards #0300: event of each `b`, `o` -> its state
//!           #1000.. state, clip, triggers, events on enter and exit, (AnimObject: payload)
//!                   the clip is in a generator that sets `bAnimationDriven`
//!       .. state <first>_SARoot (id 99, 100, ..)       one for each sequence
//!         hkbStateMachine <first>_StM                  each state goes to the next on its event
//!                   it is in a generator that sets `bAnimationDriven`
//! ```
//!
//! As FNIS does without the options `-md` and `-h`, which are not made here:
//!
//! - `bAnimationDriven` is set for all animations, also for those without `MD` and `RD`: else the AI goes on to move
//!   the actor.
//! - The head of a human follows nobody while the animation, or the whole sequence, plays. Creatures get no events
//!   for it.
//!
//! Events: first the fixed ones, then those of `b` and `o`, of the sequences, `<last>_DONE` of each
//! sequence, then those of `-T` triggers.
use std::{collections::HashMap, fmt::Write as _};

use crate::{
    Files, Motion, Sent,
    actors::ActorFiles,
    hkb::{self, StateEvents, Transition, Trigger},
    hkx_io,
};

/// The word at the start of a line of the list (`FNIS for Modders` 6.2).
///
/// The `o` in them has two meanings. `o` is `b` with an `AnimObject`: nothing but a short form of `b -o`. In `so` and
/// `fuo` it stands for "optimized": the lines have `-o` for their objects there too, and what changes is when objects
/// come and go. With a tankard in the second and third animation of a furniture:
///
/// | Animation | `fu`: each has its own        | `fuo`: only what differs changes |
/// |-----------|-------------------------------|----------------------------------|
/// | 1         | -                             | -                                |
/// | 2         | shows it, and takes it away   | shows it                         |
/// | 3         | shows it, and takes it away   | takes it away                    |
///
/// If all animations have the same objects, both show them once and take them away after the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListKind {
    /// `b`: a basic animation
    Basic,
    /// `o`: a basic animation with an `AnimObject`
    Object,
    /// `s`: a sequence
    Sequence,
    /// `so`: a sequence that keeps the `AnimObject`s that the next animation has too
    SequenceObject,
    /// `ofa`: an offset arm
    OffsetArm,
    /// `fu`: to use a furniture. Sits down, does something, gets up
    Furniture,
    /// `fuo`: a furniture that keeps the `AnimObject`s that the next animation has too
    FurnitureObject,
    /// `ch`: on a chair
    Chair,
    /// `pa`, `km`: two actors
    Paired,
    KillMove,
}

impl ListKind {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Basic => "b",
            Self::Object => "o",
            Self::Sequence => "s",
            Self::SequenceObject => "so",
            Self::OffsetArm => "ofa",
            Self::Furniture => "fu",
            Self::FurnitureObject => "fuo",
            Self::Chair => "ch",
            Self::Paired => "pa",
            Self::KillMove => "km",
        }
    }

    /// Is it a state of `FNISIdlesBehavior`, with one clip?
    const fn is_basic(self) -> bool {
        matches!(self, Self::Basic | Self::Object)
    }

    const fn is_sequence(self) -> bool {
        matches!(self, Self::Sequence | Self::SequenceObject)
    }

    /// Can its lines have an `AnimObject` here? Those of sequences would have to be in the behavior too.
    const fn has_objects(self) -> bool {
        matches!(
            self,
            Self::Object | Self::Chair | Self::Furniture | Self::FurnitureObject | Self::Paired | Self::KillMove
        )
    }

    const fn is_paired(self) -> bool {
        matches!(self, Self::Paired | Self::KillMove)
    }
}

/// One definition of a list.
#[derive(Debug, Clone)]
pub struct Entry {
    /// A line above it.
    pub comment: String,
    pub what: What,
}

#[derive(Debug, Clone)]
pub enum What {
    Animation(Animation),
    /// `AnimVar`: a new variable of the graph, in the list and in the behavior.
    Variable {
        name: String,
        value: Value,
    },
    /// `AAprefix`, `AAset`: animations in the place of those of the game, `(group, number of slots)`. The files are
    /// `<prefix><slot>_<animation of the game>`.
    Alternate {
        prefix: String,
        groups: Vec<(String, usize)>,
    },
}

/// The value of a variable at the start, and so its type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Int32(i32),
}

impl Value {
    /// As `AnimVar` lines and `VARIABLE_TYPE_...` have it.
    const fn type_name(self) -> &'static str {
        match self {
            Self::Bool(_) => "BOOL",
            Self::Int32(_) => "INT32",
        }
    }

    fn word(self) -> i32 {
        match self {
            Self::Bool(value) => i32::from(value),
            Self::Int32(value) => value,
        }
    }
}

/// An animation, or those that belong together: the steps of a sequence, or of a furniture.
#[derive(Debug, Clone)]
pub struct Animation {
    pub kind: ListKind,
    /// A line each, the later ones with `+`.
    pub steps: Vec<Step>,
    /// Seconds of each step.
    pub duration: f32,
    /// By the last step (`-T`). FNIS drops those of an offset arm, and a chair has none.
    pub sends: Vec<Sent>,
    /// `MD` and `RD`, of each step.
    pub motion: Option<Motion>,
    /// Writes `RD <time> <degrees>`, not `RD <time> <x> <y> <z> <w>`. The same for FNIS, but Nemesis stops at it
    /// (ERR 1088), and patches nothing then.
    pub z_angles: bool,
    /// `-k`: the game or another mod has the files, and adds them to the character. The patcher does not.
    pub known: bool,
    /// `-bsa`: the files are in an archive, so FNIS does not look for them. They are added to the character all the
    /// same.
    pub in_archive: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Step {
    pub event: String,
    /// From the folder of the namespace: `wave.hkx`, `sub\wave.hkx`, or `..\mt_idle.hkx` for one of the game.
    pub file: String,
    /// An `AnimObject` of the game or of a plugin, for `o`, `fu`, `fuo`, the first step of `ch`, and the first actor of
    /// `pa` and `km`.
    pub object: Option<String>,
    /// The `AnimObject` of the second actor of `pa` and `km`: `AnimObjectTankard/2`.
    pub object_of_second: Option<String>,
    /// Only for `fu`, `fuo`, `pa` and `km`: the patcher makes their states, the behavior here does not have these.
    pub options: Vec<StepOption>,
}

/// Options of a line that are not made from the other fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepOption {
    /// `-h`: the head goes on to follow others. Without, it does not.
    HeadTracking,
    /// `-st`: the `AnimObject` stays when the animation ends.
    Sticky,
    /// `-AV<variable>`: a variable is on as long as the animation plays. Of the first step of a furniture: as long as
    /// any of them does.
    Active(String),
}

impl std::fmt::Display for StepOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::HeadTracking => f.write_str("h"),
            Self::Sticky => f.write_str("st"),
            Self::Active(variable) => write!(f, "AV{variable}"),
        }
    }
}

impl Animation {
    fn event(&self) -> &str {
        self.steps.first().map_or("", |step| &step.event)
    }

    /// The step that ends it.
    fn last(&self) -> &str {
        self.steps.last().map_or("", |step| &step.event)
    }
}

/// `Animations\<namespace>\<file>`, as `animationNames` and clip generators have it. A `..` in the file stays.
#[must_use]
pub fn animation_path(namespace: &str, file: &str) -> String {
    format!("Animations\\{namespace}\\{file}")
}

/// The name that FNIS gives the clip of a file, also in the animation data.
#[must_use]
pub fn clip_name(namespace: &str, file: &str) -> String {
    format!("{namespace}_{}", file.trim_end_matches(".hkx"))
}

/// The list and the behavior of a mod for one kind of actor, in `meshes`. Not the animations.
///
/// `title`: of the mod, in the first line of the list.
///
/// # Errors
/// The behavior is not valid.
pub fn fnis_mod(namespace: &str, title: &str, actor: &ActorFiles, entries: &[Entry]) -> Result<Files, String> {
    let folder = format!("meshes/{}", actor.folder);
    let xml = behavior(namespace, actor, entries);
    let hkx = hkx_io::xml_to_hkx(&xml).map_err(|error| format!("FNIS behavior of {namespace}: {error}"))?;
    Ok(Files::from([
        (
            format!("{folder}/animations/{namespace}/{}", actor.fnis_list_name(namespace)),
            list(title, entries).into_bytes(),
        ),
        (format!("{folder}/{}", actor.fnis_behavior_path(namespace)), hkx),
    ]))
}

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

/// The lines of a definition, e.g. `b -a,TMyWave_done/2.70 MyWave wave.hkx`.
#[must_use]
pub fn lines(what: &What) -> Vec<String> {
    let animation = match what {
        What::Animation(animation) => animation,
        What::Variable { name, value } => {
            return vec![format!("AnimVar {name} {} {}", value.type_name(), value.word())];
        }
        What::Alternate { prefix, groups } => {
            let sets = groups.iter().map(|(group, slots)| format!("AAset {group} {slots}"));
            return std::iter::once(format!("AAprefix {prefix}")).chain(sets).collect();
        }
    };
    let (kind, last) = (animation.kind, animation.steps.len().saturating_sub(1));
    let motion: Vec<String> =
        animation.motion.iter().flat_map(|motion| motion_lines(motion, animation.z_angles)).collect();
    let steps = animation.steps.iter().enumerate().flat_map(|(index, step)| {
        let mut options = Vec::new();
        // Acyclic: back to the default state, or on to the next. A chair takes no options but `-o`.
        if kind != ListKind::Chair && (index == 0 || index == last || kind.is_sequence()) {
            options.push("a".to_owned());
        }
        let has_objects = kind.has_objects() && (kind != ListKind::Chair || index == 0);
        let first = step.object.iter().map(|object| format!(" {object}"));
        let second = step.object_of_second.iter().filter(|_| kind.is_paired()).map(|object| format!(" {object}/2"));
        let objects = if has_objects { first.chain(second).collect() } else { String::new() };
        // `o` is `b -o`.
        if !objects.is_empty() && kind != ListKind::Object {
            options.push("o".to_owned());
        }
        options.extend(step.options.iter().map(ToString::to_string));
        options.extend(animation.known.then(|| "k".to_owned()));
        options.extend(animation.in_archive.then(|| "bsa".to_owned()));
        // Paired animations need their duration.
        if kind.is_paired() {
            options.push(format!("D{:.1}", animation.duration));
        }
        if index == last {
            options.extend(animation.sends.iter().map(|sent| format!("T{}/{:.2}", sent.event, sent.time)));
        }
        let options = if options.is_empty() { String::new() } else { format!(" -{}", options.join(",")) };
        let kind_name = if index == 0 { kind.name() } else { "+" };
        let line = format!("{kind_name}{options} {} {}{objects}", step.event, step.file);
        std::iter::once(line).chain(motion.iter().cloned())
    });
    steps.collect()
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
    let (variables, animations): (Vec<&Entry>, Vec<&Entry>) =
        entries.iter().partition(|entry| matches!(entry.what, What::Variable { .. }));
    for entry in variables.into_iter().chain(animations) {
        let _ = writeln!(out, "\n' {}", entry.comment);
        for line in lines(&entry.what) {
            out.push_str(&line);
            out.push('\n');
        }
    }
    out
}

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
#[expect(clippy::too_many_lines, reason = "the objects in the order of the diagram of the module")]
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
    let id = |name: &str| index[name].to_string();

    let own_variables = entries.iter().filter_map(|entry| match &entry.what {
        What::Variable { name, value } => Some((name.as_str(), *value)),
        _ => None,
    });
    let variables: Vec<(&str, Value)> = FIXED_VARIABLES.into_iter().chain(own_variables).collect();

    let mut objects = String::new();
    objects.push_str(&string_data(&events, &variables));
    objects.push_str(&values_and_data(events.len(), &variables));
    objects.push_str(&hkb::blending_effect("#0200", "FNIS_06sec_BlendTransition"));
    let transition = |event: String, to_state_id, global, to_nested_state_id| Transition {
        event,
        to_state_id,
        effect: "#0200".into(),
        global,
        to_nested_state_id,
    };
    let sent_triggers = |animation: &Animation| -> Vec<Trigger> {
        let sent = animation.sends.iter();
        sent.map(|sent| Trigger::new(sent.time, id(&sent.event))).collect()
    };
    let default_trigger = Trigger::before_end(-0.05, DEFAULT_EVENT.to_string());

    // Sets `bAnimationDriven` as long as `generator` is active, and returns what to use in its place.
    let animation_driven = |objects: &mut String, names: &mut Names, event: &str, generator: &str| -> String {
        let driven = [names.next(), names.next(), names.next()];
        let new = hkb::animation_driven(driven.each_ref().map(String::as_str), event, generator, ANIMATION_DRIVEN);
        objects.push_str(&new.concat());
        let [first, ..] = driven;
        first
    };
    let stops_head = actor.is_character();

    // `b` and `o`: a state each, in FNISIdlesBehavior.
    let mut names = Names(1000);
    let mut basic_states = Vec::new();
    let mut basic_transitions = Vec::new();
    for (state_id, animation) in (0..).zip(&basics) {
        let Some(Step { event, file, object, .. }) = animation.steps.first() else { continue };
        let [state, clip, triggers] = [names.next(), names.next(), names.next()];
        let (enter, exit, payload) = (names.next(), names.next(), names.next());

        let mut on_enter = Vec::new();
        let mut on_exit = Vec::new();
        if stops_head {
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

        let generator = animation_driven(&mut objects, &mut names, event, &clip);
        objects.push_str(&hkb::state_info_with(&state, event, state_id, &generator, &state_events));
        objects.push_str(&hkb::clip_generator(
            &clip,
            &clip_name(namespace, file),
            &animation_path(namespace, file),
            Some(&triggers),
            true,
        ));
        let mut sent = vec![default_trigger.clone()];
        sent.extend(sent_triggers(animation));
        objects.push_str(&hkb::clip_triggers(&triggers, &sent));
        basic_states.push(state);
        basic_transitions.push(transition(id(event), state_id, true, None));
    }

    // Sequences: a state of the root each, with a state machine of their steps.
    let mut root_states = Vec::new();
    let mut root_transitions = Vec::new();
    if !basics.is_empty() {
        root_states.push("#0100".to_owned());
    }
    for (header_id, sequence) in (99..).zip(&sequences) {
        let [header, machine, own_transitions] = [names.next(), names.next(), names.next()];
        let (head_off, head_on) = (names.next(), names.next());
        if stops_head {
            objects.push_str(&hkb::event_properties(&head_off, &[(HEAD_TRACKING_OFF, "null")]));
            objects.push_str(&hkb::event_properties(&head_on, &[(HEAD_TRACKING_ON, "null")]));
        }
        let last_index = sequence.steps.len().saturating_sub(1);
        let mut step_states = Vec::new();
        let mut step_transitions = Vec::new();
        for (index, (step, step_id)) in sequence.steps.iter().zip(1..).enumerate() {
            let [state, clip, triggers] = [names.next(), names.next(), names.next()];
            let before_end = |event: &str| Trigger::before_end(-0.3, id(event));
            let step_triggers = if let Some(next) = sequence.steps.get(index.saturating_add(1)) {
                vec![before_end(&next.event)]
            } else {
                let mut last = vec![default_trigger.clone(), before_end(&format!("{}_DONE", step.event))];
                last.extend(sent_triggers(sequence));
                last
            };
            let state_events = StateEvents {
                enter: (stops_head && index == 0).then_some(head_off.as_str()),
                exit: (stops_head && index == last_index).then_some(head_on.as_str()),
                transitions: Some(&own_transitions),
            };
            objects.push_str(&hkb::state_info_with(&state, &step.event, step_id, &clip, &state_events));
            let path = animation_path(namespace, &step.file);
            let clip_name = clip_name(namespace, &step.file);
            objects.push_str(&hkb::clip_generator(&clip, &clip_name, &path, Some(&triggers), true));
            objects.push_str(&hkb::clip_triggers(&triggers, &step_triggers));
            step_states.push(state);
            step_transitions.push(transition(id(&step.event), step_id, false, None));
        }
        let event = sequence.event();
        objects.push_str(&hkb::transition_array(&own_transitions, &step_transitions));
        objects.push_str(&hkb::state_machine(&machine, &format!("{event}_StM"), 1, &step_states, None, None));
        // Around all steps.
        let generator = animation_driven(&mut objects, &mut names, event, &machine);
        objects.push_str(&hkb::state_info(&header, &format!("{event}_SARoot"), header_id, &generator));
        root_states.push(header);
        root_transitions.push(transition(id(event), header_id, true, Some(1)));
    }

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

    format!(
        "<?xml version=\"1.0\" encoding=\"ascii\"?>
<hkpackfile classversion=\"8\" contentsversion=\"hk_2010.2.0-r1\" toplevelobject=\"#0051\">

\t<hksection name=\"__data__\">

{objects}
\t</hksection>

</hkpackfile>
"
    )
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::CHARACTER;

    /// With an event at the end, and a file for each step: `wave.hkx`, or `wave1.hkx`, ...
    fn animation(kind: ListKind, steps: usize) -> Animation {
        let step = |index: usize| match (steps, index) {
            (1, _) => Step { event: "Wave".into(), file: "wave.hkx".into(), ..Step::default() },
            (_, 0) => Step { event: "Wave".into(), file: "wave1.hkx".into(), ..Step::default() },
            _ => {
                let number = index.saturating_add(1);
                Step { event: format!("Wave{number}"), file: format!("wave{number}.hkx"), ..Step::default() }
            }
        };
        Animation {
            kind,
            steps: (0..steps).map(step).collect(),
            duration: 3.0,
            sends: vec![Sent::new("Wave_done", 2.7)],
            motion: None,
            z_angles: false,
            known: false,
            in_archive: false,
        }
    }

    /// With an `AnimObject` in some of its steps.
    fn with_objects(mut animation: Animation, objects: &[Option<&str>]) -> Animation {
        for (step, object) in animation.steps.iter_mut().zip(objects) {
            step.object = object.map(str::to_owned);
        }
        animation
    }

    fn lines_of(animation: Animation) -> Vec<String> {
        lines(&What::Animation(animation))
    }

    #[test]
    fn lines_of_the_list() {
        assert_eq!(lines_of(animation(ListKind::Basic, 1)), ["b -a,TWave_done/2.70 Wave wave.hkx"]);
        assert_eq!(
            lines_of(animation(ListKind::Sequence, 2)),
            ["s -a Wave wave1.hkx", "+ -a,TWave_done/2.70 Wave2 wave2.hkx"]
        );
        assert_eq!(lines_of(animation(ListKind::KillMove, 1)), ["km -a,D3.0,TWave_done/2.70 Wave wave.hkx"]);
        let bread = Some("AnimObjectBread");
        assert_eq!(
            lines_of(with_objects(animation(ListKind::Object, 1), &[bread])),
            ["o -a,TWave_done/2.70 Wave wave.hkx AnimObjectBread"]
        );
        assert_eq!(
            lines_of(with_objects(Animation { sends: Vec::new(), ..animation(ListKind::Chair, 2) }, &[bread])),
            ["ch -o Wave wave1.hkx AnimObjectBread", "+ Wave2 wave2.hkx"]
        );
        assert_eq!(
            lines_of(with_objects(animation(ListKind::FurnitureObject, 3), &[None, bread, bread])),
            [
                "fuo -a Wave wave1.hkx",
                "+ -o Wave2 wave2.hkx AnimObjectBread",
                "+ -a,o,TWave_done/2.70 Wave3 wave3.hkx AnimObjectBread"
            ]
        );
        assert_eq!(
            lines_of(Animation { known: true, in_archive: true, ..animation(ListKind::Basic, 1) }),
            ["b -a,k,bsa,TWave_done/2.70 Wave wave.hkx"]
        );
        let motion = Some(Motion { moves: vec![(1.25, [0.0, 60.0, 0.0])], turns: vec![(3.0, 90.0)] });
        assert_eq!(
            lines_of(Animation { motion: motion.clone(), ..animation(ListKind::Basic, 1) }),
            ["b -a,TWave_done/2.70 Wave wave.hkx", "MD 1.25 0 60 0", "RD 3.00 0 0 0.70710677 0.70710677"]
        );
        // Each step has its own.
        assert_eq!(
            lines_of(Animation { motion: motion.clone(), ..animation(ListKind::Sequence, 2) })
                .iter()
                .map(|line| &line[..2])
                .collect::<Vec<_>>(),
            ["s ", "MD", "RD", "+ ", "MD", "RD"]
        );
        assert_eq!(lines_of(Animation { motion, z_angles: true, ..animation(ListKind::Basic, 1) })[2], "RD 3.00 90");
        // FNIS wants an `MD` before the first `RD`.
        let motion = Some(Motion { moves: vec![], turns: vec![(3.0, 90.0)] });
        let turns = lines_of(Animation { motion, z_angles: true, ..animation(ListKind::Basic, 1) });
        assert_eq!(turns[1..], ["MD 3.00 0 0 0", "RD 3.00 90"]);
        let variable = |value| lines(&What::Variable { name: "MyVar".into(), value });
        assert_eq!(variable(Value::Int32(7)), ["AnimVar MyVar INT32 7"]);
        assert_eq!(variable(Value::Bool(true)), ["AnimVar MyVar BOOL 1"]);
        let alternate = What::Alternate { prefix: "abc".into(), groups: vec![("_mtidle".into(), 2)] };
        assert_eq!(lines(&alternate), ["AAprefix abc", "AAset _mtidle 2"]);
    }

    #[test]
    fn options_of_a_line_and_the_object_of_the_second_actor() {
        let mut furniture = animation(ListKind::Furniture, 3);
        furniture.steps[1].options = vec![StepOption::HeadTracking, StepOption::Active("MyVar".into())];
        furniture.steps[2].options = vec![StepOption::Sticky];
        assert_eq!(
            lines_of(furniture),
            ["fu -a Wave wave1.hkx", "+ -h,AVMyVar Wave2 wave2.hkx", "+ -a,st,TWave_done/2.70 Wave3 wave3.hkx"]
        );

        let mut pair = animation(ListKind::Paired, 1);
        pair.steps[0].object_of_second = Some("AnimObjectBread".into());
        assert_eq!(lines_of(pair), ["pa -a,o,D3.0,TWave_done/2.70 Wave wave.hkx AnimObjectBread/2"]);
    }

    /// FNIS for users takes the behavior as it is, and skips the line of the list.
    #[test]
    fn the_behavior_has_the_variables_of_the_list() {
        let variable =
            |name: &str, value| Entry { comment: String::new(), what: What::Variable { name: name.into(), value } };
        let entries = [variable("MyNumber", Value::Int32(-7)), variable("MySwitch", Value::Bool(true))];
        let xml = behavior("MyMod", &CHARACTER, &entries);
        hkx_io::xml_to_hkx(&xml).unwrap();

        let field = |name: &str| {
            let (_, rest) = xml.split_once(&format!("<hkparam name=\"{name}\" numelements=\"4\">")).unwrap();
            rest.split_once("\n\t\t\t</hkparam>").unwrap().0
        };
        assert!(field("variableNames").ends_with("MyNumber</hkcstring>\n\t\t\t\t<hkcstring>MySwitch</hkcstring>"));
        let values: Vec<&str> = field("wordVariableValues").split("value\">").skip(1).collect();
        assert!(values[2].starts_with("-7<") && values[3].starts_with("1<"), "{values:?}");
        let types: Vec<&str> = field("variableInfos").split("VARIABLE_TYPE_").skip(1).collect();
        assert!(types[2].starts_with("INT32<") && types[3].starts_with("BOOL<"), "{types:?}");
    }

    #[test]
    fn the_behavior_is_valid_hkx() {
        let entry = |animation| Entry { comment: String::new(), what: What::Animation(animation) };
        let of = |name: &str, mut animation: Animation| {
            for step in &mut animation.steps {
                step.event = step.event.replace("Wave", name);
            }
            entry(animation)
        };
        let motion = Some(Motion { moves: vec![(3.0, [0.0; 3])], turns: vec![(3.0, 0.0)] });
        let entries = [
            of("Basic", Animation { motion: motion.clone(), ..animation(ListKind::Basic, 1) }),
            of("Object", with_objects(animation(ListKind::Object, 1), &[Some("AnimObjectBread")])),
            of("Sequence", animation(ListKind::Sequence, 3)),
            of("Pair", animation(ListKind::Paired, 1)),
        ];
        let xml = behavior("MyMod", &CHARACTER, &entries);
        hkx_io::xml_to_hkx(&xml).unwrap();
        for event in ["Basic", "Wave_done", "Sequence3", "Sequence3_DONE"] {
            assert!(xml.contains(&format!("<hkcstring>{event}</hkcstring>")), "{event}");
        }
        // The patcher makes the states of pairs.
        assert!(!xml.contains("Pair"));
        // One for each `b` and `o`, and one for a whole sequence, with or without a motion.
        assert_eq!(xml.matches("class=\"BSIsActiveModifier\"").count(), 3);
        // The same number of times on and off, and only for humans.
        let head_events =
            |xml: &str| [4, 5].map(|id| xml.matches(&format!("<hkparam name=\"id\">{id}</hkparam>")).count());
        assert_eq!(head_events(&xml), [3, 3]);
        let creature = behavior("MyMod", &crate::actors::TROLL, &entries[..1]);
        assert_eq!(head_events(&creature), [0, 0]);
        // A list without states of its own still has a valid behavior.
        hkx_io::xml_to_hkx(&behavior("MyMod", &CHARACTER, &entries[3..])).unwrap();
    }
}
