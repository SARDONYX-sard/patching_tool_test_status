//! Pose constraints are in actor space. Tracks store each transform relative to its parent.
use std::collections::HashMap;

use rig::{Animation, Skeleton, Transform, Vec3, normalize};

use super::rotation::{arc, multiply, sub};

/// A bone that points to a direction of the world.
#[derive(Debug, Clone, Copy)]
pub struct Aim {
    /// e.g. `NPC R UpperArm [RUar]`
    pub bone: &'static str,
    /// The bone whose position the direction is measured to, e.g. `NPC R Forearm [RLar]`
    pub toward: &'static str,
    /// In the world, need not have the length 1.
    pub direction: Vec3,
}

/// How an actor holds itself: the base pose, with some bones turned and maybe one put elsewhere.
#[derive(Debug, Clone, Copy)]
pub struct Pose<'a> {
    /// A bone and its position from the actor, e.g. the hips on the seat of a chair.
    pub place: Option<(&'a str, Vec3)>,
    /// Applied one after the other, e.g. the legs, then an arm.
    pub aims: &'a [&'a [Aim]],
}

/// Build the base once. Reuse the same world buffer for every constraint of every pose.
pub(super) fn prepare(
    skeleton: &Skeleton,
    base: &[Aim],
    poses: &[(f32, Pose<'_>)],
) -> Result<Vec<(f32, Vec<Transform>)>, String> {
    let mut world = Vec::new();
    let mut initial: Vec<_> = skeleton.bones.iter().map(|b| b.rest).collect();
    aim(skeleton, &mut initial, &mut world, base)?;
    poses
        .iter()
        .map(|(time, pose)| {
            let mut local = initial.clone();
            if let Some((name, position)) = pose.place {
                let bone = index_of(skeleton, name)?;
                update_world(skeleton, &local, &mut world);
                let placed = Transform { position, ..world[bone] };
                local[bone] = to_local(skeleton, &world, bone, &placed);
            }
            for aims in pose.aims {
                aim(skeleton, &mut local, &mut world, aims)?;
            }
            Ok((*time, local))
        })
        .collect()
}

/// Apply constraints in input order. Aim parents first because turning a shoulder moves the elbow.
fn aim(skeleton: &Skeleton, local: &mut [Transform], world: &mut Vec<Transform>, aims: &[Aim]) -> Result<(), String> {
    for aim in aims {
        let bone = index_of(skeleton, aim.bone)?;
        let toward = index_of(skeleton, aim.toward)?;
        update_world(skeleton, local.iter(), world);
        let current = sub(world[toward].position, world[bone].position);
        let turn = arc(current, aim.direction);
        let rotation = normalize(multiply(turn, world[bone].rotation));
        local[bone] = to_local(skeleton, world, bone, &Transform { rotation, ..world[bone] });
    }
    Ok(())
}

fn index_of(skeleton: &Skeleton, name: &str) -> Result<usize, String> {
    let found = skeleton.bones.iter().position(|bone| bone.name == name);
    found.ok_or_else(|| format!("the skeleton has no bone `{name}`"))
}

/// Undo the parent's transform so the new position and rotation can be stored in the track.
pub(super) fn to_local(skeleton: &Skeleton, world: &[Transform], bone: usize, transform: &Transform) -> Transform {
    skeleton.bones[bone].parent.map_or(*transform, |parent| world[parent].difference(transform))
}

/// Parents precede children. Without scaling, `p_world = p_parent + R_parent · p_local`.
/// For example, turning the shoulder rotates a hand offset without changing its length.
pub(super) fn update_world<'a>(
    skeleton: &Skeleton,
    local: impl IntoIterator<Item = &'a Transform>,
    world: &mut Vec<Transform>,
) {
    world.clear();
    world.reserve(skeleton.bones.len());
    for (bone, transform) in skeleton.bones.iter().zip(local) {
        let parent = bone.parent.and_then(|parent| world.get(parent));
        world.push(parent.map_or(*transform, |parent| parent.then(transform)));
    }
}

/// Where the bones are at a frame, by name, from the actor. To check an animation.
#[must_use]
pub fn bone_positions<'a>(skeleton: &'a Skeleton, animation: &Animation, frame: usize) -> HashMap<&'a str, Vec3> {
    let mut world = Vec::with_capacity(skeleton.bones.len());
    update_world(skeleton, animation.frame(frame), &mut world);
    skeleton.bones.iter().zip(world).map(|(bone, at)| (bone.name.as_str(), at.position)).collect()
}

#[cfg(test)]
mod tests {
    use rig::Bone;

    use super::*;

    #[test]
    fn placement_is_relative_to_the_actor_even_if_the_parent_is_offset() {
        let root = Transform { position: [0.0, 0.0, 10.0], ..Transform::IDENTITY };
        let skeleton = Skeleton {
            bones: vec![
                Bone { name: "root".into(), parent: None, rest: root },
                Bone { name: "hips".into(), parent: Some(0), rest: Transform::IDENTITY },
            ],
        };
        let pose = Pose { place: Some(("hips", [0.0, 0.0, 35.0])), aims: &[] };
        let poses = prepare(&skeleton, &[], &[(0.0, pose)]).unwrap();
        assert!((poses[0].1[1].position[2] - 25.0).abs() < 1e-5);
    }
}
