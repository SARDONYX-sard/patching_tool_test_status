use hkx::Object;

use super::{Id, ObjectBuilder, Text};

/// The fields of a state besides its generator: names of objects.
#[derive(Debug, Clone, Default)]
pub struct StateEvents<'a> {
    /// `hkbStateMachineEventPropertyArray`s, sent on entering and leaving.
    pub enter: Option<Text<'a>>,
    pub exit: Option<Text<'a>>,
    /// `hkbStateMachineTransitionInfoArray` of the state itself.
    pub transitions: Option<Text<'a>>,
}

pub fn state_info<'a>(
    state_name: impl Into<Text<'a>>,
    state_id: i32,
    generator: impl Into<Text<'a>>,
    events: StateEvents<'a>,
) -> Result<Object<'a>, String> {
    let state = ObjectBuilder::new("hkbStateMachineStateInfo")?
        .pointer("enterNotifyEvents", events.enter)?
        .pointer("exitNotifyEvents", events.exit)?
        .pointer("transitions", events.transitions)?
        .pointer("generator", Some(generator.into()))?
        .text("name", state_name)?
        .int("stateId", state_id)?
        .real("probability", 1.0)?
        .bool("enable", true)?;
    Ok(state.build())
}

/// `states`, `wildcards` and `bindings` are names of objects.
pub fn state_machine<'a>(
    machine_name: impl Into<Text<'a>>,
    start_state_id: i32,
    states: Vec<Text<'a>>,
    wildcards: Option<Text<'a>>,
    bindings: Option<Text<'a>>,
) -> Result<Object<'a>, String> {
    let no_event = ObjectBuilder::new("hkbEvent")?.event("id", Id::Index(-1))?.build();

    let machine = ObjectBuilder::new("hkbStateMachine")?
        .pointer("variableBindingSet", bindings)?
        .text("name", machine_name)?
        .object("eventToSendWhenStateOrTransitionChanges", no_event)?
        .int("startStateId", start_state_id)?
        .int("returnToPreviousStateEventId", -1)?
        .int("randomTransitionEventId", -1)?
        .int("transitionToNextHigherStateEventId", -1)?
        .int("transitionToNextLowerStateEventId", -1)?
        .int("syncVariableIndex", -1)?
        .int("maxSimultaneousTransitions", 32)?
        .names("startStateMode", "START_STATE_MODE_DEFAULT")?
        .names("selfTransitionMode", "SELF_TRANSITION_MODE_NO_TRANSITION")?
        .pointers("states", states)?
        .pointer("wildcardTransitions", wildcards)?;
    Ok(machine.build())
}
