//! Opt-in local avatar. Blender bakes constraints into world-space skin matrices.
use crate::ytree_engine::PlayerAnimState;
use crate::ytree_engine::retarget::{self, Joint};
use mod_api::BlockEntityDrawContext;
use serde_json::Value;
use std::{collections::BTreeMap, io::Read, sync::Mutex};
const PATH: &str = "horizon-mods/.horizon-mod-data/ysm_models/blender.json";
const LIMIT: u64 = 32 * 1024 * 1024;
type Matrix = [f32; 12];
type Point = [f32; 3];
struct Vertex(Point, Vec<(usize, f32)>);
struct Avatar {
    joints: Vec<Joint>,
    vertices: Vec<Vertex>,
    faces: Vec<[usize; 4]>,
    clips: BTreeMap<String, (f32, Vec<Vec<Matrix>>)>,
    pose: Vec<Matrix>,
    points: Vec<Point>,
    floor: f32,
    scale: f32,
    manual: Option<String>,
    current: String,
    start: f64,
}
static ACTIVE: Mutex<Option<Avatar>> = Mutex::new(None);
fn valid(x: f32) -> bool {
    x.abs() <= 100000.
}
impl Avatar {
    fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > LIMIT as usize {
            return None;
        }
        let mut data: Value = serde_json::from_slice(bytes).ok()?;
        let mut bones = BTreeMap::new();
        for (i, b) in data["bones"].as_array()?.iter().enumerate() {
            if i >= 256 || bones.insert(b[0].as_str()?.to_owned(), i).is_some() {
                return None;
            }
        }
        let mut joints = Vec::new();
        for b in data["bones"].as_array()? {
            let parent = b[1].as_str()?;
            let parent = if parent.is_empty() {
                None
            } else {
                Some(*bones.get(parent)?)
            };
            let pivot: Point = serde_json::from_value(b[2].clone()).ok()?;
            if !pivot.into_iter().all(valid) {
                return None;
            }
            joints.push(Joint {
                name: b[0].as_str()?.to_owned(),
                parent,
                pivot,
            });
        }
        let mut vertices = Vec::new();
        let (mut floor, mut top) = (f32::INFINITY, f32::NEG_INFINITY);
        for v in data["vertices"].as_array()? {
            let (x, y, z, w): (f32, f32, f32, Vec<(String, f32)>) =
                serde_json::from_value(v.clone()).ok()?;
            if vertices.len() >= 30000
                || ![x, y, z].into_iter().all(valid)
                || w.is_empty()
                || w.len() > 4
            {
                return None;
            }
            let sum: f32 = w.iter().map(|p| p.1).sum();
            if !(0.00001..=4.).contains(&sum) {
                return None;
            }
            let mut weights = Vec::new();
            for (name, a) in w {
                if !(0.0..=1.).contains(&a) {
                    return None;
                }
                weights.push((*bones.get(&name)?, a / sum));
            }
            vertices.push(Vertex([x, y, z], weights));
            floor = floor.min(z);
            top = top.max(z);
        }
        let faces: Vec<[usize; 4]> = serde_json::from_value(data["triangles"].take()).ok()?;
        if top - floor < 0.0001
            || faces.is_empty()
            || faces.len() > 20000
            || faces
                .iter()
                .any(|f| f[3] > 0xffffff || f[..3].iter().any(|&i| i >= vertices.len()))
        {
            return None;
        }
        let mut clips = BTreeMap::new();
        if let Some(c) = data.get_mut("clips") {
            for (name, clip) in c.as_object_mut()? {
                let fps = clip["fps"].as_f64()? as f32;
                let frames: Vec<Vec<Matrix>> =
                    serde_json::from_value(clip["frames"].take()).ok()?;
                if name.is_empty()
                    || name.len() > 128
                    || clips.len() >= 256
                    || !(1.0..=120.).contains(&fps)
                    || frames.is_empty()
                    || frames.len() > 7200
                    || frames
                        .iter()
                        .any(|f| f.len() != bones.len() || !f.iter().flatten().copied().all(valid))
                {
                    return None;
                }
                clips.insert(name.clone(), (fps, frames));
            }
        }
        Some(Self {
            joints,
            points: vec![[0.; 3]; vertices.len()],
            vertices,
            faces,
            clips,
            pose: vec![[1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.]; bones.len()],
            floor,
            scale: 1.8 / (top - floor),
            manual: None,
            current: String::new(),
            start: 0.,
        })
    }
    fn sample(&mut self, state: &str, time: f64, pct: f32) {
        let key = self.manual.as_deref().unwrap_or(state);
        if let Some((name, (fps, frames))) = self
            .clips
            .get_key_value(key)
            .or_else(|| self.clips.get_key_value("idle"))
        {
            if &self.current != name || time < self.start {
                self.current.clone_from(name);
                self.start = time;
            }
            let t = ((time - self.start) * *fps as f64) % frames.len() as f64;
            let i = t as usize;
            for ((dst, a), b) in self
                .pose
                .iter_mut()
                .zip(&frames[i])
                .zip(&frames[(i + 1) % frames.len()])
            {
                for k in 0..12 {
                    dst[k] = a[k] + (b[k] - a[k]) * t.fract() as f32;
                }
            }
        } else if !self.current.is_empty() {
            self.current.clear();
            self.pose
                .fill([1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.]);
        }
        let s = self.scale * pct;
        for (out, Vertex([x, y, z], weights)) in self.points.iter_mut().zip(&self.vertices) {
            let mut p = [0.; 3];
            for &(id, w) in weights {
                for (q, r) in p.iter_mut().zip(self.pose[id].chunks_exact(4)) {
                    *q += w * (r[0] * x + r[1] * y + r[2] * z + r[3]);
                }
            }
            *out = [p[0] * s, (p[2] - self.floor) * s, -p[1] * s];
        }
    }
}
pub(crate) fn panel_select(index: Option<usize>) -> Result<(), String> {
    if ACTIVE.lock().map_err(|_| "播放器不可用")?.is_none() {
        return Ok(());
    }
    match index {
        Some(i) => command(&format!("ysm {}", i + 1)),
        None => command("auto"),
    }.map(|_| ())
}

pub fn command(arg: &str) -> Result<String, String> {
    let loaded = if arg == "load" {
        let mut bytes = Vec::new();
        std::fs::File::open(PATH)
            .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
            .map_err(|e| format!("{PATH}: {e}"))?;
        Some(Avatar::parse(&bytes).ok_or("模型格式或资源上限错误")?)
    } else {
        None
    };
    let mut slot = ACTIVE.lock().map_err(|_| "播放器不可用")?;
    if let Some(a) = loaded {
        let msg = format!(
            "Blender: {} vertices / {} triangles / {} clips",
            a.vertices.len(),
            a.faces.len(),
            a.clips.len()
        );
        *slot = Some(a);
        return Ok(msg);
    }
    if arg == "off" {
        *slot = None;
        return Ok("Blender OFF".into());
    }
    if arg.is_empty() {
        return Ok("/ysm_blender load | ysm <name> | list | play <name> | auto | off".into());
    }
    let a = slot.as_mut().ok_or("请先 /ysm_blender load")?;
    if let Some(query) = arg.strip_prefix("ysm ") {
        let trees = crate::ytree_engine::get_ytree_models(&crate::MODEL_SPECS);
        let idx = crate::PERSONA_IDX.load(std::sync::atomic::Ordering::Relaxed) as usize;
        let model = trees
            .get(idx)
            .and_then(Option::as_ref)
            .ok_or("YSM source unavailable")?;
        let (id, name) = model
            .find_animation(query)
            .ok_or("Unknown animation: /ysm_anims")?;
        let motion = retarget::bake(model, id, &a.joints)
            .ok_or("No usable rotation tracks or unsupported rig/duration")?;
        let key = "@ysm".to_string();
        a.clips.insert(key.clone(), (motion.fps, motion.frames));
        a.manual = Some(key);
        a.start = f64::INFINITY;
        return Ok(format!("YSM → Blender: {name} ({} joints)", motion.mapped));
    }
    if arg == "list" {
        return Ok(a.clips.keys().cloned().collect::<Vec<_>>().join(", "));
    }
    if arg == "auto" {
        a.manual = None;
    } else if let Some(name) = arg
        .strip_prefix("play ")
        .filter(|n| a.clips.contains_key(*n))
    {
        a.manual = Some(name.into());
    } else {
        return Err("未知命令或动作".into());
    }
    a.start = f64::INFINITY;
    Ok(format!("Blender: {arg}"))
}
fn state(s: &PlayerAnimState) -> &'static str {
    if s.sleeping {
        "sleep"
    } else if s.riding || s.in_boat {
        "ride"
    } else if s.swimming {
        "swim"
    } else if s.elytra_flying || s.creative_flying {
        "fly"
    } else if s.climbing {
        "climb"
    } else if s.main_swinging {
        "swing_mainhand"
    } else if s.off_swinging {
        "swing_offhand"
    } else if s.jumping {
        "jump"
    } else if s.crouching {
        "sneak"
    } else if s.moving && s.sprinting {
        "run"
    } else if s.moving {
        "walk"
    } else {
        "idle"
    }
}
pub fn draw(draw: &mut dyn BlockEntityDrawContext, s: &PlayerAnimState, pct: f32) -> bool {
    let Ok(mut slot) = ACTIVE.try_lock() else {
        return false;
    };
    let Some(a) = slot.as_mut() else { return false };
    a.sample(state(s), draw.animation_time() as f64 * 0.05, pct);
    for &[i, j, k, color] in &a.faces {
        let p = &a.points;
        if !draw.quad(
            "block/white_concrete",
            [p[i], p[j], p[k], p[k]],
            [7.9, 7.9, 8.1, 8.1],
            color as u32,
        ) {
            return false;
        }
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interpolation_and_bad_index() {
        let mut v = serde_json::json!({"vertices":[[0,0,0,[["B",1]]],[1,0,0,[["B",1]]],[0,0,1,[["B",1]]]],"bones":[["B","",[0,0,0]]],"triangles":[[0,1,2,0]],"clips":{"walk":{"fps":1,"frames":[[[1,0,0,0,0,1,0,0,0,0,1,0]],[[1,0,0,2,0,1,0,0,0,0,1,0]]]}}});
        let mut a = Avatar::parse(v.to_string().as_bytes()).unwrap();
        a.sample("walk", 0., 1.);
        a.sample("walk", 0.5, 1.);
        assert_eq!(a.points[2], [1.8, 1.8, 0.]);
        a.sample("idle", 1., 1.);
        assert_eq!(a.points[0], [0.; 3]);
        v["triangles"][0][0] = 3.into();
        assert!(Avatar::parse(v.to_string().as_bytes()).is_none());
    }
    #[test]
    #[ignore = "requires BLENDER_DEMO exported with --demo"]
    fn demo() {
        let mut a =
            Avatar::parse(&std::fs::read(std::env::var("BLENDER_DEMO").unwrap()).unwrap()).unwrap();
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
            let (fps, f) = &a.clips[key];
            let n = f.len();
            let fps = *fps as f64;
            a.sample(key, 0., 1.);
            let first = a.points.clone();
            let mut changed = false;
            for i in 1..n {
                a.sample(key, i as f64 / fps, 1.);
                assert!(
                    a.points
                        .iter()
                        .flatten()
                        .all(|x| x.is_finite() && x.abs() < 10.)
                );
                changed |= first != a.points;
            }
            assert!(changed, "static {key}");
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
        let count = a.faces.len();
        *ACTIVE.lock().unwrap() = Some(a);
        let mut sink = Sink(0, true);
        let s = PlayerAnimState {
            moving: true,
            sprinting: true,
            ..Default::default()
        };
        assert!(draw(&mut sink, &s, 1.));
        assert_eq!(sink.0, count);
        assert_eq!(ACTIVE.lock().unwrap().as_ref().unwrap().current, "run");
        sink.1 = false;
        assert!(!draw(&mut sink, &s, 1.));
        assert_eq!(sink.0, count + 1);
        command("off").unwrap();
        assert!(!draw(&mut sink, &s, 1.));
    }
}
