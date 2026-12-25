//! Objects of behaviors as XML, in the format of hkxcmd that Nemesis and Pandora use.
//!
//! An event is given as text: a number in a whole behavior (`12`), or `$eventID[MyWave]$` in a patch,
//! which the patcher replaces with the number of the event in the merged behavior.
//!
//! ```text
//! hkbStateMachine ── states ──> hkbStateMachineStateInfo ── generator ──> hkbClipGenerator ── triggers
//!       └── wildcardTransitions ──> hkbStateMachineTransitionInfoArray (event -> state)
//! ```
use std::fmt::Write as _;

/// An event at a time of a clip.
#[derive(Debug, Clone)]
pub struct Trigger {
    /// Seconds. Negative and `relative_to_end` for a time before the end.
    pub local_time: f32,
    pub event: String,
    pub relative_to_end: bool,
    /// The name of an `hkbStringEventPayload`.
    pub payload: Option<String>,
}

impl Trigger {
    /// `time`: seconds from the start.
    #[must_use]
    pub const fn new(time: f32, event: String) -> Self {
        Self { local_time: time, event, relative_to_end: false, payload: None }
    }

    /// `time`: seconds from the end, negative.
    #[must_use]
    pub const fn before_end(time: f32, event: String) -> Self {
        Self { local_time: time, event, relative_to_end: true, payload: None }
    }
}

/// A transition of a state machine, to a state of it on an event.
#[derive(Debug, Clone)]
pub struct Transition {
    pub event: String,
    pub to_state_id: i32,
    /// An `hkbBlendingTransitionEffect`.
    pub effect: String,
    /// Global: the event works wherever the graph is. FNIS makes all its wildcards global.
    pub global: bool,
    /// A state of the state machine of the target state, to start in: the first of a sequence.
    pub to_nested_state_id: Option<i32>,
}

/// The fields of a state besides its generator.
#[derive(Debug, Clone, Default)]
pub struct StateEvents<'a> {
    /// `hkbStateMachineEventPropertyArray`s, sent on entering and leaving.
    pub enter: Option<&'a str>,
    pub exit: Option<&'a str>,
    /// `hkbStateMachineTransitionInfoArray` of the state itself.
    pub transitions: Option<&'a str>,
}

fn open(out: &mut String, name: &str, class: &str, signature: &str) {
    let _ = writeln!(out, "\t\t<hkobject name=\"{name}\" class=\"{class}\" signature=\"{signature}\">");
}

fn param(out: &mut String, name: &str, value: impl std::fmt::Display) {
    let _ = writeln!(out, "\t\t\t<hkparam name=\"{name}\">{value}</hkparam>");
}

fn close(out: &mut String) {
    out.push_str("\t\t</hkobject>\n");
}

#[must_use]
pub fn clip_generator(
    name: &str,
    clip_name: &str,
    animation: &str,
    triggers: Option<&str>,
    single_play: bool,
) -> String {
    let mut out = String::new();
    open(&mut out, name, "hkbClipGenerator", "0x333b85b9");
    param(&mut out, "variableBindingSet", "null");
    param(&mut out, "userData", 0);
    param(&mut out, "name", clip_name);
    param(&mut out, "animationName", animation);
    param(&mut out, "triggers", triggers.unwrap_or("null"));
    param(&mut out, "cropStartAmountLocalTime", "0.000000");
    param(&mut out, "cropEndAmountLocalTime", "0.000000");
    param(&mut out, "startTime", "0.000000");
    param(&mut out, "playbackSpeed", "1.000000");
    param(&mut out, "enforcedDuration", "0.000000");
    param(&mut out, "userControlledTimeFraction", "0.000000");
    param(&mut out, "animationBindingIndex", -1);
    param(&mut out, "mode", if single_play { "MODE_SINGLE_PLAY" } else { "MODE_LOOPING" });
    param(&mut out, "flags", 0);
    close(&mut out);
    out
}

/// The variable that lets the motion of an animation (`animationdatasinglefile.txt`) move and turn the actor.
/// Without it the AI and the player's keys do, and the motion is not used.
pub const ANIMATION_DRIVEN: &str = "bAnimationDriven";

/// A generator that plays `generator`, and sets [`ANIMATION_DRIVEN`] as long as it does. The first of `names`
/// is the generator to use in place of the clip. As FNIS makes it for a line with `MD` or `RD`.
///
/// `variable`: its index in `variableNames`.
#[must_use]
pub fn animation_driven(names: [&str; 3], of: &str, generator: &str, variable: &str) -> [String; 3] {
    let [modifier_generator, modifier, bindings] = names;
    let mut out = [String::new(), String::new(), String::new()];
    let [first, second, third] = &mut out;

    open(first, modifier_generator, "hkbModifierGenerator", "0x1f81fae6");
    param(first, "variableBindingSet", "null");
    param(first, "userData", 1);
    param(first, "name", format!("{of}_MG"));
    param(first, "modifier", modifier);
    param(first, "generator", generator);
    close(first);

    open(second, modifier, "BSIsActiveModifier", "0xb0fde45a");
    param(second, "variableBindingSet", bindings);
    param(second, "userData", 2);
    param(second, "name", format!("{of}_IsActive"));
    param(second, "enable", "true");
    for index in 0..5 {
        param(second, &format!("bIsActive{index}"), "false");
        param(second, &format!("bInvertActive{index}"), "false");
    }
    close(second);

    third.push_str(&variable_bindings(bindings, &[("bIsActive0", variable)]));
    out
}

/// Fields of an object that a variable has the value of, or gets it from: `(field, index of the variable)`.
#[must_use]
pub fn variable_bindings(name: &str, bindings: &[(&str, &str)]) -> String {
    let mut out = String::new();
    open(&mut out, name, "hkbVariableBindingSet", "0x338ad4ff");
    let _ = writeln!(out, "\t\t\t<hkparam name=\"bindings\" numelements=\"{}\">", bindings.len());
    for (field, variable) in bindings {
        let _ = write!(
            out,
            "\t\t\t\t<hkobject>
\t\t\t\t\t<hkparam name=\"memberPath\">{field}</hkparam>
\t\t\t\t\t<hkparam name=\"variableIndex\">{variable}</hkparam>
\t\t\t\t\t<hkparam name=\"bitIndex\">-1</hkparam>
\t\t\t\t\t<hkparam name=\"bindingType\">BINDING_TYPE_VARIABLE</hkparam>
\t\t\t\t</hkobject>
"
        );
    }
    out.push_str("\t\t\t</hkparam>\n");
    param(&mut out, "indexOfBindingToEnable", -1);
    close(&mut out);
    out
}

/// Which actor of an animation for two a [`synchronized_clip`] plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairRole {
    /// The one that starts it: the tracks without a prefix.
    First,
    /// Its target: the tracks `2_...`.
    Second,
}

/// The clip of one actor of an animation for two, with the fields that FNIS gives it.
#[must_use]
pub fn synchronized_clip(name: &str, event: &str, clip: &str, role: PairRole) -> String {
    let mut out = String::new();
    open(&mut out, name, "BSSynchronizedClipGenerator", "0xd83bea64");
    param(&mut out, "variableBindingSet", "null");
    param(&mut out, "userData", 0);
    param(&mut out, "name", event);
    param(&mut out, "pClipGenerator", clip);
    // `&#9216;`: no string, as hkxcmd writes it.
    param(&mut out, "SyncAnimPrefix", if role == PairRole::First { "&#9216;" } else { "2_" });
    param(&mut out, "bSyncClipIgnoreMarkPlacement", "false");
    param(&mut out, "fGetToMarkTime", "0.000000");
    param(&mut out, "fMarkErrorThreshold", "0.100000");
    param(&mut out, "bLeadCharacter", role == PairRole::Second);
    param(&mut out, "bReorientSupportChar", "true");
    param(&mut out, "bApplyMotionFromRoot", "false");
    param(&mut out, "sAnimationBindingIndex", -1);
    close(&mut out);
    out
}

#[must_use]
pub fn clip_triggers(name: &str, triggers: &[Trigger]) -> String {
    let mut out = String::new();
    open(&mut out, name, "hkbClipTriggerArray", "0x59c23a0f");
    let _ = writeln!(out, "\t\t\t<hkparam name=\"triggers\" numelements=\"{}\">", triggers.len());
    for trigger in triggers {
        let _ = write!(
            out,
            "\t\t\t\t<hkobject>
\t\t\t\t\t<hkparam name=\"localTime\">{:.6}</hkparam>
\t\t\t\t\t<hkparam name=\"event\">
\t\t\t\t\t\t<hkobject>
\t\t\t\t\t\t\t<hkparam name=\"id\">{}</hkparam>
\t\t\t\t\t\t\t<hkparam name=\"payload\">{}</hkparam>
\t\t\t\t\t\t</hkobject>
\t\t\t\t\t</hkparam>
\t\t\t\t\t<hkparam name=\"relativeToEndOfClip\">{}</hkparam>
\t\t\t\t\t<hkparam name=\"acyclic\">false</hkparam>
\t\t\t\t\t<hkparam name=\"isAnnotation\">false</hkparam>
\t\t\t\t</hkobject>
",
            trigger.local_time,
            trigger.event,
            trigger.payload.as_deref().unwrap_or("null"),
            trigger.relative_to_end
        );
    }
    out.push_str("\t\t\t</hkparam>\n");
    close(&mut out);
    out
}

#[must_use]
pub fn state_info(name: &str, state_name: &str, state_id: i32, generator: &str) -> String {
    state_info_with(name, state_name, state_id, generator, &StateEvents::default())
}

#[must_use]
pub fn state_info_with(
    name: &str,
    state_name: &str,
    state_id: i32,
    generator: &str,
    events: &StateEvents<'_>,
) -> String {
    let mut out = String::new();
    open(&mut out, name, "hkbStateMachineStateInfo", "0xed7f9d0");
    param(&mut out, "variableBindingSet", "null");
    out.push_str("\t\t\t<hkparam name=\"listeners\" numelements=\"0\"></hkparam>\n");
    param(&mut out, "enterNotifyEvents", events.enter.unwrap_or("null"));
    param(&mut out, "exitNotifyEvents", events.exit.unwrap_or("null"));
    param(&mut out, "transitions", events.transitions.unwrap_or("null"));
    param(&mut out, "generator", generator);
    param(&mut out, "name", state_name);
    param(&mut out, "stateId", state_id);
    param(&mut out, "probability", "1.000000");
    param(&mut out, "enable", "true");
    close(&mut out);
    out
}

#[must_use]
pub fn blending_effect(name: &str, effect_name: &str) -> String {
    let mut out = String::new();
    open(&mut out, name, "hkbBlendingTransitionEffect", "0xfd8584fe");
    param(&mut out, "variableBindingSet", "null");
    param(&mut out, "userData", 0);
    param(&mut out, "name", effect_name);
    param(&mut out, "selfTransitionMode", "SELF_TRANSITION_MODE_CONTINUE_IF_CYCLIC_BLEND_IF_ACYCLIC");
    param(&mut out, "eventMode", "EVENT_MODE_PROCESS_ALL");
    param(&mut out, "duration", "0.600000");
    param(&mut out, "toGeneratorStartTimeFraction", "0.000000");
    param(&mut out, "flags", "FLAG_IGNORE_FROM_WORLD_FROM_MODEL");
    param(&mut out, "endMode", "END_MODE_NONE");
    param(&mut out, "blendCurve", "BLEND_CURVE_SMOOTH");
    close(&mut out);
    out
}

/// One element of `transitions`, at the depth of a field of an object.
#[must_use]
pub fn transition(transition: &Transition) -> String {
    let interval = "\t\t\t\t\t\t<hkobject>
\t\t\t\t\t\t\t<hkparam name=\"enterEventId\">-1</hkparam>
\t\t\t\t\t\t\t<hkparam name=\"exitEventId\">-1</hkparam>
\t\t\t\t\t\t\t<hkparam name=\"enterTime\">0.000000</hkparam>
\t\t\t\t\t\t\t<hkparam name=\"exitTime\">0.000000</hkparam>
\t\t\t\t\t\t</hkobject>
";
    let nested = if transition.to_nested_state_id.is_some() { "FLAG_TO_NESTED_STATE_ID_IS_VALID|" } else { "" };
    let global = if transition.global { "FLAG_IS_GLOBAL_WILDCARD|" } else { "" };
    let flags = format!("{nested}FLAG_IS_LOCAL_WILDCARD|{global}FLAG_DISABLE_CONDITION");
    let to_nested = transition.to_nested_state_id.unwrap_or(0);
    format!(
        "\t\t\t\t<hkobject>
\t\t\t\t\t<hkparam name=\"triggerInterval\">
{interval}\t\t\t\t\t</hkparam>
\t\t\t\t\t<hkparam name=\"initiateInterval\">
{interval}\t\t\t\t\t</hkparam>
\t\t\t\t\t<hkparam name=\"transition\">{}</hkparam>
\t\t\t\t\t<hkparam name=\"condition\">null</hkparam>
\t\t\t\t\t<hkparam name=\"eventId\">{}</hkparam>
\t\t\t\t\t<hkparam name=\"toStateId\">{}</hkparam>
\t\t\t\t\t<hkparam name=\"fromNestedStateId\">0</hkparam>
\t\t\t\t\t<hkparam name=\"toNestedStateId\">{to_nested}</hkparam>
\t\t\t\t\t<hkparam name=\"priority\">0</hkparam>
\t\t\t\t\t<hkparam name=\"flags\">{flags}</hkparam>
\t\t\t\t</hkobject>
",
        transition.effect, transition.event, transition.to_state_id
    )
}

#[must_use]
pub fn transition_array(name: &str, transitions: &[Transition]) -> String {
    let mut out = String::new();
    open(&mut out, name, "hkbStateMachineTransitionInfoArray", "0xe397b11e");
    let _ = writeln!(out, "\t\t\t<hkparam name=\"transitions\" numelements=\"{}\">", transitions.len());
    for one in transitions {
        out.push_str(&transition(one));
    }
    out.push_str("\t\t\t</hkparam>\n");
    close(&mut out);
    out
}

#[must_use]
pub fn state_machine(
    name: &str,
    machine_name: &str,
    start_state_id: i32,
    states: &[String],
    wildcards: Option<&str>,
    bindings: Option<&str>,
) -> String {
    let mut out = String::new();
    open(&mut out, name, "hkbStateMachine", "0x816c1dcb");
    param(&mut out, "variableBindingSet", bindings.unwrap_or("null"));
    param(&mut out, "userData", 0);
    param(&mut out, "name", machine_name);
    out.push_str(
        "\t\t\t<hkparam name=\"eventToSendWhenStateOrTransitionChanges\">
\t\t\t\t<hkobject>
\t\t\t\t\t<hkparam name=\"id\">-1</hkparam>
\t\t\t\t\t<hkparam name=\"payload\">null</hkparam>
\t\t\t\t</hkobject>
\t\t\t</hkparam>
",
    );
    param(&mut out, "startStateChooser", "null");
    param(&mut out, "startStateId", start_state_id);
    for field in [
        "returnToPreviousStateEventId",
        "randomTransitionEventId",
        "transitionToNextHigherStateEventId",
        "transitionToNextLowerStateEventId",
        "syncVariableIndex",
    ] {
        param(&mut out, field, -1);
    }
    param(&mut out, "wrapAroundStateId", "false");
    param(&mut out, "maxSimultaneousTransitions", 32);
    param(&mut out, "startStateMode", "START_STATE_MODE_DEFAULT");
    param(&mut out, "selfTransitionMode", "SELF_TRANSITION_MODE_NO_TRANSITION");
    let _ = writeln!(out, "\t\t\t<hkparam name=\"states\" numelements=\"{}\">", states.len());
    for state in states {
        let _ = writeln!(out, "\t\t\t\t{state}");
    }
    out.push_str("\t\t\t</hkparam>\n");
    param(&mut out, "wildcardTransitions", wildcards.unwrap_or("null"));
    close(&mut out);
    out
}

/// Events with payloads (`null`, or an `hkbStringEventPayload`), sent when a state is entered or left.
#[must_use]
pub fn event_properties(name: &str, events: &[(impl std::fmt::Display, &str)]) -> String {
    let mut out = String::new();
    open(&mut out, name, "hkbStateMachineEventPropertyArray", "0xb07b4388");
    let _ = writeln!(out, "\t\t\t<hkparam name=\"events\" numelements=\"{}\">", events.len());
    for (id, payload) in events {
        let _ = write!(
            out,
            "\t\t\t\t<hkobject>
\t\t\t\t\t<hkparam name=\"id\">{id}</hkparam>
\t\t\t\t\t<hkparam name=\"payload\">{payload}</hkparam>
\t\t\t\t</hkobject>
"
        );
    }
    out.push_str("\t\t\t</hkparam>\n");
    close(&mut out);
    out
}

/// e.g. the `AnimObject` of `AnimObjLoad`.
#[must_use]
pub fn string_payload(name: &str, data: &str) -> String {
    let mut out = String::new();
    open(&mut out, name, "hkbStringEventPayload", "0xed04256a");
    param(&mut out, "data", data);
    close(&mut out);
    out
}

/// The elements of `eventInfos` for new events: `{ flags: 0 }` each.
#[must_use]
pub fn event_infos(count: usize, depth: usize) -> String {
    let tabs = "\t".repeat(depth);
    let mut out = String::new();
    for _ in 0..count {
        let _ = writeln!(out, "{tabs}<hkobject>\n{tabs}\t<hkparam name=\"flags\">0</hkparam>\n{tabs}</hkobject>");
    }
    out
}

/// `<hkcstring>` lines.
#[must_use]
pub fn strings<S: AsRef<str>>(values: &[S], depth: usize) -> String {
    let tabs = "\t".repeat(depth);
    let mut out = String::new();
    for value in values {
        let _ = writeln!(out, "{tabs}<hkcstring>{}</hkcstring>", value.as_ref());
    }
    out
}
