//! Strict, bounded import. Reorder parent-last rigs without changing skin or clip indices.
use super::{Joint, LIMIT};
use glam::{Affine3A, Vec3};
use serde::Deserialize;
use std::collections::BTreeMap;

type Matrix = [f32; 12];
type RawVertex = (f32, f32, f32, Vec<(String, f32)>);
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    bones: Vec<(String, String, [f32; 3])>,
    vertices: Vec<RawVertex>,
    triangles: Vec<[usize; 4]>,
    #[serde(default)]
    clips: BTreeMap<String, Clip>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Clip {
    pub fps: f32,
    pub frames: Vec<Vec<Matrix>>,
}
pub(super) struct Vertex(pub Vec3, pub Vec<(usize, f32)>);
pub(super) struct Mesh {
    pub vertices: Vec<Vertex>,
    pub faces: Vec<[usize; 4]>,
    pub floor: f32,
    pub scale: f32,
}
pub(super) struct Asset {
    pub joints: Vec<Joint>,
    pub mesh: Mesh,
    pub clips: BTreeMap<String, Clip>,
    pub sockets: [Option<usize>; 2],
}
fn valid(x: f32) -> bool {
    x.abs() <= 100_000.
}

type Indices = BTreeMap<String, usize>;
fn order(bones: &[(String, String, [f32; 3])]) -> Option<(Vec<Joint>, Indices, Vec<usize>)> {
    if bones.is_empty() || bones.len() > 256 {
        return None;
    }
    let mut indices = Indices::new();
    let mut joints = Vec::new();
    let mut order = Vec::new();
    while joints.len() < bones.len() {
        let before = joints.len();
        for (i, (name, parent, pivot)) in bones.iter().enumerate() {
            if name.is_empty() || name.len() > 128 || !pivot.iter().copied().all(valid) {
                return None;
            }
            if indices.contains_key(name) {
                continue;
            }
            let parent = if parent.is_empty() {
                None
            } else if let Some(p) = indices.get(parent) {
                Some(*p)
            } else {
                continue;
            };
            indices.insert(name.clone(), joints.len());
            joints.push(Joint {
                name: name.clone(),
                parent,
                pivot: *pivot,
            });
            order.push(i);
        }
        // Duplicate, missing parent, or cycle.
        if joints.len() == before {
            return None;
        }
    }
    Some((joints, indices, order))
}

impl Asset {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > LIMIT as usize {
            return None;
        }
        let File {
            bones,
            vertices,
            triangles: faces,
            mut clips,
        } = serde_json::from_slice(bytes).ok()?;
        if vertices.len() > 30000
            || faces.is_empty()
            || faces.len() > 20000
            || clips.len() > 256
            || faces
                .iter()
                .any(|f| f[3] > 0xffffff || f[..3].iter().any(|&i| i >= vertices.len()))
        {
            return None;
        }
        let (joints, indices, order) = order(&bones)?;
        let mut points = Vec::with_capacity(vertices.len());
        let (mut floor, mut top) = (f32::INFINITY, f32::NEG_INFINITY);
        for (x, y, z, w) in vertices {
            if ![x, y, z].into_iter().all(valid) || w.is_empty() || w.len() > 4 {
                return None;
            }
            let sum: f32 = w.iter().map(|p| p.1).sum();
            if !(0.00001..=4.).contains(&sum) {
                return None;
            }
            let mut weights = Vec::with_capacity(w.len());
            for (name, weight) in w {
                if !(0.0..=1.).contains(&weight) {
                    return None;
                }
                weights.push((*indices.get(&name)?, weight / sum));
            }
            points.push(Vertex(Vec3::new(x, y, z), weights));
            floor = floor.min(z);
            top = top.max(z);
        }
        if top - floor < 0.0001 {
            return None;
        }
        let reorder = order.iter().copied().ne(0..order.len());
        for (name, clip) in &mut clips {
            if name.is_empty()
                || name.len() > 128
                || !(1.0..=120.).contains(&clip.fps)
                || clip.frames.is_empty()
                || clip.frames.len() > 7200
            {
                return None;
            }
            for frame in &mut clip.frames {
                if frame.len() != bones.len() || !frame.iter().flatten().copied().all(valid) {
                    return None;
                }
                if reorder {
                    *frame = order.iter().map(|&i| frame[i]).collect();
                }
            }
        }
        let sockets = ["Right", "Left"].map(|side| {
            ["HandLocator", "Hand", "ForeArm"]
                .iter()
                .find_map(|part| indices.get(&format!("{side}{part}")).copied())
        });
        let mesh = Mesh {
            vertices: points,
            faces,
            floor,
            scale: 1.8 / (top - floor),
        };
        Some(Self {
            joints,
            mesh,
            clips,
            sockets,
        })
    }
}

impl Clip {
    pub fn sample(&self, elapsed: f64, joints: &[Joint], pose: &mut [Affine3A]) {
        let t = (elapsed * f64::from(self.fps)).rem_euclid(self.frames.len() as f64);
        let i = t as usize;
        let a = &self.frames[i];
        let b = &self.frames[(i + 1) % self.frames.len()];
        // Blender stores three rows; glam takes columns including translation.
        let affine =
            |p: &Matrix| Affine3A::from_cols_array(&std::array::from_fn(|k| p[k % 3 * 4 + k / 3]));
        for ((dst, joint), (p, q)) in pose.iter_mut().zip(joints).zip(a.iter().zip(b)) {
            *dst =
                super::deform::between(affine(p), affine(q), joint.pivot.into(), t.fract() as f32);
        }
    }
}
