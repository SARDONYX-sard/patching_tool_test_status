use rig::{Bone, Transform};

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
    let [x, y, z] = at[up.toward];
    assert!(x.abs() < 1.0e-4 && y.abs() < 1.0e-4 && (z - 30.0).abs() < 1.0e-4, "{x} {y} {z}");

    // It starts and ends at the rest pose.
    let first: Vec<_> = animation.frame(0).copied().collect();
    assert_eq!(first[0].rotation, Transform::IDENTITY.rotation);
    assert_eq!(animation.frame_count(), 61);
    assert!(animation.frame(60).eq(&first));
}

#[test]
fn a_missing_bone_is_an_error() {
    let aim = Aim { bone: "tail", toward: "hand", direction: [0.0, 0.0, 1.0] };
    assert!(make(&arm(), &[], &[aim], 1.0).is_err());
}

#[test]
fn second_actor_faces_the_first_and_has_its_own_tracks() {
    let skeleton = arm();
    let poses = [(0.0, Pose { place: None, aims: &[] })];
    let actor = Actor { skeleton: &skeleton, base: &[], poses: &poses, body: &[] };
    let (animation, paired) = make_paired(actor, actor, 1.0, 80.0).unwrap();
    let names: Vec<_> = paired.bones.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["PairedRoot", "2_", "2_shoulder", "2_hand", "NPC", "shoulder", "hand"]);
    let facing = animation.frame(0).nth(1).unwrap();
    assert_eq!(
        *facing,
        Transform { position: [0.0, 80.0, 0.0], rotation: [0.0, 0.0, 1.0, 0.0], ..Transform::IDENTITY }
    );
}

#[test]
fn no_pose_is_reported_before_interpolation() {
    assert!(make_moves(&arm(), &[], &[], 1.0).is_err());
}

#[test]
fn a_single_frame_uses_the_pose_at_zero() {
    let skeleton = arm();
    let pose = Pose { place: Some(("hand", [0.0, 0.0, 30.0])), aims: &[] };
    let clip = make_moves(&skeleton, &[], &[(0.0, pose)], 0.0).unwrap();
    assert_eq!(clip.frame_count(), 1);
    assert!((bone_positions(&skeleton, &clip, 0)["hand"][2] - 30.0).abs() < 1e-5);
}
