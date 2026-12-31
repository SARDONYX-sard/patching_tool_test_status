//! Objects of behaviors as XML, in the format of hkxcmd that Nemesis and Pandora use.
//!
//! An event is given as text: a number in a whole behavior (`12`), or `$eventID[MyWave]$` in a patch,
//! which the patcher replaces with the number of the event in the merged behavior.
//!
//! ```text
//! hkbStateMachine ── states ──> hkbStateMachineStateInfo ── generator ──> hkbClipGenerator ── triggers
//!       └── wildcardTransitions ──> hkbStateMachineTransitionInfoArray (event -> state)
//! ```
//!
//! Callers supply XML-ready values, including symbolic references used by patchers.
//! The caller owns graph assembly, ID resolution and binary serialization.
#[macro_use]
mod indent;
mod clip;
mod events;
mod state;
mod transition;
mod variables;

use std::fmt::Write as _;

pub use clip::{PairRole, Trigger, clip_generator, clip_triggers, synchronized_clip};
pub use events::{event_infos, event_properties, string_payload, strings};
pub use state::{StateEvents, state_info, state_info_with, state_machine};
pub use transition::{Transition, blending_effect, transition, transition_array, write_transition};
pub use variables::{ANIMATION_DRIVEN, AnimationDriven, NamedObject, animation_driven, variable_bindings};

fn open(out: &mut String, name: &str, class: &str, signature: &str) {
    let _ = writeln!(
        out,
        xml_lines!(2 r#"<hkobject name="{name}" class="{class}" signature="{signature}">"#),
        name = name,
        class = class,
        signature = signature
    );
}

fn param(out: &mut String, name: impl std::fmt::Display, value: impl std::fmt::Display) {
    let _ = writeln!(out, xml_lines!(3 r#"<hkparam name="{name}">{value}</hkparam>"#), name = name, value = value);
}

fn close(out: &mut String) {
    out.push_str(xml_lines!(2 "</hkobject>",));
}
