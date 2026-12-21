//! Rotation-only retarget. Target rest pivots stay in Blender world coordinates.
use super::*;
pub(crate) struct Joint {
    pub name: String,
    pub parent: Option<usize>,
    pub pivot: Vec3,
}
fn role(name: &str) -> Option<BoneRole> {
    use BoneRole::*;
    Some(match name {
        "Root" => Root,
        "Body" => UpperBody,
        "Head" => Head,
        "LeftArm" => LeftArm,
        "RightArm" => RightArm,
        "LeftForeArm" => LeftForeArm,
        "RightForeArm" => RightForeArm,
        "LeftLeg" => LeftLeg,
        "RightLeg" => RightLeg,
        "LeftLowerLeg" => LeftLowerLeg,
        "RightLowerLeg" => RightLowerLeg,
        _ => return Option::None,
    })
}
fn skin(parent: Mat4, p: Vec3, rot: Vec3) -> Mat4 {
    let mut m = parent;
    mat4_translate(&mut m, p[0], p[1], p[2]);
    // xform_pt maps YTree (x,y,z) to (x,y,-z); Blender outputs (x,z,-y).
    let r = euler_zyx(rot);
    let axes = [0, 2, 1, 3];
    let local = axes.map(|c| axes.map(|row| r[c][row]));
    m = mat4_mul(&m, &local);
    mat4_translate(&mut m, -p[0], -p[1], -p[2]);
    m
}
pub(crate) struct Motion {
    pub frames: Vec<Vec<[f32; 12]>>,
    pub fps: f32,
    pub mapped: usize,
}
pub(crate) fn bake(model: &YTreeModel, index: usize, joints: &[Joint]) -> Option<Motion> {
    let clip = &model.named.get(index)?.1;
    if !(0.001..=60.).contains(&clip.length) || clip.frame_count == 0 {
        return None;
    }
    let mut sources = Vec::new();
    for j in joints {
        let src = role(&j.name).and_then(|r| {
            clip.tracks
                .iter()
                .filter(|t| {
                    !t.rot.is_empty()
                        && model
                            .bones
                            .get(t.bone_index)
                            .is_some_and(|b| b.role == r && !b.is_locator)
                })
                .max_by_key(|t| t.rot.iter().any(|v| *v != [0.; 3]))
                .map(|t| t.bone_index)
        });
        sources.push(src);
    }
    let mapped = sources.iter().flatten().count();
    if mapped == 0 {
        return None;
    }
    let count = (clip.length * 24.).ceil() as usize;
    let fps = count as f32 / clip.length;
    let mut attrs = vec![BoneAttr::default(); model.bones.len()];
    let mut frames = Vec::with_capacity(count);
    let mut changed = false;
    for i in 0..count {
        attrs.fill(BoneAttr::default());
        apply_slot(clip, i as f32 / fps, &mut attrs, false, true);
        let mut world = Vec::with_capacity(joints.len());
        let mut frame = Vec::with_capacity(joints.len());
        for (j, id) in joints.iter().zip(&sources) {
            let parent = match j.parent {
                Some(k) => *world.get(k)?,
                None => MAT4_ID,
            };
            let rot = id.map_or([0.; 3], |k| attrs[k].rot);
            let m = skin(parent, j.pivot, rot);
            let rows = std::array::from_fn(|k| m[k % 4][k / 4]);
            if !rows.iter().all(|v| v.is_finite()) {
                return None;
            }
            changed |= rot.iter().any(|v| v.abs() > 0.0001);
            world.push(m);
            frame.push(rows);
        }
        frames.push(frame);
    }
    changed.then_some(Motion {
        frames,
        fps,
        mapped,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pivot_and_child() {
        let m = skin(MAT4_ID, [1., 0., 0.], [std::f32::consts::FRAC_PI_2, 0., 0.]);
        let child = skin(m, [1., 0., 1.], [0.; 3]);
        assert_eq!(xform_pt(&m, [1., 0., 0.], 1.), [1., 0., 0.]);
        let out = xform_pt(&child, [1., 0., 1.], 1.);
        assert!((out[1].abs() - 1.).abs() < 0.0001 && out[2].abs() < 0.0001);
    }
}
