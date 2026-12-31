//! Sample all bones of a frame together, then write each key into its final HKX track.
use rig::{Animation, Skeleton, Transform, lerp, nlerp};

use super::{
    Aim, Body, Pose,
    body::Grounding,
    pose::prepare,
    time::{Sample, frame_at, sample, time_of},
};

pub(super) struct Tracks {
    duration: f32,
    frames: usize,
    keys: Vec<Transform>,
}

impl Tracks {
    pub(super) fn new(duration: f32, bones: usize) -> Self {
        let frames = frame_at(duration).saturating_add(1);
        Self { duration, frames, keys: Vec::with_capacity(frames.saturating_mul(bones)) }
    }

    pub(super) fn constant(&mut self, transform: Transform) {
        self.keys.extend(std::iter::repeat_n(transform, self.frames));
    }

    pub(super) fn append(
        &mut self,
        skeleton: &Skeleton,
        base: &[Aim],
        poses: &[(f32, Pose<'_>)],
        body: Option<&[(f32, Body)]>,
    ) -> Result<(), String> {
        let poses = prepare(skeleton, base, poses)?;
        let mut local = vec![Transform::IDENTITY; skeleton.bones.len()];
        let mut ground = Grounding::default();
        let start = self.keys.len();
        self.keys.resize(start.saturating_add(local.len().saturating_mul(self.frames)), Transform::IDENTITY);
        let tracks = &mut self.keys[start..];
        for frame in 0..self.frames {
            let time = time_of(frame, self.frames, self.duration);
            let pose = sample(&poses, time).ok_or("an animation needs at least one pose")?;
            interpolate(&mut local, &pose);
            if let Some(moves) = body {
                ground.apply(skeleton, &mut local, moves, time);
            }
            write_frame(tracks, self.frames, frame, &local, body.is_some());
        }
        Ok(())
    }

    pub(super) fn finish(self) -> Result<Animation, String> {
        Animation::new(self.duration, self.frames, self.keys, Vec::new()).map_err(|err| err.to_string())
    }
}

fn interpolate(local: &mut [Transform], pose: &Sample<'_, Vec<Transform>>) {
    match *pose {
        Sample::Hold(from) => local.copy_from_slice(from),
        Sample::Between(from, to, weight) => {
            for ((key, a), b) in local.iter_mut().zip(from).zip(to) {
                // Positions follow a straight line. Normalize the blended quaternion to keep it a rotation.
                *key = Transform {
                    position: lerp(a.position, b.position, weight),
                    rotation: nlerp(a.rotation, b.rotation, weight),
                    ..*a
                };
            }
        }
    }
}

/// Each bone owns a contiguous track. A spin can cross the quaternion sign boundary.
/// q and −q describe the same rotation, so use the sign closest to the preceding key.
fn write_frame(keys: &mut [Transform], frames: usize, frame: usize, local: &[Transform], continuous: bool) {
    for (track, mut key) in keys.chunks_exact_mut(frames).zip(local.iter().copied()) {
        if continuous && track[..frame].last().is_some_and(|prev| rig::dot(key.rotation, prev.rotation) < 0.0) {
            key.rotation = key.rotation.map(|v| -v);
        }
        track[frame] = key;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_changes_do_not_break_a_track() {
        let mut keys = [Transform::IDENTITY; 2];
        let negative = Transform { rotation: [0.0, 0.0, 0.0, -1.0], ..Transform::IDENTITY };
        write_frame(&mut keys, 2, 1, &[negative], true);
        assert_eq!(keys[1], Transform::IDENTITY);
    }
}
