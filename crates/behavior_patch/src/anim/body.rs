//! Rotate the whole actor about its feet while keeping the scene root fixed.
use rig::{Skeleton, Transform};

use super::{
    pose::{to_local, update_world},
    rotation::{about, multiply},
    time::{Sample, sample},
};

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
        // Apply roll, then lean, then turn. Negative X rotation takes +Z toward +Y (forward).
        let rotation = multiply(about(2, self.turn), multiply(about(0, -self.lean), about(1, self.roll)));
        Transform { position: [0.0, self.forward, 0.0], rotation, ..Transform::IDENTITY }
    }
}

/// Interpolate angles before converting to quaternions. A 360° turn ends at the starting
/// orientation, so interpolating only the endpoint orientations would lose the entire spin.
fn body_at(moves: &[(f32, Body)], time: f32) -> Body {
    match sample(moves, time) {
        None => Body::default(),
        Some(Sample::Hold(body)) => *body,
        Some(Sample::Between(from, to, part)) => from.between(*to, part),
    }
}

/// Scratch space for the original pose and a trial rotation, reused across frames.
#[derive(Default)]
pub(super) struct Grounding {
    original: Vec<Transform>,
    trial: Vec<Transform>,
}

impl Grounding {
    pub(super) fn apply(&mut self, skeleton: &Skeleton, local: &mut [Transform], moves: &[(f32, Body)], time: f32) {
        let mut body = body_at(moves, time).transform();
        update_world(skeleton, local.iter(), &mut self.original);
        move_children(skeleton, local, &self.original, &body);
        update_world(skeleton, local.iter(), &mut self.trial);
        // If the lowest bone went from z=0 to z=-20, lift the entire actor by 20.
        body.position[2] += lowest(skeleton, &self.original) - lowest(skeleton, &self.trial);
        move_children(skeleton, local, &self.original, &body);
    }
}

fn lowest(skeleton: &Skeleton, world: &[Transform]) -> f32 {
    skeleton
        .bones
        .iter()
        .zip(world)
        .filter(|(bone, _)| bone.parent.is_some())
        .map(|(_, t)| t.position[2])
        .fold(f32::INFINITY, f32::min)
}

/// The game reads the root for placement. Moving only its direct children carries
/// their descendants along once. Always start from the original pose, even on the second pass.
fn move_children(skeleton: &Skeleton, local: &mut [Transform], world: &[Transform], body: &Transform) {
    for (i, bone) in skeleton.bones.iter().enumerate() {
        if bone.parent.is_some_and(|p| skeleton.bones[p].parent.is_none()) {
            local[i] = to_local(skeleton, world, i, &body.then(&world[i]));
        }
    }
}

#[cfg(test)]
mod tests {
    use rig::Bone;

    use super::*;

    #[test]
    fn halfway_through_a_full_turn_faces_backwards() {
        let moves = [(0.0, Body::default()), (2.0, Body { turn: 360.0, ..Body::default() })];
        let facing = body_at(&moves, 1.0).transform();
        assert!((facing.rotation[2] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn falling_keeps_the_root_and_the_lowest_height() {
        let bone = |parent| Bone { name: String::new(), parent, rest: Transform::IDENTITY };
        let skeleton = Skeleton { bones: vec![bone(None), bone(Some(0)), bone(Some(1))] };
        let mut local = [Transform::IDENTITY; 3];
        local[1].position[2] = 2.0;
        local[2].position[2] = 5.0;
        let mut ground = Grounding::default();
        ground.apply(&skeleton, &mut local, &[(0.0, Body { roll: 180.0, ..Body::default() })], 0.0);
        assert_eq!(local[0], Transform::IDENTITY);
        let tip = local[1].then(&local[2]);
        assert!((tip.position[2] - 2.0).abs() < 1e-5);
        assert!((local[1].position[2] - 7.0).abs() < 1e-5);
    }
}
