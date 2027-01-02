//! Rotations are unit quaternions `[x, y, z, w]`. A positive angle follows the right-hand rule.
use rig::{Quat, Vec3, normalize};

/// A rotation by θ about a unit axis n is `[n sin(θ/2), cos(θ/2)]`.
pub(super) fn about(axis: usize, degrees: f32) -> Quat {
    let (sin, cos) = (degrees.to_radians() / 2.0).sin_cos();
    let mut rotation = [0.0, 0.0, 0.0, cos];
    rotation[axis] = sin;
    rotation
}

/// Turn one direction onto another along the shortest arc.
/// For unit vectors, cross = n sin θ and dot = cos θ. The half-angle identities give
/// `[cross, 1 + dot] = 2 cos(θ/2) [n sin(θ/2), cos(θ/2)]`. Normalizing cancels the factor.
/// Near 180° the factor vanishes, so choose a perpendicular axis explicitly.
pub(super) fn arc(from: Vec3, to: Vec3) -> Quat {
    let (from, to) = (unit(from), unit(to));
    let dot = from[0] * to[0] + from[1] * to[1] + from[2] * to[2];
    if dot < -0.9999 {
        // Cross with X unless the bone is nearly parallel to X.
        let reference = if from[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let [x, y, z] = unit(cross(from, reference));
        return [x, y, z, 0.0];
    }
    let [x, y, z] = cross(from, to);
    normalize([x, y, z, 1.0 + dot])
}

/// A zero-length bone has no direction. Keep the historical +Z fallback.
fn unit(v: Vec3) -> Vec3 {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length < 1.0e-6 { [0.0, 0.0, 1.0] } else { v.map(|c| c / length) }
}

pub(super) fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross([ax, ay, az]: Vec3, [bx, by, bz]: Vec3) -> Vec3 {
    [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
}

/// Hamilton product. Applying b first and a second gives a * b.
/// Its vector part is aw·b + bw·a + a×b, and its scalar part is aw·bw − a·b.
pub(super) fn multiply([ax, ay, az, aw]: Quat, [bx, by, bz, bw]: Quat) -> Quat {
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

#[cfg(test)]
mod tests {
    use rig::Transform;

    use super::*;

    const RIGHT: Vec3 = [1.0, 0.0, 0.0];
    const UP: Vec3 = [0.0, 0.0, 1.0];

    fn rotated(q: Quat, point: Vec3) -> Vec3 {
        Transform { rotation: q, ..Transform::IDENTITY }
            .then(&Transform { position: point, ..Transform::IDENTITY })
            .position
    }

    #[test]
    fn lifting_the_arm_preserves_its_length() {
        let v = rotated(arc([30.0, 0.0, 0.0], UP), [30.0, 0.0, 0.0]);
        assert!(sub(v, [0.0, 0.0, 30.0]).iter().all(|x| x.abs() < 1e-5));
    }

    #[test]
    fn opposite_vectors_need_a_perpendicular_axis() {
        for v in [RIGHT, UP] {
            let opposite = v.map(|x| -x);
            assert!(sub(rotated(arc(v, opposite), v), opposite).iter().all(|x| x.abs() < 1e-5));
        }
    }

    #[test]
    fn turn_right_to_forward_then_lift() {
        let q = multiply(about(0, 90.0), about(2, 90.0));
        assert!(sub(rotated(q, RIGHT), UP).iter().all(|x| x.abs() < 1e-5));
    }
}
