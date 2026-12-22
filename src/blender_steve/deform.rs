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
fn rotation(m: Mat3A) -> Option<Quat> {
    if m.determinant() <= 0. || !(m.transpose() * m).abs_diff_eq(Mat3A::IDENTITY, 1e-5) {
        return None;
    }
    Some(Quat::from_mat3a(&m).normalize())
}

/// Interpolate a rigid joint about its own rest pivot. Blending the twelve
/// matrix coefficients shrinks arms on fast strokes and defeats dual-quaternion
/// skinning between keyframes. Preserve real scale/shear channels as authored.
pub(super) fn between(a: Affine3A, b: Affine3A, pivot: Vec3, t: f32) -> Affine3A {
    if t == 0. || a == b {
        return a;
    }
    if let (Some(q0), Some(q1)) = (rotation(a.matrix3), rotation(b.matrix3)) {
        let rot = q0.slerp(q1, t);
        let at = a.transform_point3(pivot).lerp(b.transform_point3(pivot), t);
        Affine3A::from_rotation_translation(rot, at - rot * pivot)
    } else {
        Affine3A {
            matrix3: a.matrix3 * (1. - t) + b.matrix3 * t,
            translation: a.translation.lerp(b.translation, t),
        }
    }
}

impl Rigid {
    fn from_pose(pose: &Affine3A) -> Option<Self> {
        let real = rotation(pose.matrix3)?;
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
    fn sampling_preserves_pivot_and_authored_stretch() {
        let pivot = Vec3::new(3., 1., 7.);
        let a = Affine3A::IDENTITY;
        let q = Quat::from_rotation_x(2.85);
        let b = Affine3A::from_rotation_translation(q, pivot - q * pivot);
        let half = between(a, b, pivot, 0.5);
        assert!(half.transform_point3(pivot).abs_diff_eq(pivot, 1e-5));
        assert!((half.matrix3.determinant() - 1.).abs() < 1e-5);
        let scale = Affine3A::from_scale(Vec3::new(1., 1., 0.));
        assert_eq!(
            between(a, scale, pivot, 0.5).transform_vector3(Vec3::Z),
            0.5 * Vec3::Z
        );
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
