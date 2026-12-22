//! Resolve water motion once, before either renderer builds a binding. Some
//! YAN2 writers store "fly" in slot 29 when "swim" is absent. A populated
//! slot is therefore not sufficient evidence of an authored swimming cycle.
use super::{
    AnimSlot, AnimTrack, BoneRole, FLAG_POS, FLAG_ROT, LOOP_REPEAT, SLOT_SWIM, TreeBone, YTreeModel,
};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Motion {
    Stroke,
    Tread,
}

impl Motion {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Stroke => "swim",
            Self::Tread => "swim_stand",
        }
    }
}

/// One client prediction, not a mixture of independently updated server
/// flags. A submerged standing player still has normal eyes; a sprint
/// swimmer uses the short pose. A short pose alone can also be dry flight.
#[derive(Clone, Copy)]
pub(crate) struct Posture {
    pub(crate) eye_height: f64,
    pub(crate) motion: Option<Motion>,
}

impl Posture {
    pub(crate) const DRY: Self = Self {
        eye_height: 1.62,
        motion: None,
    };

    pub(crate) fn read(host: &dyn mod_api::ClientHost, entity: mod_api::EntityRef) -> Self {
        let depth = entity
            .fluid_heights(host)
            .and_then(|h| {
                h.into_iter()
                    .find(|(key, _)| key == "minecraft:water" || key == "water")
            })
            .map_or(0., |(_, height)| height);
        let immersed = entity
            .eye_fluid(host)
            .flatten()
            .is_some_and(|f| f == "minecraft:water" || f == "water");
        let eye = entity.eye_height(host).unwrap_or(Self::DRY.eye_height);
        Self::detect(
            eye,
            depth,
            immersed,
            entity.on_ground(host).unwrap_or(false),
        )
    }

    fn detect(eye_height: f64, depth: f64, immersed: bool, grounded: bool) -> Self {
        let motion = if eye_height <= 0.30 || !(depth > 0. || immersed) {
            None
        } else if eye_height < 0.75 {
            Some(Motion::Stroke)
        } else if immersed || depth > 1. || (!grounded && depth > 0.35) {
            Some(Motion::Tread)
        } else {
            None // standing or walking in shallow water
        };
        Self { eye_height, motion }
    }
}

/// Count appended entries separately from the author's numbered list. A
/// slot-only YAN1 file can contribute a real stroke without a named table.
#[derive(Default)]
pub(super) struct Library {
    pub(super) added: usize,
    stroke: Option<usize>,
    tread: Option<usize>,
    built_in: [Option<usize>; 2],
}

impl Library {
    pub(super) fn index(&self, motion: Motion) -> Option<usize> {
        match motion {
            Motion::Stroke => self.stroke,
            Motion::Tread => self.tread,
        }
    }
}

impl YTreeModel {
    pub(crate) fn is_water_fallback(&self, index: usize) -> bool {
        self.lookup.water.built_in.contains(&Some(index))
    }

    pub(crate) fn is_builtin_motion(&self, name: &str) -> bool {
        let action = match name {
            "swim" => Motion::Stroke,
            "swim_stand" => Motion::Tread,
            _ => return false,
        };
        self.lookup
            .water
            .index(action)
            .is_some_and(|i| self.is_water_fallback(i))
    }

    pub(super) fn prepare_water(&mut self) {
        let mut library = Library::default();
        let original_len = self.named.len();
        for (k, motion) in [Motion::Stroke, Motion::Tread].into_iter().enumerate() {
            let key = motion.name();
            let exact = self
                .named
                .iter()
                .position(|(n, _)| n.eq_ignore_ascii_case(key));
            let index = if let Some(i) = exact {
                i
            } else {
                let slot = if motion == Motion::Stroke {
                    self.slots[SLOT_SWIM].take().filter(|s| {
                        s.frame_count > 1
                            && s.has_rot_motion
                            && s.length.is_finite()
                            && s.length > 0.
                            && !self.named.iter().any(|(_, other)| s == other)
                    })
                } else {
                    None
                };
                let i = self.named.len();
                let clip = if let Some(s) = slot {
                    s
                } else if let Some(s) = cycle(&self.bones, motion) {
                    library.built_in[k] = Some(i);
                    s
                } else {
                    continue;
                };
                self.named.push((key.into(), clip));
                i
            };
            match motion {
                Motion::Stroke => library.stroke = Some(index),
                Motion::Tread => library.tread = Some(index),
            }
        }
        library.added = self.named.len() - original_len;
        self.lookup.water = library;
    }
}

/// Build a loop in source space, so the panel, automatic layers, YTree
/// renderer and Blender FK all sample *the same* track data. No other
/// model, costume or runtime is needed. Animate one root, not its helpers.
fn cycle(bones: &[TreeBone], motion: Motion) -> Option<AnimSlot> {
    let by_name = |name: &str| bones.iter().position(|b| b.name == name && !b.is_gui_prop);
    let by_role = |role| {
        bones
            .iter()
            .position(|b| b.role == role && !b.is_gui_prop && !b.is_locator)
    };
    let root = by_name("root").or_else(|| by_role(BoneRole::Root))?;
    let stroke = motion == Motion::Stroke;
    let (length, steps) = if stroke { (1.2, 24usize) } else { (1.6, 32) };
    let mut tracks = Vec::new();
    let mut emit = |bone_index: usize, rotation: &dyn Fn(f32) -> [f32; 3]| {
        let mut rot: Vec<_> = (0..steps)
            .map(|n| rotation(TAU * n as f32 / steps as f32))
            .collect();
        rot.push(rot[0]);
        tracks.push(AnimTrack {
            bone_index,
            flags: FLAG_ROT,
            rot,
            pos: vec![],
            scale: vec![],
        });
    };
    let left = by_role(BoneRole::LeftLeg)?;
    let right = by_role(BoneRole::RightLeg)?;
    let shoulder_l = by_role(BoneRole::LeftArm)?;
    let shoulder_r = by_role(BoneRole::RightArm)?;
    let hip = (bones[left].pivot[1] + bones[right].pivot[1]) * 0.5;
    if !hip.is_finite() || hip <= 0. {
        return None;
    }
    let head = by_role(BoneRole::Head)?;
    emit(root, &|p| {
        if stroke {
            [-1.51 + 0.035 * p.cos(), 0., 0.04 * p.sin()]
        } else {
            [-0.055, 0., 0.035 * p.sin()]
        }
    });
    emit(head, &|p| {
        if stroke {
            [1.28 + 0.045 * p.cos(), 0., 0.]
        } else {
            [0.055 + 0.035 * p.cos(), 0., 0.]
        }
    });
    // Hair is parented to the head. Counter the chin lift so the length
    // trails behind the shoulders instead of cutting through the torso.
    if let Some(hair) = by_name("hairback").or_else(|| by_name("hair")) {
        emit(hair, &|p| {
            [
                if stroke {
                    -1.14 + 0.08 * p.sin()
                } else {
                    -0.13 + 0.07 * p.sin()
                },
                0.,
                0.,
            ]
        });
        for tip in ["hairends", "long_hair_left", "long_hair_right"] {
            if let Some(i) = by_name(tip) {
                emit(i, &|p| {
                    [
                        if stroke {
                            -0.32 + 0.11 * (p - 0.95).sin()
                        } else {
                            -0.08 * (p - 0.8).sin()
                        },
                        0.,
                        0.,
                    ]
                });
            }
        }
    }
    for (side, arm, leg, elbow, knee, ankle) in [
        (
            1.,
            shoulder_l,
            left,
            BoneRole::LeftForeArm,
            BoneRole::LeftLowerLeg,
            "leftfoot",
        ),
        (
            -1.,
            shoulder_r,
            right,
            BoneRole::RightForeArm,
            BoneRole::RightLowerLeg,
            "rightfoot",
        ),
    ] {
        emit(arm, &|p| {
            if stroke {
                // Reach, pull outwards, fold and recover. The hand need not
                // cross the chest when the upper arm turns back in.
                [
                    0.13 - 0.04 * p.cos() - 0.09 * p.sin(),
                    side * 0.08 * p.sin(),
                    side * (1.46 + 1.25 * p.cos()),
                ]
            } else {
                [0.22 + 0.31 * p.sin(), 0., side * (0.74 + 0.22 * p.cos())]
            }
        });
        if let Some(i) = by_role(elbow) {
            emit(i, &|p| {
                if stroke {
                    let fold = (1. - (p - 0.78).cos()) * 0.5;
                    [0.04 + 0.47 * fold, 0., side * 0.75 * fold]
                } else {
                    [0.58 + 0.31 * p.cos(), 0., -side * 0.19]
                }
            });
        }
        let beat = if stroke { 2. } else { 1. };
        emit(leg, &|p| {
            [
                0.15 + side * (p * beat).sin() * if stroke { 0.20 } else { 0.16 },
                0.,
                side * 0.045,
            ]
        });
        if let Some(i) = by_role(knee) {
            emit(i, &|p| {
                [-0.27 + 0.15 * side * (p * beat - 0.8).sin(), 0., 0.]
            });
        }
        if let Some(i) = by_name(ankle) {
            emit(i, &|p| {
                [-0.42 + 0.12 * side * (p * beat - 1.0).sin(), 0., 0.]
            });
        }
    }
    let base = &mut tracks[0];
    base.flags |= FLAG_POS;
    // Bring the hip back over the foot origin after pitching the whole rig.
    // Scale with the rig, not a fixed number of Minecraft model pixels.
    let pivot = bones[root].pivot[1];
    base.pos = base
        .rot
        .iter()
        .enumerate()
        .map(|(n, r)| {
            let wave = (TAU * (n % steps) as f32 / steps as f32).cos();
            if stroke {
                [
                    0.,
                    hip * (0.49 + 0.025 * wave) - pivot - (hip - pivot) * r[0].cos(),
                    -(hip - pivot) * r[0].sin(),
                ]
            } else {
                [0., hip * (0.09 + 0.035 * wave), 0.]
            }
        })
        .collect();
    Some(AnimSlot {
        loop_mode: LOOP_REPEAT,
        length,
        frame_count: steps + 1,
        has_rot_motion: true,
        tracks,
    })
}

#[cfg(test)]
mod tests {
    use super::{Motion::*, Posture};

    #[test]
    fn local_clock_resets_on_each_pose_and_resists_large_world_times() {
        use super::super::{Phase, PhaseClock};
        let mut clock = PhaseClock::default();
        let t = 36_000_000.;
        let stroke = Some(Phase::Water(Stroke));
        let tread = Some(Phase::Water(Tread));
        assert_eq!(clock.sample(t, stroke), 0.);
        assert_eq!(clock.sample(t + 0.25, stroke), 0.25);
        assert_eq!(clock.sample(t + 0.5, tread), 0.);
        assert_eq!(clock.sample(t + 1., tread), 0.5);
        assert_eq!(clock.sample(t + 2., Some(Phase::Preview)), 0.);
        assert_eq!(clock.sample(t + 2.5, stroke), 0.);
        assert_eq!(clock.sample(2., stroke), 0.);
        assert_eq!(clock.sample(4., None), 4.);
        assert_eq!(clock.sample(6., stroke), 0.);
    }

    #[test]
    fn water_contact_and_pose_are_both_required() {
        let check = |eye, depth, wet, ground| Posture::detect(eye, depth, wet, ground).motion;
        assert_eq!(check(1.62, 0., false, true), None);
        assert_eq!(check(1.27, 0.5, false, true), None);
        assert_eq!(check(0.4, 0., false, false), None);
        assert_eq!(check(0.2, 1.3, true, false), None);
        assert_eq!(check(1.62, 0.8, false, false), Some(Tread));
        assert_eq!(check(1.62, 1.8, true, true), Some(Tread));
        assert_eq!(check(1.62, 0., true, false), Some(Tread));
        assert_eq!(check(0.4, 0.3, false, false), Some(Stroke));
        assert_eq!(check(0.4, 0.6, true, true), Some(Stroke));
    }
}
