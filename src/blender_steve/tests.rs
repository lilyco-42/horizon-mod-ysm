use super::*;
use glam::Vec3;
use mod_api::MobRender;

fn live(st: &PlayerAnimState) -> Live<'_> {
    Live {
        frame: PlayerFrame {
            player: &MobRender {
                id: 0,
                kind: "minecraft:player",
                custom_name: None,
                baby: false,
                partial: 0.,
                age: 0.,
                body_yaw: 0.,
                head_yaw: 0.,
                pitch: 0.,
                walk_position: 0.,
                walk_speed: 0.,
                hurt_time: 0,
                death_time: 0,
                on_ground: true,
            },
            st,
            items: [None, None],
            gesture: 0,
        },
        source: None,
        named: None,
        stacks: [None, None],
    }
}

fn fixture() -> serde_json::Value {
    serde_json::json!({"vertices":[[0,0,0,[["B",1]]],[1,0,0,[["B",1]]],[0,0,1,[["B",1]]]],
        "bones":[["B","",[0,0,0]]],"triangles":[[0,1,2,0]],
        "clips":{"walk":{"fps":1,"frames":[[[1,0,0,0,0,1,0,0,0,0,1,0]],[[1,0,0,2,0,1,0,0,0,0,1,0]]]}}})
}

#[test]
fn interpolation_and_bad_index() {
    let mut v = fixture();
    let mut a = Avatar::parse(v.to_string().as_bytes()).unwrap();
    let walk = PlayerAnimState {
        moving: true,
        ..Default::default()
    };
    a.sample(live(&walk), 0., 1.);
    a.sample(live(&walk), 0.5, 1.);
    assert_eq!(a.skin.points[2], [1.8, 1.8, 0.]);
    a.sample(live(&PlayerAnimState::default()), 1., 1.);
    assert_eq!(a.skin.points[0], [0.; 3]);
    v["triangles"][0][0] = 3.into();
    assert!(Avatar::parse(v.to_string().as_bytes()).is_none());
}

#[test]
fn import_checks_hierarchy_and_preserves_skin_indices() {
    let mut v = fixture();
    v["bones"] = serde_json::json!([["B", "A", [0, 0, 0]], ["A", "", [0, 0, 1]]]);
    for i in 0..2 {
        v["clips"]["walk"]["frames"][i]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!([1, 0, 0, 9, 0, 1, 0, 0, 0, 0, 1, 0]));
    }
    let mut a = Avatar::parse(v.to_string().as_bytes()).unwrap();
    assert_eq!(a.asset.joints[1].parent, Some(0));
    let walk = PlayerAnimState {
        moving: true,
        ..Default::default()
    };
    a.sample(live(&walk), 0., 1.);
    a.sample(live(&walk), 0.5, 1.);
    assert_eq!(a.skin.points[2], [1.8, 1.8, 0.]);
    for parent in ["B", "A", "missing"] {
        v["bones"][1][1] = parent.into();
        assert!(Avatar::parse(v.to_string().as_bytes()).is_none());
    }
    for (path, bad) in [
        ("/vertices/0/3/0/1", (-1).into()),
        ("/clips/walk/fps", 0.into()),
        ("/bones/0/0", "".into()),
        ("/clips/walk/frames/1/0/0", 100001.into()),
    ] {
        let mut broken = fixture();
        *broken.pointer_mut(path).unwrap() = bad;
        assert!(
            Avatar::parse(broken.to_string().as_bytes()).is_none(),
            "{path}"
        );
    }
}

struct Sink(usize, bool);
impl BlockEntityDrawContext for Sink {
    fn animation_time(&self) -> f64 {
        10.
    }
    fn quad(&mut self, _: &str, q: [[f32; 3]; 4], _: [f32; 4], _: u32) -> bool {
        assert_eq!(q[2], q[3]);
        self.0 += 1;
        self.1
    }
}

fn demo_asset() -> Avatar {
    Avatar::parse(&std::fs::read(std::env::var("BLENDER_DEMO").unwrap()).unwrap()).unwrap()
}

#[test]
#[ignore = "requires BLENDER_DEMO exported with --demo"]
fn demo() {
    let mut a = demo_asset();
    for key in [
        "idle",
        "walk",
        "run",
        "ride",
        "climb",
        "sneak",
        "sleep",
        "fly",
        "swim",
        "jump",
        "swing_mainhand",
        "swing_offhand",
    ] {
        let clip = &a.asset.clips[key];
        let n = clip.frames.len();
        let fps = f64::from(clip.fps);
        let st = PlayerAnimState::default();
        a.play.native = Some(key.into());
        a.sample(live(&st), 0., 1.);
        let first = a.skin.points.clone();
        let mut changed = false;
        for i in 1..n {
            a.sample(live(&st), i as f64 / fps, 1.);
            assert!(
                a.skin
                    .points
                    .iter()
                    .flatten()
                    .all(|x| x.is_finite() && x.abs() < 10.)
            );
            changed |= first != a.skin.points;
        }
        assert!(changed, "static {key}");
    }
    a.play = Playback::default();
    let count = a.asset.mesh.faces.len();
    *ACTIVE.lock().unwrap() = Some(a);
    let mut sink = Sink(0, true);
    let st = PlayerAnimState {
        moving: true,
        sprinting: true,
        ..Default::default()
    };
    assert!(draw(&mut sink, live(&st), 1.));
    assert_eq!(sink.0, count);
    assert_eq!(ACTIVE.lock().unwrap().as_ref().unwrap().play.current, "run");
    sink.1 = false;
    assert!(!draw(&mut sink, live(&st), 1.));
    assert_eq!(sink.0, count + 1);
    command("off").unwrap();
    assert!(!draw(&mut sink, live(&st), 1.));
}

#[test]
#[ignore = "requires AVATAR_QA, refit V3 BLENDER_DEMO and local YTR1/YAN2 pairs"]
fn local_motion_audit() {
    let folder = std::path::PathBuf::from(std::env::var("AVATAR_QA").unwrap());
    let mut a = demo_asset();
    let targets = &a.asset.joints;
    let index = |name: &str| targets.iter().position(|j| j.name == name).unwrap();
    for i in 0..targets.len() {
        if targets[i].name.ends_with("Locator")
            || ["Root", "Pelvis"].contains(&targets[i].name.as_str())
        {
            continue;
        }
        assert!(
            a.asset
                .mesh
                .vertices
                .iter()
                .any(|v| v.1.iter().any(|&(id, w)| id == i && w > 0.)),
            "no skin: {}",
            targets[i].name
        );
    }
    let models = ytree_engine::get_ytree_models(&MODEL_SPECS);
    let mut report = String::from("source\tname\tbound\tactive\tpose_changed\n");
    for ((slug, _), m) in MODEL_SPECS.iter().zip(models) {
        let src = m.as_ref().unwrap_or_else(|| panic!("missing {slug}"));
        let mut b = Binding::new(src, targets);
        let mut pose = vec![Affine3A::IDENTITY; targets.len()];
        for (i, name) in src.animation_names().iter().enumerate() {
            let c = b.clips[i];
            let mut changed = false;
            if c.bound > 0 {
                for t in [0., 0.12, 0.35, 0.6, 1., 1.39, 2.2, 3.4, 5.] {
                    b.named(src, i, t).unwrap();
                    assert!(b.solve(src, targets, &mut pose), "{slug}:{name}:{t}");
                    changed |= pose
                        .iter()
                        .any(|m| !m.abs_diff_eq(Affine3A::IDENTITY, 1e-4));
                }
            }
            report.push_str(&format!(
                "{slug}\t{name}\t{}\t{}\t{changed}\n",
                c.bound, c.active
            ));
        }
    }
    std::fs::write(folder.join("audit.tsv"), report).unwrap();
    let src = models[9].as_ref().unwrap();
    assert_eq!(src.animation_names().len(), 89);
    let mut b = Binding::new(src, targets);
    for (key, n) in [
        ("extra0", 4),
        ("extra1", 18),
        ("extra2", 20),
        ("extra3", 13),
        ("idle", 4),
    ] {
        let i = src.find_animation(key).unwrap().0;
        assert_eq!(b.clips[i].bound, n, "{key}");
        assert_eq!(b.clips[i].active, n, "{key}");
    }
    let i = src.find_animation("extra2").unwrap().0;
    b.named(src, i, 1.375).unwrap();
    assert!(b.solve(src, targets, &mut a.skin.pose));
    let p = &a.skin.pose;
    let waist = p[index("Waist")].translation;
    assert!((waist.z + 1.25 * 7.02 / 22.).abs() < 0.0001);
    for (name, parent) in [
        ("Body", "Spine"),
        ("RightHand", "RightForeArm"),
        ("LeftHand", "LeftForeArm"),
        ("RightFoot", "RightLowerLeg"),
        ("LeftFoot", "LeftLowerLeg"),
    ] {
        assert!(
            !p[index(name)]
                .matrix3
                .abs_diff_eq(p[index(parent)].matrix3, 0.001),
            "{name}"
        );
    }
    assert!(p[index("LeftBlink")].transform_vector3(Vec3::Z).length() < 0.1);
    let end = a.skin.pose.clone();
    b.named(src, i, 4.4).unwrap();
    assert!(b.solve(src, targets, &mut a.skin.pose));
    assert_eq!(a.skin.pose, end);
    b.named(src, i, 0.).unwrap();
    assert!(b.solve(src, targets, &mut a.skin.pose));
    assert_ne!(a.skin.pose, end);
    let id = src.find_animation("idle").unwrap().0;
    let mut blink = false;
    for t in 0..=96 {
        b.named(src, id, t as f32 / 24.).unwrap();
        assert!(b.solve(src, targets, &mut a.skin.pose));
        blink |= a.skin.pose[index("RightBlink")]
            .transform_vector3(Vec3::Z)
            .length()
            < 0.25;
    }
    assert!(blink);
}

#[test]
#[ignore = "requires AVATAR_QA, refit V3 BLENDER_DEMO and local YTR1/YAN2 pairs"]
fn real_skin_poses() {
    let dir = std::path::PathBuf::from(std::env::var("AVATAR_QA").unwrap());
    let mut a = demo_asset();
    let models = ytree_engine::get_ytree_models(&MODEL_SPECS);
    let src = models[9].as_ref().unwrap();
    let mut b = Binding::new(src, &a.asset.joints);
    let mut report =
        String::from("clip\tframes\tbound\tactive\tmin_y\tmax_floor\tmax_delta\tmax_from_rest\n");
    a.skin.deform(&a.asset, 1.);
    let neutral = a.skin.points.clone();
    for (i, name) in src.animation_names().iter().enumerate() {
        let (duration, frames) = src.clip_info(i);
        let mut first = None;
        let mut max_delta = 0f32;
        let mut max_from_rest = 0f32;
        let (mut min_y, mut max_floor) = (f32::INFINITY, f32::NEG_INFINITY);
        for k in 0..frames {
            let t = duration * k as f32 / (frames - 1).max(1) as f32;
            b.reference_sample(src, i, t);
            assert!(
                b.solve(src, &a.asset.joints, &mut a.skin.pose),
                "invalid pose at {name}/{k}"
            );
            a.skin.deform(&a.asset, 1.);
            a.skin.contact(name, 1.);
            let mut floor = f32::INFINITY;
            let rest = first.get_or_insert_with(|| a.skin.points.clone());
            for ((v, u), base) in a.skin.points.iter().zip(rest).zip(&neutral) {
                max_from_rest = max_from_rest.max(Vec3::from(*v).distance(Vec3::from(*base)));
                assert!(
                    v.iter().all(|x| x.is_finite() && x.abs() < 10.),
                    "out of bounds at {name}/{k}"
                );
                max_delta = max_delta.max(Vec3::from(*v).distance(Vec3::from(*u)));
                floor = floor.min(v[1]);
            }
            min_y = min_y.min(floor);
            max_floor = max_floor.max(floor);
        }
        let c = b.clips[i];
        if matches!(*name, "walk" | "run" | "extra1" | "extra2" | "extra3") {
            assert!(min_y > -0.0001, "floor {name}: {min_y}");
        }
        if *name == "run" {
            assert!(max_floor > 0.07, "lost flight phase");
        }
        if matches!(
            *name,
            "walk" | "run" | "idle" | "extra0" | "extra1" | "extra2" | "extra3"
        ) {
            assert!(max_delta > 0.005, "static skin: {name}");
        }
        report.push_str(&format!("{name}\t{frames}\t{}\t{}\t{min_y:.5}\t{max_floor:.5}\t{max_delta:.5}\t{max_from_rest:.5}\n",c.bound,c.active));
    }
    std::fs::write(dir.join("skin.tsv"), report).unwrap();
}

#[test]
fn grounding_keeps_airtime_and_does_not_move_flying_poses() {
    let mut a = Avatar::parse(fixture().to_string().as_bytes()).unwrap();
    for (y, key, expected) in [
        (-0.03, "walk", 0.),
        (0.01, "walk", 0.),
        (-0.03, "run", 0.),
        (0.14, "run", 0.14),
        (0.14, "jump", 0.14),
        (-0.2, "fly", -0.2),
    ] {
        a.skin.points.fill([0., y, 0.]);
        a.skin.contact(key, 1.);
        assert!((a.skin.points[0][1] - expected).abs() < 1e-6);
    }
}

#[test]
fn a_native_override_is_cleared_by_the_same_stop_used_for_the_panel() {
    let mut slot = ACTIVE.lock().unwrap();
    *slot = Some(Avatar::parse(fixture().to_string().as_bytes()).unwrap());
    drop(slot);
    command("play walk").unwrap();
    assert!(native_selected());
    assert!(command("play missing").is_err());
    assert!(native_selected());
    resume(0);
    assert!(!native_selected());
    assert_eq!(NAMED_ANIM_IDX.load(Relaxed), u32::MAX);
    command("off").unwrap();
}

#[test]
#[ignore = "requires the local YAN2 pairs and the 31-joint Blender avatar"]
fn water_poses_on_local_rigs() {
    let models = ytree_engine::get_ytree_models(&MODEL_SPECS);
    let mut a = demo_asset();
    let targets = &a.asset.joints;
    let joint = |name: &str| targets.iter().position(|j| j.name == name).unwrap();
    let mut report = String::from(
        "model\taction\tframes\tbound\tactive\tmin_hand_motion\tmin_kick\tmin_forward\tmin_vertical\n",
    );
    for ((slug, _), src) in MODEL_SPECS.iter().zip(models) {
        let src = src.as_ref().unwrap();
        let mut b = Binding::new(src, targets);
        for key in ["swim", "swim_stand"] {
            let (i, found) = src
                .find_animation(key)
                .unwrap_or_else(|| panic!("{slug} lacks {key}"));
            assert_eq!(key, found);
            let (length, frames) = src.clip_info(i);
            let cov = b.clips[i];
            assert!(cov.bound >= 6 && length > 0. && frames > 2);
            let mut reference = None;
            let mut min_forward = f32::MAX;
            let mut min_vertical = f32::MAX;
            let mut travel = [0f32; 4];
            for k in 0..frames {
                b.reference_sample(src, i, k as f32 * length / (frames - 1) as f32);
                assert!(b.solve(src, targets, &mut a.skin.pose));
                if src.is_water_fallback(i) {
                    // Check the authored motion *before* the optional ground
                    // correction. It must not hide a clipped hand or hair tip.
                    a.skin.deform(&a.asset, 1.);
                    assert!(
                        a.skin.points.iter().all(|v| v[1] >= -1e-4),
                        "{slug}/{key} frame {k} dips below the floor"
                    );
                }
                let at = |n: &str| {
                    let j = joint(n);
                    a.skin.pose[j].transform_point3(targets[j].pivot.into()) * a.asset.mesh.scale
                };
                let spine = at("Head") - at("Waist");
                min_forward = min_forward.min(-spine.y);
                min_vertical = min_vertical.min(spine.z);
                let sample = ["LeftHand", "RightHand", "LeftFoot", "RightFoot"].map(at);
                let first = reference.get_or_insert(sample);
                for n in 0..4 {
                    travel[n] = travel[n].max(sample[n].distance(first[n]));
                }
            }
            let hand = travel[0].min(travel[1]);
            let foot = travel[2].min(travel[3]);
            report.push_str(&format!("{slug}\t{key}\t{frames}\t{}\t{}\t{hand:.4}\t{foot:.4}\t{min_forward:.4}\t{min_vertical:.4}\n",cov.bound,cov.active));
            assert!(
                hand > 0.025 && foot > 0.02,
                "no bilateral stroke {slug}/{key}: {travel:?}"
            );
            if key == "swim" {
                assert!(min_forward > 0.32, "not swimming {slug}: {min_forward}");
            } else {
                assert!(min_vertical > 0.38, "not treading {slug}: {min_vertical}");
            }
        }
    }
    let dir = std::path::PathBuf::from(std::env::var("AVATAR_QA").unwrap());
    std::fs::write(dir.join("water.tsv"), report).unwrap();
}

#[test]
fn native_turns_keep_the_joint_radius_between_frames() {
    let mut data = fixture();
    data["clips"]["walk"]["frames"][1][0] =
        serde_json::json!([0, -1, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0]);
    let mut a = Avatar::parse(data.to_string().as_bytes()).unwrap();
    let st = PlayerAnimState {
        moving: true,
        ..Default::default()
    };
    a.sample(live(&st), 42., 1.);
    a.sample(live(&st), 42.5, 1.);
    let right = a.skin.pose[0].transform_vector3(Vec3::X);
    assert!(
        right.abs_diff_eq((Vec3::X + Vec3::Y).normalize(), 1e-5),
        "{right}"
    );
    a.sample(live(&st), 43.5, 1.);
    assert!(
        a.skin.pose[0]
            .transform_vector3(Vec3::X)
            .abs_diff_eq(right, 1e-5)
    );
}

#[test]
#[ignore = "requires local 31-joint avatar and water source fixtures"]
fn water_auto_syncs_to_entry_and_passive_items_follow_the_hands() {
    let models = ytree_engine::get_ytree_models(&MODEL_SPECS);
    let mut a = demo_asset();
    let src = models[9].as_ref().unwrap();
    let mut reference = Binding::new(src, &a.asset.joints);
    let mut direct = vec![Affine3A::IDENTITY; a.asset.joints.len()];
    for (start, motion) in [
        (250., "swim_stand"),
        (250.5, "swim"),
        (251., "swim_stand"),
        (251.5, "swim"),
    ] {
        let st = PlayerAnimState {
            local: true,
            in_water: true,
            swimming: motion == "swim",
            main_cat: ytree_engine::HeldCat::Sword,
            off_cat: ytree_engine::HeldCat::Shield,
            ..Default::default()
        };
        let (index, _) = src.find_animation(motion).unwrap();
        assert!(src.is_water_fallback(index));
        for elapsed in [0., 0.05, 0.1, 0.16, 0.25, 0.4] {
            let mut v = live(&st);
            v.source = Some(src);
            v.frame.items = [Some("minecraft:diamond_sword"), Some("minecraft:shield")];
            v.frame.gesture = 2;
            assert_eq!(a.sample(v, start + elapsed, 1.), (motion, true));
            assert!((a.play.clock.elapsed - elapsed).abs() < 1e-5);
            if elapsed < 0.2 {
                continue;
            }
            reference.named(src, index, elapsed as f32).unwrap();
            assert!(reference.solve(src, &a.asset.joints, &mut direct));
            for (i, j) in a.asset.joints.iter().enumerate() {
                if matches!(
                    j.name.as_str(),
                    "Waist"
                        | "LeftArm"
                        | "RightArm"
                        | "LeftHand"
                        | "RightHand"
                        | "LeftFoot"
                        | "RightFoot"
                        | "LeftHandLocator"
                        | "RightHandLocator"
                ) {
                    assert!(
                        a.skin.pose[i].abs_diff_eq(direct[i], 2e-4),
                        "{motion} at {elapsed}: {}",
                        j.name
                    );
                }
            }
            assert!(
                a.skin
                    .grips(&a.asset, Some(&reference), 1.)
                    .iter()
                    .all(Option::is_some)
            );
        }
    }
    let dry = PlayerAnimState {
        local: true,
        ..Default::default()
    };
    let mut land = live(&dry);
    land.source = Some(src);
    assert_eq!(a.sample(land, 252., 1.), ("idle", true));
}
