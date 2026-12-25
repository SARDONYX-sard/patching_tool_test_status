//! Test animations, made from the rest pose of a skeleton.
//!
//! Each one turns a few bones so that they point in a direction of the world, e.g. the right arm up.
//! That is enough to tell at a glance which test played, and it is made from nothing but numbers:
//! no animation of the game or of another mod is in it.
//!
//! ```text
//! weight 1 ┤    ┌──────────────┐
//!          │   /                \
//!        0 ┼──┘                  └──
//!          0  RAMP        duration - RAMP   duration
//! ```
//!
//! The game's axes: Z is up, the actor looks along +Y, and its right hand is at +X.
use std::collections::HashMap;

use rig::{Animation, Quat, Skeleton, Transform, Vec3, nlerp, normalize};

/// Frames for each second.
const FRAME_RATE: f32 = 30.0;
/// Seconds to go from the rest pose to the full pose, and back.
const RAMP: f32 = 0.5;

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
/// A bone of the poses is not in the skeleton.
pub fn make_moves(
    skeleton: &Skeleton,
    base: &[Aim],
    poses: &[(f32, Pose<'_>)],
    duration: f32,
) -> Result<Animation, String> {
    let rest: Vec<Transform> = skeleton.bones.iter().map(|bone| bone.rest).collect();
    let base_pose = aimed(skeleton, &rest, base)?;
    let poses = poses
        .iter()
        .map(|(time, pose)| Ok((*time, posed(skeleton, &base_pose, pose)?)))
        .collect::<Result<Vec<_>, String>>()?;

    let frames = frame_at(duration).saturating_add(1);
    let mut keys = Vec::with_capacity(frames.saturating_mul(rest.len()));
    for bone in 0..rest.len() {
        for frame in 0..frames {
            keys.push(at_time(&poses, bone, time_of(frame, frames, duration)));
        }
    }
    Animation::new(duration, frames, keys, Vec::new()).map_err(|error| error.to_string())
}

/// The frame that an animation of this module shows after some seconds.
#[must_use]
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a few seconds; out of range: the nearest number"
)]
pub fn frame_at(time: f32) -> usize {
    (time * FRAME_RATE).round() as usize
}

/// When a frame is shown: the last one of `frames` at the end.
#[expect(clippy::as_conversions, clippy::cast_precision_loss, reason = "a few hundred frames")]
fn time_of(frame: usize, frames: usize, duration: f32) -> f32 {
    duration * frame as f32 / frames.saturating_sub(1) as f32
}

/// A bone between the pose before `time` and the one after it.
fn at_time(poses: &[(f32, Vec<Transform>)], bone: usize, time: f32) -> Transform {
    let after = poses.iter().position(|(at, _)| *at > time).unwrap_or(poses.len());
    let (start, from) = &poses[after.saturating_sub(1)];
    let Some((end, to)) = poses.get(after) else { return from[bone] };
    blend(&from[bone], &to[bone], smooth((time - start) / (end - start)))
}

fn posed(skeleton: &Skeleton, base_pose: &[Transform], pose: &Pose<'_>) -> Result<Vec<Transform>, String> {
    let mut local = base_pose.to_vec();
    if let Some((name, position)) = pose.place {
        let bone = index_of(skeleton, name)?;
        let world = world_transforms(skeleton, &local);
        let placed = Transform { position, ..world[bone] };
        local[bone] = to_local(skeleton, &world, bone, &placed);
    }
    for aims in pose.aims {
        local = aimed(skeleton, &local, aims)?;
    }
    Ok(local)
}

/// How the whole body is moved from where it stands: turned around its feet, then put elsewhere. In degrees.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Body {
    /// Around the vertical axis.
    pub turn: f32,
    /// Forward; negative: on its back.
    pub lean: f32,
    /// On its right side.
    pub roll: f32,
    /// To the front.
    pub forward: f32,
}

impl Body {
    fn between(self, to: Self, part: f32) -> Self {
        let mix = |from: f32, to: f32| from + (to - from) * part;
        Self {
            turn: mix(self.turn, to.turn),
            lean: mix(self.lean, to.lean),
            roll: mix(self.roll, to.roll),
            forward: mix(self.forward, to.forward),
        }
    }

    fn transform(self) -> Transform {
        let about = |axis: usize, degrees: f32| {
            let (sin, cos) = (degrees.to_radians() / 2.0).sin_cos();
            let mut rotation = [0.0, 0.0, 0.0, cos];
            rotation[axis] = sin;
            rotation
        };
        let rotation = multiply(about(2, self.turn), multiply(about(0, -self.lean), about(1, self.roll)));
        Transform { position: [0.0, self.forward, 0.0], rotation, ..Transform::IDENTITY }
    }
}

/// Moves the whole body of an animation, from [`Body`] to [`Body`], each at its time. Its
/// lowest point stays as high as it was: a body that falls over lies on the floor, not in it or above it.
///
/// The top bone stays: the game takes the place of the actor from it. All bones on it are moved.
fn move_body(skeleton: &Skeleton, animation: &Animation, moves: &[(f32, Body)]) -> Result<Animation, String> {
    let (frames, bones) = (animation.frame_count(), skeleton.bones.len());
    let is_top = |bone: usize| skeleton.bones[bone].parent.is_none();
    let on_top = |bone: usize| skeleton.bones[bone].parent.is_some_and(is_top);
    let lowest = |world: &[Transform]| {
        (0..bones).filter(|&bone| !is_top(bone)).map(|bone| world[bone].position[2]).fold(f32::INFINITY, f32::min)
    };

    let mut tracks = vec![Vec::with_capacity(frames); bones];
    for frame in 0..frames {
        let time = time_of(frame, frames, animation.duration);
        let mut local: Vec<Transform> = animation.frame(frame).copied().collect();
        let world = world_transforms(skeleton, &local);
        let mut body = body_at(moves, time).transform();
        for on_floor in [false, true] {
            for bone in (0..bones).filter(|&bone| on_top(bone)) {
                local[bone] = to_local(skeleton, &world, bone, &body.then(&world[bone]));
            }
            if !on_floor {
                body.position[2] += lowest(&world) - lowest(&world_transforms(skeleton, &local));
            }
        }
        for (track, mut transform) in tracks.iter_mut().zip(local) {
            // The same rotation has two quaternions: that nearer to the frame before.
            if track.last().is_some_and(|last: &Transform| rig::dot(transform.rotation, last.rotation) < 0.0) {
                transform.rotation = transform.rotation.map(|part| -part);
            }
            track.push(transform);
        }
    }
    Animation::new(animation.duration, frames, tracks.concat(), Vec::new()).map_err(|error| error.to_string())
}

fn body_at(moves: &[(f32, Body)], time: f32) -> Body {
    let after = moves.iter().position(|(at, _)| *at > time).unwrap_or(moves.len());
    let Some((start, from)) = moves.get(after.saturating_sub(1)) else { return Body::default() };
    let Some((end, to)) = moves.get(after).filter(|(end, _)| end > start) else { return *from };
    from.between(*to, smooth((time - start) / (end - start)))
}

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
    /// A bone is not in the skeleton.
    pub fn animation(&self, duration: f32) -> Result<Animation, String> {
        move_body(self.skeleton, &make_moves(self.skeleton, self.base, self.poses, duration)?, self.body)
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
/// A bone of the aims is not in the skeleton.
pub fn make_paired(
    first: Actor<'_>,
    second: Actor<'_>,
    duration: f32,
    forward: f32,
) -> Result<(Animation, Skeleton), String> {
    let (first_skeleton, second_skeleton) = (first.skeleton, second.skeleton);
    let first = first.animation(duration)?;
    let second = second.animation(duration)?;
    let frames = first.frame_count();

    let count = first_skeleton.bones.len().saturating_add(second_skeleton.bones.len()).saturating_add(3);
    let mut bones = Vec::with_capacity(count);
    let mut keys = Vec::with_capacity(count.saturating_mul(frames));
    let mut add = |name: String, transforms: &mut dyn Iterator<Item = Transform>| {
        bones.push(rig::Bone { name, parent: None, rest: Transform::IDENTITY });
        keys.extend(transforms);
    };
    // Turned half around Z, to face the first actor.
    let facing = Transform { position: [0.0, forward, 0.0], rotation: [0.0, 0.0, 1.0, 0.0], ..Transform::IDENTITY };
    add("PairedRoot".to_owned(), &mut std::iter::repeat_n(Transform::IDENTITY, frames));
    add("2_".to_owned(), &mut std::iter::repeat_n(facing, frames));
    for (bone, track) in second_skeleton.bones.iter().zip(second.tracks()) {
        add(format!("2_{}", bone.name), &mut track.iter().copied());
    }
    add("NPC".to_owned(), &mut std::iter::repeat_n(Transform::IDENTITY, frames));
    for (bone, track) in first_skeleton.bones.iter().zip(first.tracks()) {
        add(bone.name.clone(), &mut track.iter().copied());
    }
    let animation = Animation::new(duration, frames, keys, Vec::new()).map_err(|error| error.to_string())?;
    Ok((animation, Skeleton { bones }))
}

/// 0 to 1, slow at both ends.
fn smooth(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

fn blend(from: &Transform, to: &Transform, weight: f32) -> Transform {
    let [x, y, z] = sub(to.position, from.position);
    let [from_x, from_y, from_z] = from.position;
    Transform {
        position: [from_x + x * weight, from_y + y * weight, from_z + z * weight],
        rotation: nlerp(from.rotation, to.rotation, weight),
        ..*from
    }
}

fn index_of(skeleton: &Skeleton, name: &str) -> Result<usize, String> {
    let found = skeleton.bones.iter().position(|bone| bone.name == name);
    found.ok_or_else(|| format!("the skeleton has no bone `{name}`"))
}

/// A transform in the world, relative to the parent of the bone.
fn to_local(skeleton: &Skeleton, world: &[Transform], bone: usize, transform: &Transform) -> Transform {
    skeleton.bones[bone].parent.map_or(*transform, |parent| world[parent].difference(transform))
}

/// `pose` (relative to the parents), with each bone of `aims` turned to its direction.
///
/// Bones are in the order of the skeleton, so that a parent is turned before its children.
fn aimed(skeleton: &Skeleton, pose: &[Transform], aims: &[Aim]) -> Result<Vec<Transform>, String> {
    let mut local = pose.to_vec();
    for aim in aims {
        let (bone, toward) = (index_of(skeleton, aim.bone)?, index_of(skeleton, aim.toward)?);
        let world = world_transforms(skeleton, &local);
        let turn = arc(sub(world[toward].position, world[bone].position), aim.direction);
        let turned = Transform { rotation: normalize(multiply(turn, world[bone].rotation)), ..world[bone] };
        local[bone] = to_local(skeleton, &world, bone, &turned);
    }
    Ok(local)
}

/// Positions and rotations of all bones in the world.
fn world_transforms(skeleton: &Skeleton, local: &[Transform]) -> Vec<Transform> {
    let mut world: Vec<Transform> = Vec::with_capacity(local.len());
    for (bone, transform) in skeleton.bones.iter().zip(local) {
        let parent = bone.parent.and_then(|parent| world.get(parent));
        world.push(parent.map_or(*transform, |parent| parent.then(transform)));
    }
    world
}

#[cfg(test)]
const IDENTITY: Quat = [0.0, 0.0, 0.0, 1.0];

/// The shortest rotation from the direction `from` to `to`.
fn arc(from: Vec3, to: Vec3) -> Quat {
    let (from, to) = (unit(from), unit(to));
    let dot = from[0] * to[0] + from[1] * to[1] + from[2] * to[2];
    if dot < -0.9999 {
        // Opposite: any axis across `from` does it.
        let axis = unit(if from[0].abs() < 0.9 { cross(from, [1.0, 0.0, 0.0]) } else { cross(from, [0.0, 1.0, 0.0]) });
        return [axis[0], axis[1], axis[2], 0.0];
    }
    let [x, y, z] = cross(from, to);
    normalize([x, y, z, 1.0 + dot])
}

fn unit(v: Vec3) -> Vec3 {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length < 1.0e-6 { [0.0, 0.0, 1.0] } else { v.map(|c| c / length) }
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross([ax, ay, az]: Vec3, [bx, by, bz]: Vec3) -> Vec3 {
    [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
}

fn multiply([ax, ay, az, aw]: Quat, [bx, by, bz, bw]: Quat) -> Quat {
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// Where the bones are at a frame, by name, from the actor. To check an animation.
#[must_use]
pub fn bone_positions<'a>(skeleton: &'a Skeleton, animation: &Animation, frame: usize) -> HashMap<&'a str, Vec3> {
    let local: Vec<Transform> = animation.frame(frame).copied().collect();
    let world = world_transforms(skeleton, &local);
    skeleton.bones.iter().zip(&world).map(|(bone, at)| (bone.name.as_str(), at.position)).collect()
}

#[cfg(test)]
mod tests {
    use rig::Bone;

    use super::*;

    /// A shoulder at the origin, and an arm along +X: the rest pose of a T-pose.
    fn arm() -> Skeleton {
        let bone = |name: &str, parent, x| Bone {
            name: name.into(),
            parent,
            rest: Transform { position: [x, 0.0, 0.0], ..Transform::IDENTITY },
        };
        Skeleton { bones: vec![bone("shoulder", None, 0.0), bone("hand", Some(0), 30.0)] }
    }

    #[test]
    fn the_arm_points_up_in_the_middle() {
        let skeleton = arm();
        let up = Aim { bone: "shoulder", toward: "hand", direction: [0.0, 0.0, 1.0] };
        let animation = make(&skeleton, &[], &[up], 2.0).unwrap();
        let at = bone_positions(&skeleton, &animation, animation.frame_count() / 2);
        let [x, y, z] = unit(sub(at[up.toward], at[up.bone]));
        assert!(x.abs() < 1.0e-4 && y.abs() < 1.0e-4 && (z - 1.0).abs() < 1.0e-4, "{x} {y} {z}");

        // It starts and ends at the rest pose.
        let first: Vec<_> = animation.frame(0).copied().collect();
        assert_eq!(first[0].rotation, IDENTITY);
        assert_eq!(animation.frame_count(), 61);
    }

    #[test]
    fn a_missing_bone_is_an_error() {
        let aim = Aim { bone: "tail", toward: "hand", direction: [0.0, 0.0, 1.0] };
        assert!(make(&arm(), &[], &[aim], 1.0).is_err());
    }
}
