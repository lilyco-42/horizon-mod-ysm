//! Live YTR1 → Blender skinning. Source transforms are deltas in rest space, not
//! local rotations to be added onto an already-posed target parent.
use super::{
    AnimSlot, BoneAttr, PlayerFrame, TreeBone, YTreeModel, apply_slot, euler_zyx, evaluate_pose,
    hold_final,
};
use glam::{Affine3A as Transform, Mat3, Vec3 as V};

mod face;
use face::Face;
#[cfg(test)]
mod tests;

pub(crate) struct Joint {
    pub name: String,
    pub parent: Option<usize>,
    pub pivot: [f32; 3],
}

#[derive(Clone, Copy)]
enum Driver {
    World(usize),
    Expression(Face),
    Hem(usize),
    Hair(usize, usize),
    Parent,
}

#[derive(Clone, Copy)]
struct Controller {
    pivot: V,
    parent_bind: Mat3,
    inverse_bind: Mat3,
}

#[derive(Default, Clone, Copy, Debug)]
pub(crate) struct Coverage {
    pub active: usize,
    pub bound: usize,
}

struct Plan {
    controllers: Vec<Option<Controller>>,
    drivers: Vec<Driver>,
    units: f32,
    used: Vec<bool>,
}

/// Compile once per avatar/source pair. Preserve YTR1 controller indices even
/// when several helpers have no matching deform joint in the target skeleton.
pub(crate) struct Binding {
    plan: Plan,
    scratch: Scratch,
    pub clips: Vec<Coverage>,
    bases: [bool; super::TOTAL_SLOTS],
}

struct Scratch {
    world: Vec<Transform>,
    attrs: Vec<BoneAttr>,
}

fn rotation(a: [f32; 3]) -> Mat3 {
    // P * EulerZYX(a) * P^-1. Both runtimes ultimately output +Z forward:
    // YTree (x,y,-z), Blender (x,z,-y). A component shuffle of Euler angles
    // would miss the handedness change and reverse the order of rotations.
    let r = euler_zyx(a);
    Mat3::from_cols_array_2d(&[0, 2, 1].map(|c| [r[c][0], r[c][2], r[c][1]]))
}

fn around(p: V, r: Mat3, translation: V) -> Transform {
    Transform::from_mat3_translation(r, p + translation - r * p)
}

fn axes([x, y, z]: [f32; 3]) -> V {
    V::new(x, z, y)
}

fn source(bones: &[TreeBone], names: &[&str]) -> Option<usize> {
    names
        .iter()
        .find_map(|name| bones.iter().position(|b| b.name == *name && !b.is_gui_prop))
}

fn driver(bones: &[TreeBone], name: &str) -> Driver {
    let find = |names: &[&str]| source(bones, names);
    if let Some(face) = Face::find(bones, name) {
        return Driver::Expression(face);
    }
    let id = match name {
        "root" => find(&["root", "mallbody", "allbody"]),
        "waist" => find(&["allbody", "mallbody", "waist"]),
        "spine" => find(&["upbody", "spine"]),
        "body" => find(&["moreupperbody", "upperbody", "xiongqiang", "upbody", "body"]),
        "pelvis" => find(&["downbody", "pelvis"]),
        "head" => find(&["head", "allhead"]),
        "hairback" => find(&["hairback", "hair"]),
        "hairends" => {
            if let (Some(l), Some(r)) = (find(&["long_hair_left"]), find(&["long_hair_right"])) {
                return Driver::Hair(l, r);
            }
            find(&["hairends"])
        }
        "lefthem" => {
            return find(&["leftleg", "left_leg", "leftleg_a", "leg_l"])
                .map_or(Driver::Parent, Driver::Hem);
        }
        "righthem" => {
            return find(&["rightleg", "right_leg", "rightleg_a", "leg_r"])
                .map_or(Driver::Parent, Driver::Hem);
        }
        "leftfoot" => find(&["foot_shoe_left", "leftfoot", "left_foot"]),
        "rightfoot" => find(&["foot_shoe_right", "rightfoot", "right_foot"]),
        "lefthandlocator" => find(&["lefthandlocator", "leftitem"]),
        "righthandlocator" => find(&["righthandlocator", "rightitem"]),
        "skirt" => find(&["skirt"]),
        "leftarm" | "rightarm" | "leftforearm" | "rightforearm" | "lefthand" | "righthand"
        | "leftleg" | "rightleg" | "leftlowerleg" | "rightlowerleg" => {
            let role = super::classify_bone(name);
            find(&[name]).or_else(|| {
                bones
                    .iter()
                    .position(|b| b.role == role && !b.is_locator && !b.is_gui_prop)
            })
        }
        _ => None,
    };
    id.map_or(Driver::Parent, Driver::World)
}

fn units(bones: &[TreeBone], joints: &[Joint], drivers: &[Driver]) -> f32 {
    for label in ["RightLeg", "LeftLeg", "Head"] {
        if let Some(i) = joints
            .iter()
            .position(|j| j.name.eq_ignore_ascii_case(label))
            && let Driver::World(id) = drivers[i]
        {
            let ratio = joints[i].pivot[2] / bones[id].pivot[1];
            if (0.0001..1000.).contains(&ratio) {
                return ratio;
            }
        }
    }
    1.
}

impl Plan {
    fn compile(bones: &[TreeBone], joints: &[Joint]) -> Self {
        let drivers: Vec<_> = joints
            .iter()
            .map(|j| driver(bones, &j.name.to_ascii_lowercase()))
            .collect();
        let units = units(bones, joints, &drivers);
        let mut used = vec![false; bones.len()];
        let mut pivots = vec![None; bones.len()];
        let mut needed = vec![false; bones.len()];
        for (j, d) in joints.iter().zip(&drivers) {
            match *d {
                Driver::World(i) => {
                    pivots[i].get_or_insert(V::from(j.pivot));
                    let mut next = Some(i);
                    while let Some(k) = next {
                        if needed[k] {
                            break;
                        }
                        needed[k] = true;
                        used[k] = true;
                        next = bones[k].parent;
                    }
                }
                Driver::Expression(face) => {
                    for i in face.inputs().into_iter().flatten() {
                        used[i] = true;
                    }
                }
                Driver::Hair(l, r) => {
                    used[l] = true;
                    used[r] = true;
                }
                Driver::Hem(i) => used[i] = true,
                Driver::Parent => {}
            }
        }
        // Colocated helpers (e.g. AllHead + Head, RightFoot + shoe)
        // must turn about one target pivot, not two unrelated source pivots.
        for i in (0..bones.len()).rev() {
            if let Some(p) = bones[i].parent
                && pivots[p].is_none()
                && bones[i].pivot == bones[p].pivot
            {
                pivots[p] = pivots[i];
            }
        }
        let mut controllers: Vec<Option<Controller>> = Vec::with_capacity(bones.len());
        for (i, b) in bones.iter().enumerate() {
            controllers.push(needed[i].then(|| {
                let parent_bind = b
                    .parent
                    .and_then(|p| controllers[p])
                    .map_or(Mat3::IDENTITY, |c| c.inverse_bind.transpose());
                Controller {
                    pivot: pivots[i].unwrap_or_else(|| axes(b.pivot) * units),
                    parent_bind,
                    inverse_bind: (parent_bind * rotation(b.rest_rotation)).transpose(),
                }
            }));
        }
        Self {
            controllers,
            drivers,
            units,
            used,
        }
    }

    fn coverage(&self, clip: &AnimSlot) -> Coverage {
        let mut result = Coverage::default();
        if clip.frame_count == 0 || !clip.length.is_finite() || clip.length < 0. {
            return result;
        }
        for tr in &clip.tracks {
            let motion = tr
                .rot
                .iter()
                .chain(&tr.pos)
                .flatten()
                .any(|v| v.abs() > 1e-5)
                || tr.scale.iter().flatten().any(|v| (v - 1.).abs() > 1e-5);
            if !motion {
                continue;
            }
            result.active += 1;
            result.bound += usize::from(self.used.get(tr.bone_index).copied().unwrap_or(false));
        }
        result
    }
}

impl Controller {
    fn delta(self, bone: &TreeBone, attr: BoneAttr, units: f32) -> Transform {
        let [x, y, z] = attr.pos;
        let movement = self.parent_bind * V::new(-x, z, y) * units;
        let rot = super::animated_rotation(bone, &attr);
        // YSM zero scale hides a costume/socket; it must not erase the avatar.
        let scale = axes(attr.scale);
        let scale = if scale.min_element() < 0.001 {
            V::ONE
        } else {
            scale.clamp(V::splat(0.25), V::splat(4.))
        };
        let r = self.parent_bind * rotation(rot) * Mat3::from_diagonal(scale) * self.inverse_bind;
        around(self.pivot, r, movement)
    }
}

impl Driver {
    fn pose(self, attrs: &[BoneAttr], world: &[Transform], parent: Transform, p: V) -> Transform {
        let r = match self {
            Self::World(i) => return world[i],
            Self::Parent => return parent,
            Self::Expression(face) => return parent * face.delta(attrs, p),
            Self::Hem(leg) => {
                let [x, _, z] = attrs[leg].rot;
                Mat3::from_rotation_y(-0.55 * z.clamp(-0.55, 0.55))
                    * Mat3::from_rotation_x(-0.72 * x.clamp(-0.65, 1.3))
            }
            Self::Hair(l, r) => {
                let average = (V::from(attrs[l].rot) + V::from(attrs[r].rot)) * 0.5;
                rotation(average.to_array())
            }
        };
        parent * around(p, r, V::ZERO)
    }
}

impl Binding {
    pub fn new(model: &YTreeModel, joints: &[Joint]) -> Self {
        let plan = Plan::compile(&model.bones, joints);
        let clips = model.named.iter().map(|(_, c)| plan.coverage(c)).collect();
        let bases = std::array::from_fn(|i| {
            model.slots[i]
                .as_ref()
                .is_some_and(|c| plan.coverage(c).bound > 0)
        });
        let scratch = Scratch {
            world: vec![Transform::IDENTITY; model.bones.len()],
            attrs: vec![BoneAttr::default(); model.bones.len()],
        };
        Self {
            plan,
            bases,
            scratch,
            clips,
        }
    }

    pub fn has_base(&self, state: &str) -> bool {
        let slot = match state {
            "jump" => super::SLOT_JUMP,
            "sneak" => super::SLOT_SNEAK,
            "ride" => super::SLOT_RIDE,
            "walk" => super::SLOT_WALK,
            "run" => super::SLOT_RUN,
            "idle" => super::SLOT_IDLE,
            _ => return true,
        };
        self.bases[slot]
    }

    pub fn automatic(
        &mut self,
        model: &YTreeModel,
        frame: PlayerFrame<'_>,
        timing: super::SampleTime,
    ) -> &'static str {
        let (attrs, state) = evaluate_pose(model, frame, None, timing);
        self.scratch.attrs = attrs;
        state
    }

    pub fn named(&mut self, model: &YTreeModel, index: usize, elapsed: f32) -> Option<()> {
        let (name, clip) = model.named.get(index)?;
        if self.clips.get(index)?.bound == 0 {
            return None;
        }
        self.scratch.attrs.fill(BoneAttr::default());
        let hold = hold_final(name, clip);
        apply_slot(clip, elapsed, &mut self.scratch.attrs, false, hold);
        Some(())
    }

    #[cfg(test)]
    pub(crate) fn reference_sample(&mut self, model: &YTreeModel, index: usize, t: f32) {
        // Include the actual final authored sample even for repeating clips.
        self.scratch.attrs.fill(BoneAttr::default());
        apply_slot(
            &model.named[index].1,
            t,
            &mut self.scratch.attrs,
            false,
            true,
        );
    }

    pub fn solve(&mut self, model: &YTreeModel, joints: &[Joint], out: &mut [Transform]) -> bool {
        if joints.len() != out.len()
            || self.plan.drivers.len() != joints.len()
            || model.bones.len() != self.scratch.world.len()
        {
            return false;
        }
        for (i, ctrl) in self.plan.controllers.iter().enumerate() {
            let Some(ctrl) = ctrl else { continue };
            let bone = &model.bones[i];
            let parent = bone
                .parent
                .map_or(Transform::IDENTITY, |p| self.scratch.world[p]);
            self.scratch.world[i] =
                parent * ctrl.delta(bone, self.scratch.attrs[i], self.plan.units);
        }
        for (i, (j, d)) in joints.iter().zip(&self.plan.drivers).enumerate() {
            let parent = j.parent.map_or(Transform::IDENTITY, |p| out[p]);
            let t = d.pose(
                &self.scratch.attrs,
                &self.scratch.world,
                parent,
                V::from(j.pivot),
            );
            if !t.is_finite() || t.to_cols_array().iter().any(|v| v.abs() > 100_000.) {
                return false;
            }
            out[i] = t;
        }
        true
    }

    pub fn hidden(&self, target: usize) -> bool {
        matches!(self.plan.drivers.get(target),Some(Driver::World(i)) if self.scratch.attrs[*i].scale.iter().any(|x|x.abs()<1e-4))
    }
}
