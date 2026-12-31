use std::fmt::Write as _;

use super::{close, open, param};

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
    let mut out = String::new();
    write_transition(&mut out, transition);
    out
}

/// Append a transition directly to an existing array or patch fragment.
pub fn write_transition(out: &mut String, transition: &Transition) {
    let interval = xml_lines! {
        6 "<hkobject>",
          7 r#"<hkparam name="enterEventId">-1</hkparam>"#,
          7 r#"<hkparam name="exitEventId">-1</hkparam>"#,
          7 r#"<hkparam name="enterTime">0.000000</hkparam>"#,
          7 r#"<hkparam name="exitTime">0.000000</hkparam>"#,
        6 "</hkobject>",
    };
    let nested = if transition.to_nested_state_id.is_some() { "FLAG_TO_NESTED_STATE_ID_IS_VALID|" } else { "" };
    let global = if transition.global { "FLAG_IS_GLOBAL_WILDCARD|" } else { "" };
    let to_nested = transition.to_nested_state_id.unwrap_or(0);
    let _ = write!(
        out,
        xml_lines! {
            4 "<hkobject>",
              5 r#"<hkparam name="triggerInterval">"#,
                raw "{interval}",
              5 "</hkparam>",
              5 r#"<hkparam name="initiateInterval">"#,
                raw "{interval}",
              5 "</hkparam>",
              5 r#"<hkparam name="transition">{}</hkparam>"#,
              5 r#"<hkparam name="condition">null</hkparam>"#,
              5 r#"<hkparam name="eventId">{}</hkparam>"#,
              5 r#"<hkparam name="toStateId">{}</hkparam>"#,
              5 r#"<hkparam name="fromNestedStateId">0</hkparam>"#,
              5 r#"<hkparam name="toNestedStateId">{to_nested}</hkparam>"#,
              5 r#"<hkparam name="priority">0</hkparam>"#,
              5 r#"<hkparam name="flags">{nested}FLAG_IS_LOCAL_WILDCARD|{global}FLAG_DISABLE_CONDITION</hkparam>"#,
            4 "</hkobject>",
        },
        transition.effect,
        transition.event,
        transition.to_state_id,
        interval = interval,
        to_nested = to_nested,
        nested = nested,
        global = global
    );
}

#[must_use]
pub fn transition_array(name: &str, transitions: &[Transition]) -> String {
    let mut out = String::new();
    open(&mut out, name, "hkbStateMachineTransitionInfoArray", "0xe397b11e");
    let _ = writeln!(out, xml_lines!(3 r#"<hkparam name="transitions" numelements="{}">"#), transitions.len());
    for one in transitions {
        write_transition(&mut out, one);
    }
    out.push_str(xml_lines!(3 "</hkparam>",));
    close(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge(event: &str) -> Transition {
        Transition {
            event: event.into(),
            to_state_id: 4,
            effect: "#0200".into(),
            global: false,
            to_nested_state_id: None,
        }
    }

    #[test]
    fn numeric_and_symbolic_event_ids_are_kept_verbatim() {
        for id in ["12", "$eventID[MyWave]$"] {
            let xml = transition(&edge(id));
            assert!(xml.contains(&format!(r#"<hkparam name="eventId">{id}</hkparam>"#)));
            assert!(!xml.contains("FLAG_TO_NESTED_STATE_ID_IS_VALID"));
        }
    }

    #[test]
    fn nested_zero_and_missing_nested_state_have_different_flags() {
        let nested = Transition { to_nested_state_id: Some(0), global: true, ..edge("7") };
        let mut fragment = String::new();
        write_transition(&mut fragment, &edge("6"));
        write_transition(&mut fragment, &nested);
        let array = transition_array("#0300", &[edge("6"), nested]);
        assert!(array.contains(&fragment));
        assert_eq!(array.matches("FLAG_TO_NESTED_STATE_ID_IS_VALID").count(), 1);
        assert_eq!(array.matches("FLAG_IS_GLOBAL_WILDCARD").count(), 1);
    }
}
