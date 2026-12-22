use super::*;
use crate::ytree_engine::{
    AnimTrack, FLAG_POS, FLAG_ROT, LOOP_HOLD_LAST, LOOP_ONCE, LOOP_REPEAT, NamedLookup,
    classify_bone, decode_ytree,
};
use std::f32::consts::FRAC_PI_2;

fn bone(name: &str, parent: Option<usize>, pos: V) -> TreeBone {
    TreeBone {
        name: name.into(),
        parent,
        pivot: pos.to_array(),
        rest_rotation: [0.; 3],
        role: classify_bone(name),
        is_core_root: false,
        is_gui_prop: false,
        is_locator: name.ends_with("locator"),
        depth: 0,
        subtree_end: 1,
        quads: vec![],
    }
}
fn joint(name: &str, parent: Option<usize>, p: V) -> Joint {
    Joint {
        name: name.into(),
        parent,
        pivot: p.into(),
    }
}
fn model(bones: Vec<TreeBone>) -> YTreeModel {
    YTreeModel {
        sprite: "",
        scale: 1.,
        bones,
        slots: std::array::from_fn(|_| None),
        named: vec![],
        lookup: NamedLookup::default(),
    }
}
fn close(a: V, b: V) {
    assert!(a.abs_diff_eq(b, 1e-5), "{a} != {b}");
}

#[test]
fn pivot_and_child() {
    let m = around(V::X, rotation([FRAC_PI_2, 0., 0.]), V::ZERO);
    let child = m * around(V::X + V::Z, rotation([0.; 3]), V::ZERO);
    close(m.transform_point3(V::X), V::X);
    close(child.transform_point3(V::X + V::Z), V::X + V::Y);
}

#[test]
fn independent_spine_chest_neck_and_hips_including_legacy_rig() {
    let src = model(vec![
        bone("root", None, V::ZERO),
        bone("allbody", Some(0), V::Y * 2.),
        bone("upbody", Some(1), V::Y * 2.),
        bone("upperbody", Some(2), V::Y * 3.),
        bone("allhead", Some(3), V::Y * 4.),
        bone("head", Some(4), V::Y * 4.),
        bone("downbody", Some(1), V::Y * 2.),
        bone("rightleg", Some(6), V::Y * 2.),
    ]);
    let js = [
        joint("Root", None, V::ZERO),
        joint("Body", Some(0), V::Z * 1.5),
        joint("Head", Some(1), V::Z * 2.),
        joint("RightLeg", Some(0), V::Z),
    ];
    let mut b = Binding::new(&src, &js);
    b.scratch.attrs[1].pos = [2., 4., 6.];
    b.scratch.attrs[2].rot[0] = FRAC_PI_2;
    b.scratch.attrs[3].rot[0] = -FRAC_PI_2;
    b.scratch.attrs[4].rot[1] = FRAC_PI_2;
    b.scratch.attrs[6].rot[0] = FRAC_PI_2;
    let mut pose = [Transform::IDENTITY; 4];
    assert!(b.solve(&src, &js, &mut pose));
    let shift = V::new(-1., 3., 2.);
    close(pose[0].transform_point3(V::ZERO), V::ZERO);
    close(
        pose[1].transform_point3(V::Z * 2.),
        shift + V::new(0., 0.5, 1.5),
    );
    close(
        pose[2].transform_point3(V::Z * 2. + V::X),
        shift + V::new(0., -0.5, 1.5),
    );
    close(
        pose[3].transform_point3(V::ZERO),
        shift + V::new(0., -1., 1.),
    );
}

#[test]
fn bind_cancels_at_rest_and_child_offset_uses_parent_rest_axes() {
    let mut src = model(vec![
        bone("rightarm", None, V::ZERO),
        bone("rightforearm", Some(0), V::Y),
    ]);
    src.bones[0].rest_rotation[2] = FRAC_PI_2;
    src.bones[1].rest_rotation = [0.1, -0.2, 0.3];
    let js = [
        joint("RightArm", None, V::ZERO),
        joint("RightForeArm", Some(0), V::Z),
    ];
    let mut b = Binding::new(&src, &js);
    let mut out = [Transform::IDENTITY; 2];
    assert!(b.solve(&src, &js, &mut out));
    close(out[1].transform_point3(V::ONE), V::ONE);
    b.scratch.attrs[1].pos = [0., 1., 0.];
    assert!(b.solve(&src, &js, &mut out));
    close(out[1].transform_point3(V::ONE), V::ONE - V::X);
    b.scratch.attrs[0].scale = [1.5, 1., 1.];
    assert!(b.solve(&src, &js, &mut out));
    close(out[0].transform_vector3(V::Z), V::Z * 1.5);
    b.scratch.attrs[1].pos[1] = f32::NAN;
    assert!(!b.solve(&src, &js, &mut out));
}

#[test]
fn wrists_ankles_eyelids_and_socket_are_independent() {
    let src = model(vec![
        bone("righthand", None, V::ZERO),
        bone("righthandlocator", Some(0), V::ZERO),
        bone("rightfoot", None, V::ZERO),
        bone("eye_upper_right", None, V::ZERO),
        bone("eye_lower_right", None, V::ZERO),
        bone("eye_upper_left", None, V::ZERO),
    ]);
    let js = [
        joint("RightHand", None, V::ZERO),
        joint("RightHandLocator", Some(0), V::ZERO),
        joint("RightFoot", None, V::ZERO),
        joint("RightBlink", None, V::Z),
        joint("LeftBlink", None, V::Z),
    ];
    let mut b = Binding::new(&src, &js);
    b.scratch.attrs[0].rot[0] = FRAC_PI_2;
    b.scratch.attrs[1].pos[1] = 1.;
    b.scratch.attrs[1].scale = [0.; 3];
    b.scratch.attrs[2].rot[0] = -FRAC_PI_2;
    b.scratch.attrs[3].pos[1] = -0.88;
    b.scratch.attrs[4].pos[1] = 0.35;
    let mut out = [Transform::IDENTITY; 5];
    assert!(b.solve(&src, &js, &mut out));
    close(out[0].transform_point3(V::Z), V::Y);
    close(out[1].transform_point3(V::Z), 2. * V::Y);
    assert!(b.hidden(1) && !b.hidden(0));
    close(out[2].transform_point3(V::Z), -V::Y);
    close(out[3].transform_point3(2. * V::Z), 1.06 * V::Z);
    close(out[4].transform_point3(2. * V::Z), 2. * V::Z);
}

#[test]
fn sampling_respects_time_and_rejects_unbound_and_empty_tracks() {
    let mut m = model(vec![
        bone("root", None, V::ZERO),
        bone("prop", Some(0), V::ZERO),
    ]);
    let js = [joint("Root", None, V::ZERO)];
    for (i, mode) in [LOOP_ONCE, LOOP_HOLD_LAST, LOOP_REPEAT, LOOP_REPEAT]
        .into_iter()
        .enumerate()
    {
        let track = AnimTrack {
            bone_index: usize::from(i == 3),
            flags: FLAG_POS | FLAG_ROT,
            rot: vec![[0.; 3]; 2],
            pos: vec![[0.; 3], [2., 0., 0.]],
            scale: vec![],
        };
        let slot = AnimSlot {
            loop_mode: mode,
            length: 1.,
            frame_count: 2,
            has_rot_motion: false,
            tracks: vec![track],
        };
        m.named.push((format!("clip{i}"), slot));
    }
    let mut b = Binding::new(&m, &js);
    for (i, x) in [2., 2., 0.5].into_iter().enumerate() {
        b.named(&m, i, 1.25).unwrap();
        close(b.scratch.attrs[0].pos.into(), x * V::X);
        b.named(&m, i, 0.).unwrap();
        close(b.scratch.attrs[0].pos.into(), V::ZERO);
    }
    assert!(b.named(&m, 3, 0.5).is_none());
    assert!(b.named(&m, 4, 0.5).is_none());
    assert_eq!(b.clips[0].bound, 1);
    assert_eq!(b.clips[3].bound, 0);
}

#[test]
fn invalid_ytree_parent_is_rejected_before_binding() {
    let mut bytes = b"YTR1".to_vec();
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(1f32.to_le_bytes());
    bytes.extend(b"\x04Root");
    let pos = bytes.len();
    bytes.extend((-1i16).to_le_bytes());
    bytes.extend(0u16.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend([0u8; 28]);
    assert!(decode_ytree("test-fixture", "", &bytes).is_some());
    bytes[pos..pos + 2].copy_from_slice(&0i16.to_le_bytes());
    assert!(decode_ytree("test-fixture", "", &bytes).is_none());
}

#[test]
fn pupils_and_mouth_follow_the_head_not_source_prop_offsets() {
    let src = model(vec![
        bone("head", None, V::ZERO),
        bone("pupil_right", Some(0), V::ZERO),
        bone("mouth_open", Some(0), V::ZERO),
        bone("righteyelid", Some(0), V::ZERO),
    ]);
    let js = [
        joint("Head", None, V::ZERO),
        joint("RightBlink", Some(0), V::ZERO),
        joint("RightPupil", Some(1), V::ZERO),
        joint("MouthOpen", Some(0), V::ZERO),
    ];
    let mut b = Binding::new(&src, &js);
    b.scratch.attrs[0].pos[1] = 3.;
    b.scratch.attrs[1].pos[0] = 0.2;
    b.scratch.attrs[2].pos[2] = -1.;
    b.scratch.attrs[3].scale[1] = 0.;
    let mut out = [Transform::IDENTITY; 4];
    assert!(b.solve(&src, &js, &mut out));
    assert!(out[2].translation.x < 0.);
    assert!(out[2].transform_vector3(V::Z).length() < 0.1);
    close(out[3].transform_point3(V::ZERO), V::new(0., -0.175, 3.));
}

#[test]
fn global_space_matches_independent_source_fk_on_equal_rigs() {
    let mut src = model(vec![
        bone("rightarm", None, V::new(-2., 4., 0.)),
        bone("rightforearm", Some(0), V::new(-2., 2., 0.)),
    ]);
    src.bones[0].rest_rotation = [0.1, 0.2, -0.26];
    src.bones[1].rest_rotation = [0.2, 0.1, -0.13];
    let mut rest = Transform::IDENTITY;
    let mut js = vec![];
    for (i, name) in ["RightArm", "RightForeArm"].into_iter().enumerate() {
        let p = axes(src.bones[i].pivot);
        js.push(joint(name, src.bones[i].parent, rest.transform_point3(p)));
        rest *= around(p, rotation(src.bones[i].rest_rotation), V::ZERO);
    }
    let mut b = Binding::new(&src, &js);
    for (i, attr) in b.scratch.attrs.iter_mut().enumerate() {
        attr.rot = [0.71, -0.5, i as f32 + 0.1];
        attr.pos = [0.15, 0.05, -0.1];
    }
    let mut posed = Transform::IDENTITY;
    for (bone, a) in src.bones.iter().zip(&b.scratch.attrs) {
        let [x, y, z] = a.pos;
        let e = V::from(bone.rest_rotation) + V::from(a.rot);
        let r =
            Mat3::from_rotation_y(-e.z) * Mat3::from_rotation_z(-e.y) * Mat3::from_rotation_x(-e.x);
        let p = axes(bone.pivot);
        posed = posed
            * Transform::from_translation(p + V::new(-x, z, y))
            * Transform::from_mat3(r)
            * Transform::from_translation(-p);
    }
    let mut skin = [Transform::IDENTITY; 2];
    assert!(b.solve(&src, &js, &mut skin));
    let wrist = V::new(-2., 0.5, 0.3);
    close(
        skin[1].transform_point3(rest.transform_point3(wrist)),
        posed.transform_point3(wrist),
    );
}

fn two_frames(angle: f32) -> AnimSlot {
    AnimSlot {
        loop_mode: LOOP_REPEAT,
        length: 1.,
        frame_count: 2,
        has_rot_motion: true,
        tracks: vec![AnimTrack {
            bone_index: 0,
            flags: FLAG_ROT,
            rot: vec![[0.; 3], [angle, 0., 0.]],
            pos: vec![],
            scale: vec![],
        }],
    }
}

#[test]
fn fly_alias_never_becomes_swim_and_both_loops_bind() {
    let mut src = model(vec![
        bone("root", None, V::ZERO),
        bone("allbody", Some(0), V::Y),
        bone("head", Some(1), 2. * V::Y),
        bone("leftarm", Some(1), V::new(0.3, 1.8, 0.)),
        bone("rightarm", Some(1), V::new(-0.3, 1.8, 0.)),
        bone("leftleg", Some(1), V::new(0.2, 1., 0.)),
        bone("rightleg", Some(1), V::new(-0.2, 1., 0.)),
    ]);
    let joints: Vec<_> = src
        .bones
        .iter()
        .map(|b| joint(&b.name, b.parent, axes(b.pivot)))
        .collect();
    src.named.push(("fly".into(), two_frames(0.22)));
    src.slots[crate::ytree_engine::SLOT_SWIM] = Some(two_frames(0.22));
    src.prepare_water();
    assert_eq!(src.animation_names(), ["fly"]);
    assert_eq!(src.playable_names(), ["fly", "swim", "swim_stand"]);
    assert_eq!(src.find_animation("1"), Some((0, "fly")));
    let mut b = Binding::new(&src, &joints);
    for (name, duration) in [("swim", 1.2), ("swim_stand", 1.6)] {
        let (i, found) = src.find_animation(name).unwrap();
        assert_eq!(found, name);
        assert!(src.is_water_fallback(i));
        assert_eq!(b.clips[i].bound, 6);
        let mut pose = vec![Transform::IDENTITY; joints.len()];
        let mut sample = |t: f32| {
            b.named(&src, i, t).unwrap();
            assert!(b.solve(&src, &joints, &mut pose));
            pose.clone()
        };
        let first = sample(0.);
        let middle = sample(duration * 0.25);
        let end = sample(duration);
        assert_eq!(first, end);
        let torso = first[0].transform_vector3(V::Z);
        if name == "swim" {
            assert!(torso.y < -0.9)
        } else {
            assert!(torso.z > 0.9)
        }
        for j in 3..7 {
            assert!(!first[j].matrix3.abs_diff_eq(middle[j].matrix3, 0.01));
        }
    }
}

#[test]
fn authored_water_takes_precedence_and_missing_limbs_are_not_fabricated() {
    use crate::ytree_engine::SLOT_SWIM;
    let mut src = model(vec![bone("root", None, V::ZERO)]);
    src.named.push(("Swim".into(), two_frames(0.35)));
    src.named.push(("swim_stand".into(), two_frames(0.05)));
    src.slots[SLOT_SWIM] = Some(two_frames(1.));
    src.prepare_water();
    assert_eq!(src.playable_names(), src.animation_names());
    assert_eq!(src.find_animation("swim"), Some((0, "Swim")));
    assert!(!src.is_water_fallback(0));
    assert_eq!(src.named[0].1.tracks[0].rot[1][0], 0.35);
    let mut legacy = model(vec![bone("root", None, V::ZERO)]);
    legacy.slots[SLOT_SWIM] = Some(two_frames(0.9));
    legacy.prepare_water();
    assert_eq!(legacy.playable_names(), ["swim"]);
    assert!(!legacy.is_water_fallback(0));
    assert_eq!(legacy.named[0].1.tracks[0].rot[1][0], 0.9);
    let mut missing = model(vec![bone("root", None, V::ZERO)]);
    missing.prepare_water();
    assert!(missing.playable_names().is_empty());
}
