//! Test animations, made from the rest pose of a skeleton.
//!
//! Each one turns a few bones so that they point in a direction of the world, e.g. the right arm up.
//! That is enough to tell at a glance which test played, and it is made from nothing but numbers:
//! no animation of the game or of another mod is in it.
//!
//! ```text
//! weight 1 ┤    ┌──────────────┐
//!          │   /                \n//!        0 ┼──┘                  └──
//!          0  RAMP        duration - RAMP   duration
//! ```
//!
//! The game's axes: Z is up, the actor looks along +Y, and its right hand is at +X.
//!
//! Follow a frame from [`Pose`] through the timeline to local bone tracks in [`make_moves`].
//! [`Actor`] also applies whole-body motion before writing the tracks.
mod body;
mod paired;
mod pose;
mod rotation;
#[cfg(test)]
mod tests;
mod time;
mod tracks;

pub use body::Body;
pub use paired::{Actor, make_paired};
pub use pose::{Aim, Pose, bone_positions};
use rig::{Animation, Skeleton};
pub use time::frame_at;
use tracks::Tracks;

/// Seconds to go from the rest pose to the full pose, and back.
const RAMP: f32 = 0.5;

/// From the base pose to the aims, and back.
///
/// # Errors
/// A bone of `aims` is not in the skeleton.
pub fn make(skeleton: &Skeleton, base: &[Aim], aims: &[Aim], duration: f32) -> Result<Animation, String> {
    let rest = Pose { place: None, aims: &[] };
    let full = Pose { place: None, aims: &[aims] };
    make_moves(skeleton, base, &[(0.0, rest), (RAMP, full), (duration - RAMP, full), (duration, rest)], duration)
}

/// From pose to pose, each at its time (in seconds, from 0 to `duration`).
///
/// # Errors
/// The timeline is empty or a named bone is missing from the skeleton.
pub fn make_moves(
    skeleton: &Skeleton,
    base: &[Aim],
    poses: &[(f32, Pose<'_>)],
    duration: f32,
) -> Result<Animation, String> {
    let mut tracks = Tracks::new(duration, skeleton.bones.len());
    tracks.append(skeleton, base, poses, None)?;
    tracks.finish()
}
