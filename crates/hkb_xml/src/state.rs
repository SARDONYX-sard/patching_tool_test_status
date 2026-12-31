use std::fmt::Write as _;

use super::{close, open, param};

/// The fields of a state besides its generator.
#[derive(Debug, Clone, Default)]
pub struct StateEvents<'a> {
    /// `hkbStateMachineEventPropertyArray`s, sent on entering and leaving.
    pub enter: Option<&'a str>,
    pub exit: Option<&'a str>,
    /// `hkbStateMachineTransitionInfoArray` of the state itself.
    pub transitions: Option<&'a str>,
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
    out.push_str(xml_lines!(3 r#"<hkparam name="listeners" numelements="0"></hkparam>"#,));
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
    out.push_str(xml_lines! {
        3 r#"<hkparam name="eventToSendWhenStateOrTransitionChanges">"#,
          4 "<hkobject>",
            5 r#"<hkparam name="id">-1</hkparam>"#,
            5 r#"<hkparam name="payload">null</hkparam>"#,
          4 "</hkobject>",
        3 "</hkparam>",
    });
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
    let _ = writeln!(out, xml_lines!(3 r#"<hkparam name="states" numelements="{}">"#), states.len());
    for state in states {
        let _ = writeln!(out, xml_lines!(4 "{state}"), state = state);
    }
    out.push_str(xml_lines!(3 "</hkparam>",));
    param(&mut out, "wildcardTransitions", wildcards.unwrap_or("null"));
    close(&mut out);
    out
}
