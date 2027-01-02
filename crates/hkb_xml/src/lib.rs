//! Objects of behaviors, for whole files and for patches.
//!
//! Each function makes one [`hkx::Object`]. The caller names it, and either puts all objects into a document (FNIS),
//! or writes each as XML in the format of hkxcmd that Nemesis and Pandora use ([`write_object`]).
//!
//! ```text
//! hkbStateMachine ── states ──> hkbStateMachineStateInfo ── generator ──> hkbClipGenerator ── triggers
//!       └── wildcardTransitions ──> hkbStateMachineTransitionInfoArray (event -> state)
//! ```
//!
//! Objects point to others by name, and may point to those of the game, which are not here. An event or variable is
//! its index in a whole behavior, or in a patch its name: see [`Id`]. The caller owns graph assembly, ID resolution
//! and binary serialization.
//!
//! # Errors
//! The functions that make objects fail only if a class or field is not as the class table of [`hkx`] has it, or if a
//! number is too large for its field.
#![allow(clippy::missing_errors_doc, reason = "The same for all: see above")]

#[macro_use]
mod indent;
mod clip;
mod events;
mod object;
mod state;
mod transition;
mod variables;
mod write;

pub use clip::{PairRole, Trigger, clip_generator, clip_triggers, synchronized_clip};
pub use events::{event_infos, event_properties, string_payload, strings};
pub use object::{Id, NamedObject, ObjectBuilder, Text};
pub use state::{StateEvents, state_info, state_machine};
pub use transition::{Transition, blending_effect, transition, transition_array};
pub use variables::{ANIMATION_DRIVEN, AnimationDriven, animation_driven, variable_bindings};
pub use write::{IdMacro, write_element, write_object};
