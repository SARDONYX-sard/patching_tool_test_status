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

mod behavior;
mod list;
mod model;

#[cfg(test)]
mod tests;

pub use behavior::behavior;
pub use list::{lines, list};
pub use model::{Animation, Entry, ListKind, Step, StepOption, Value, What};

use crate::{Files, actors::ActorFiles, hkx_io};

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
    let hkx = behavior::objects(namespace, actor, entries)
        .and_then(hkx_io::objects_to_hkx)
        .map_err(|error| format!("FNIS behavior of {namespace}: {error}"))?;

    let folder = format!("meshes/{}", actor.folder);
    let list_path = format!("{folder}/animations/{namespace}/{}", actor.fnis_list_name(namespace));
    let behavior_path = format!("{folder}/{}", actor.fnis_behavior_path(namespace));

    Ok(Files::from([(list_path, list(title, entries).into_bytes()), (behavior_path, hkx)]))
}
