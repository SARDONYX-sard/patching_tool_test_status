//! Layout of a two-actor animation. Both actors write into a single track buffer.
use rig::{Animation, Bone, Skeleton, Transform};

use super::{Aim, Body, Pose, tracks::Tracks};

/// One actor of an animation for two: its skeleton, and how it moves.
#[derive(Debug, Clone, Copy)]
pub struct Actor<'a> {
    pub skeleton: &'a Skeleton,
    pub base: &'a [Aim],
    pub poses: &'a [(f32, Pose<'a>)],
    pub body: &'a [(f32, Body)],
}

impl Actor<'_> {
    /// The animation of this actor alone.
    ///
    /// # Errors
    /// The timeline is empty or a named bone is missing from the skeleton.
    pub fn animation(&self, duration: f32) -> Result<Animation, String> {
        let mut tracks = Tracks::new(duration, self.skeleton.bones.len());
        self.append(&mut tracks)?;
        tracks.finish()
    }

    fn append(&self, tracks: &mut Tracks) -> Result<(), String> {
        tracks.append(self.skeleton, self.base, self.poses, Some(self.body))
    }
}

/// An animation for two actors (`pa`, `km` of FNIS), with the skeleton of its tracks. The second one may be a
/// creature: it has the tracks of its own skeleton.
///
/// The tracks are those of the paired animations of the game:
///
/// ```text
/// PairedRoot        the scene
/// 2_                where the second actor stands: `forward` in front of the first, facing it
/// 2_<bone>...       the second actor
/// NPC               where the first actor stands: at the scene
/// <bone>...         the first actor
/// ```
///
/// # Errors
/// An actor has an empty timeline or a named bone is missing from its skeleton.
pub fn make_paired(
    first: Actor<'_>,
    second: Actor<'_>,
    duration: f32,
    forward: f32,
) -> Result<(Animation, Skeleton), String> {
    let count = first.skeleton.bones.len().saturating_add(second.skeleton.bones.len()).saturating_add(3);
    let mut tracks = Tracks::new(duration, count);
    let mut bones = Vec::with_capacity(count);
    let bone = |name| Bone { name, parent: None, rest: Transform::IDENTITY };

    bones.push(bone("PairedRoot".to_owned()));
    tracks.constant(Transform::IDENTITY);

    // A half turn about Z maps +Y to −Y so the second actor faces the first.
    bones.push(bone("2_".to_owned()));
    tracks.constant(Transform { position: [0.0, forward, 0.0], rotation: [0.0, 0.0, 1.0, 0.0], ..Transform::IDENTITY });
    bones.extend(second.skeleton.bones.iter().map(|b| bone(format!("2_{}", b.name))));
    second.append(&mut tracks)?;

    bones.push(bone("NPC".to_owned()));
    tracks.constant(Transform::IDENTITY);
    bones.extend(first.skeleton.bones.iter().map(|b| bone(b.name.clone())));
    first.append(&mut tracks)?;
    Ok((tracks.finish()?, Skeleton { bones }))
}
