//! Dual quaternion skinning for rigid segments. Linear blending folds an
//! almost straight-back elbow in half. Never discard authored stretch or blink
//! scaling: vertices touching a non-rigid matrix stay on the affine path.
use super::asset::Vertex;
use glam::{Affine3A, Mat3A, Quat, Vec3};

#[derive(Clone, Copy)]
pub(super) struct Rigid {
    real: Quat,
    dual: Quat,
}
impl Rigid {
    fn from_pose(pose: &Affine3A) -> Option<Self> {
        let m = pose.matrix3;
        if m.determinant() <= 0. || !(m.transpose() * m).abs_diff_eq(Mat3A::IDENTITY, 1e-5) {
            return None;
        }
        let real = Quat::from_mat3a(&m).normalize();
        let t = pose.translation;
        let dual = Quat::from_xyzw(t.x, t.y, t.z, 0.) * real * 0.5;
        Some(Self { real, dual })
    }

    fn blend(v: &Vertex, rigid: &[Option<Self>]) -> Option<Vec3> {
        let &(first, _) = v.1.first()?;
        let reference = rigid[first]?.real;
        let mut r = Quat::from_xyzw(0., 0., 0., 0.);
        let mut d = r;
        for &(i, w) in &v.1 {
            let q = rigid[i]?;
            let weight = if reference.dot(q.real) < 0. { -w } else { w };
            r += q.real * weight;
            d += q.dual * weight;
        }
        let length = r.length();
        if length < 1e-6 {
            return None;
        }
        let rotation = r / length;
        // The dual component parallel to r only affects the scalar part.
        let translation = (d * rotation.conjugate()).xyz() * (2. / length);
        Some(rotation * v.0 + translation)
    }
}

pub(super) fn prepare(pose: &[Affine3A], palette: &mut [Option<Rigid>]) {
    for (slot, t) in palette.iter_mut().zip(pose) {
        *slot = Rigid::from_pose(t);
    }
}
pub(super) fn point(v: &Vertex, pose: &[Affine3A], palette: &[Option<Rigid>]) -> Vec3 {
    if let [(id, _)] = v.1.as_slice() {
        return pose[*id].transform_point3(v.0);
    }
    if let Some(p) = Rigid::blend(v, palette) {
        return p;
    }
    v.1.iter()
        .map(|&(i, w)| pose[i].transform_point3(v.0) * w)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_folded_joint_keeps_volume_and_blends_translation() {
        let root = Affine3A::from_translation(Vec3::Z);
        let elbow = root * Affine3A::from_rotation_x(3.05);
        let pose = [root, elbow];
        let mut palette = [None; 2];
        prepare(&pose, &mut palette);
        let v = Vertex(Vec3::Y, vec![(0, 0.5), (1, 0.5)]);
        let p = point(&v, &pose, &palette);
        assert!((p.distance(Vec3::Z) - 1.).abs() < 1e-5);
        assert!(p.z > 1.99);
    }
    #[test]
    fn non_uniform_scale_stays_affine() {
        let pose = [
            Affine3A::IDENTITY,
            Affine3A::from_scale(Vec3::new(1., 1., 0.1)),
        ];
        let mut palette = [None; 2];
        prepare(&pose, &mut palette);
        let v = Vertex(Vec3::Z, vec![(0, 0.5), (1, 0.5)]);
        assert_eq!(point(&v, &pose, &palette), 0.55 * Vec3::Z);
    }
}
