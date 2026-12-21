//! V3 face controls. Facial toggles are not world-space bone translations:
//! slide the target mouth insert, and move the pupils inside their own eyelids.
use super::{BoneAttr, Mat3, Transform, TreeBone, V, around, source};

#[derive(Clone, Copy)]
pub(super) enum Face {
    Eyelid([Option<usize>; 3]),
    Pupil(usize),
    Smile([Option<usize>; 3]),
    Opening([Option<usize>; 2]),
}

impl Face {
    pub fn find(bones: &[TreeBone], name: &str) -> Option<Self> {
        let id = |names: &[&str]| source(bones, names);
        Some(match name {
            "rightblink" => Self::Eyelid(
                ["eye_upper_right", "eye_lower_right", "righteyelid"].map(|n| id(&[n])),
            ),
            "leftblink" => {
                Self::Eyelid(["eye_upper_left", "eye_lower_left", "lefteyelid"].map(|n| id(&[n])))
            }
            "rightpupil" => Self::Pupil(id(&["pupil_right", "rightpupil", "righteyedot"])?),
            "leftpupil" => Self::Pupil(id(&["pupil_left", "leftpupil", "lefteyedot"])?),
            "smile" => Self::Smile(["mouth_w", "mouth_happy", "mouth_open"].map(|n| id(&[n]))),
            "mouthopen" => Self::Opening(["mouth_open", "mouth_shock"].map(|n| id(&[n]))),
            _ => return None,
        })
    }

    pub fn inputs(self) -> [Option<usize>; 3] {
        match self {
            Self::Eyelid(ids) | Self::Smile(ids) => ids,
            Self::Opening([a, b]) => [a, b, None],
            Self::Pupil(i) => [Some(i), None, None],
        }
    }

    pub fn delta(self, attrs: &[BoneAttr], p: V) -> Transform {
        let attr = |id: Option<usize>| id.map(|i| attrs[i]).unwrap_or_default();
        let show = |id| (-attr(id).pos[2]).clamp(0., 1.);
        match self {
            Self::Eyelid([top, bottom, lid]) => {
                let travel = (attr(bottom).pos[1] - attr(top).pos[1]) / 1.23;
                let blink = travel.max(1. - attr(lid).scale[1]).clamp(0., 1.);
                around(
                    p,
                    Mat3::from_diagonal(V::new(1., 1., 1. - 0.94 * blink)),
                    V::ZERO,
                )
            }
            Self::Pupil(i) => {
                // Constrain gaze to the visible sclera, staying on its curved surface.
                let a = attrs[i];
                let x = (-a.pos[0] * 0.14).clamp(-0.048, 0.048);
                let z = (a.pos[1] * 0.13).clamp(-0.033, 0.033);
                let s = V::new(a.scale[0].clamp(0.45, 1.1), 1., a.scale[1].clamp(0.45, 1.1));
                let y = p.x.signum() * x * 0.24 - z * 0.10 - 0.036 * (1. - s.x).max(0.);
                around(p, Mat3::from_diagonal(s), V::new(x, y, z))
            }
            Self::Smile([neutral, happy, open]) => {
                let hidden = attr(neutral).pos[2].clamp(0., 1.);
                let joy = show(happy);
                let wide = 1. - hidden * 0.22 + joy * 0.36;
                let height = 1. - hidden * 0.58 + joy * 1.35;
                around(
                    p,
                    Mat3::from_diagonal(V::new(wide, 1., height)),
                    V::new(0., 0.1 * show(open), 0.),
                )
            }
            Self::Opening([open, surprise]) => {
                let amount = show(open).max(show(surprise));
                let shape = V::new(1. - 0.3 * show(surprise), 1., 1. + 0.4 * show(surprise));
                around(
                    p,
                    Mat3::from_diagonal(shape),
                    V::new(0., -0.175 * amount, 0.),
                )
            }
        }
    }
}
