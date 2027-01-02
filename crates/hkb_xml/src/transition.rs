use hkx::Object;

use super::{Id, ObjectBuilder, Text};

/// A transition of a state machine, to a state of it on an event.
#[derive(Debug, Clone)]
pub struct Transition<'a> {
    pub event: Id<'a>,
    pub to_state_id: i32,
    /// The name of an `hkbBlendingTransitionEffect`. `None`: no blend.
    pub effect: Option<Text<'a>>,
    /// Global: the event works wherever the graph is. FNIS makes all its wildcards global.
    pub global: bool,
    /// A state of the state machine of the target state, to start in: the first of a sequence.
    pub to_nested_state_id: Option<i32>,
}

pub fn blending_effect<'a>(effect_name: impl Into<Text<'a>>) -> Result<Object<'a>, String> {
    let effect = ObjectBuilder::new("hkbBlendingTransitionEffect")?
        .text("name", effect_name)?
        .names("selfTransitionMode", "SELF_TRANSITION_MODE_CONTINUE_IF_CYCLIC_BLEND_IF_ACYCLIC")?
        .names("eventMode", "EVENT_MODE_PROCESS_ALL")?
        .real("duration", 0.6)?
        .names("flags", "FLAG_IGNORE_FROM_WORLD_FROM_MODEL")?
        .names("endMode", "END_MODE_NONE")?
        .names("blendCurve", "BLEND_CURVE_SMOOTH")?;
    Ok(effect.build())
}

/// One element of `transitions`. A patch adds it to an array of the game.
pub fn transition(transition: Transition<'_>) -> Result<Object<'_>, String> {
    let always = || -> Result<_, String> {
        let interval = ObjectBuilder::new("hkbStateMachineTimeInterval")?
            .event("enterEventId", Id::Index(-1))?
            .event("exitEventId", Id::Index(-1))?;
        Ok(interval.build())
    };

    let nested = if transition.to_nested_state_id.is_some() { "|FLAG_TO_NESTED_STATE_ID_IS_VALID" } else { "" };
    let global = if transition.global { "|FLAG_IS_GLOBAL_WILDCARD" } else { "" };
    let flags = format!("FLAG_IS_LOCAL_WILDCARD|FLAG_DISABLE_CONDITION{global}{nested}");

    let element = ObjectBuilder::new("hkbStateMachineTransitionInfo")?
        .object("triggerInterval", always()?)?
        .object("initiateInterval", always()?)?
        .pointer("transition", transition.effect)?
        .event("eventId", transition.event)?
        .int("toStateId", transition.to_state_id)?
        .int("toNestedStateId", transition.to_nested_state_id.unwrap_or(0))?
        .names("flags", &flags)?;
    Ok(element.build())
}

pub fn transition_array<'a>(transitions: impl IntoIterator<Item = Transition<'a>>) -> Result<Object<'a>, String> {
    let transitions = transitions.into_iter().map(transition).collect::<Result<Vec<_>, _>>()?;
    Ok(ObjectBuilder::new("hkbStateMachineTransitionInfoArray")?.objects("transitions", transitions)?.build())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{IdMacro, write_element};

    fn edge(event: Id<'static>) -> Transition<'static> {
        Transition { event, to_state_id: 4, effect: Some("#0200".into()), global: false, to_nested_state_id: None }
    }

    fn xml(edge: Transition<'_>, macros: IdMacro) -> String {
        let mut out = String::new();
        write_element(&mut out, &transition(edge).unwrap(), macros, 4).unwrap();
        out
    }

    #[test]
    fn an_event_is_a_number_or_the_macro_of_the_patcher() {
        for (event, macros, text) in [
            (Id::Index(12), IdMacro::Standard, "12"),
            (Id::name("MyWave"), IdMacro::Standard, "$eventID[MyWave]$"),
            (Id::name("MyWave"), IdMacro::Nemx, "$@EventID[MyWave]$"),
        ] {
            let xml = xml(edge(event), macros);
            assert!(xml.contains(&format!(r#"<hkparam name="eventId">{text}</hkparam>"#)), "{xml}");
        }
    }

    #[test]
    fn nested_zero_and_missing_nested_state_have_different_flags() {
        let flags = |edge| {
            let xml = xml(edge, IdMacro::Standard);
            let (_, flags) = xml.split_once(r#"<hkparam name="flags">"#).unwrap();
            flags.split_once('<').unwrap().0.to_owned()
        };

        let nested = Transition { to_nested_state_id: Some(0), global: true, ..edge(Id::Index(7)) };
        assert_eq!(flags(edge(Id::Index(6))), "FLAG_IS_LOCAL_WILDCARD|FLAG_DISABLE_CONDITION");
        assert_eq!(
            flags(nested),
            "FLAG_TO_NESTED_STATE_ID_IS_VALID|FLAG_IS_LOCAL_WILDCARD|FLAG_IS_GLOBAL_WILDCARD|FLAG_DISABLE_CONDITION"
        );
    }
}
