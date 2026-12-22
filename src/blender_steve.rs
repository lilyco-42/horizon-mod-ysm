//! Opt-in avatar: Blender geometry, one shared YSM action selection and live skinning.
mod asset;
mod deform;
mod player;
#[cfg(test)]
mod tests;

use crate::ytree_engine::{
    self, PlayerAnimState, PlayerFrame, YTreeModel,
    retarget::{Binding, Joint},
};
use crate::{GESTURE_IDX, MODEL_SPECS, NAMED_ANIM_IDX, NAMED_ANIM_LABEL, PERSONA_IDX};
use asset::Asset;
use glam::Affine3A;
use mod_api::{BlockEntityDrawContext, ItemStack};
use player::Playback;
use std::{
    io::Read,
    sync::{Mutex, atomic::Ordering::Relaxed},
};

const PATH: &str = "player_models/blender.json";
// The original path is readable, but is over the launcher settings snapshot limit.
const LEGACY_PATH: &str = "horizon-mods/.horizon-mod-data/ysm_models/blender.json";
const LIMIT: u64 = 32 * 1024 * 1024;
struct Skin {
    palette: Vec<Option<deform::Rigid>>,
    pose: Vec<Affine3A>,
    points: Vec<[f32; 3]>,
}
struct Bridge {
    source: &'static YTreeModel,
    binding: Binding,
}
struct Avatar {
    asset: Asset,
    skin: Skin,
    play: Playback,
    bridge: Option<Bridge>,
}
#[derive(Clone, Copy)]
pub(crate) struct Live<'a> {
    pub frame: PlayerFrame<'a>,
    pub source: Option<&'static YTreeModel>,
    pub named: Option<usize>,
    pub stacks: [Option<&'a ItemStack>; 2],
}

static ACTIVE: Mutex<Option<Avatar>> = Mutex::new(None);
fn source() -> Option<&'static YTreeModel> {
    let idx = PERSONA_IDX.load(Relaxed) as usize % MODEL_SPECS.len();
    ytree_engine::get_ytree_models(&MODEL_SPECS)
        .get(idx)?
        .as_ref()
}

fn publish(named: Option<(usize, &str)>, gesture: usize) {
    ytree_engine::reset_preview();
    if let Ok(mut label) = NAMED_ANIM_LABEL.get_or_init(Mutex::default).lock() {
        label.clear();
        if let Some((_, name)) = named {
            label.push_str(name);
        }
    }
    NAMED_ANIM_IDX.store(named.map_or(u32::MAX, |(i, _)| i as u32), Relaxed);
    GESTURE_IDX.store(gesture as u32, Relaxed);
}

pub(crate) fn resume(gesture: usize) {
    if let Ok(mut slot) = ACTIVE.lock()
        && let Some(a) = slot.as_mut()
    {
        a.play = Playback::default();
    }
    publish(None, gesture);
}

/// GUI, /ysm_play, /ysm_action and /ysm_blender ysm all use this transaction.
/// Failure leaves the last playable selection intact.
pub(crate) fn select(i: usize) -> Result<String, String> {
    let src = source().ok_or("当前动作源不可用")?;
    let name = src.animation_name(i).ok_or("动作编号无效")?;
    let mut active = ACTIVE.lock().map_err(|_| "播放器不可用")?;
    let mut message = format!("#{}: {name}", i + 1);
    if src.is_water_fallback(i) {
        message.push_str(" · 内置水中动作");
    }
    if let Some(a) = active.as_mut() {
        a.bind(src);
        let c = a
            .bridge
            .as_ref()
            .and_then(|b| b.binding.clips.get(i))
            .ok_or("动作未载入")?;
        if c.bound == 0 {
            if !a.asset.clips.contains_key(name) {
                return Err("此动作无可绑定轨道，已保留原动作".into());
            }
            a.play = Playback {
                native: Some(name.into()),
                ..Playback::default()
            };
            message.push_str(" · Blender 同名动作");
        } else {
            a.play = Playback::default();
            let label = if src.is_water_fallback(i) {
                "绑定"
            } else {
                "源轨道"
            };
            message.push_str(&format!(" · {label} {}/{}", c.bound, c.active));
        }
    }
    publish(Some((i, name)), 0);
    Ok(message)
}

pub(crate) fn native_selected() -> bool {
    ACTIVE
        .lock()
        .is_ok_and(|s| s.as_ref().is_some_and(|a| a.play.native.is_some()))
}

pub(crate) fn status() -> Option<String> {
    let slot = ACTIVE.lock().ok()?;
    let a = slot.as_ref()?;
    let id = NAMED_ANIM_IDX.load(Relaxed) as usize;
    let name = if a.play.current.is_empty() {
        "…"
    } else {
        a.play.current.as_str()
    };
    let mode = if !a.play.borrowed {
        if a.play.native.is_some() {
            "Blender".into()
        } else {
            "自动 · 本地".into()
        }
    } else if a
        .bridge
        .as_ref()
        .is_some_and(|b| b.source.is_builtin_motion(name))
    {
        if id == u32::MAX as usize {
            "自动 · 内置".into()
        } else {
            "内置".into()
        }
    } else if let Some(c) = a.bridge.as_ref().and_then(|b| b.binding.clips.get(id)) {
        format!("源轨道 {}/{}", c.bound, c.active)
    } else if name.starts_with("extra") {
        "YSM · G".into()
    } else {
        "自动 · YSM".into()
    };
    let held = a.play.borrowed
        && a.bridge
            .as_ref()
            .is_some_and(|b| b.source.holding(id, a.play.clock.elapsed));
    let clock = if held {
        "末帧保持".into()
    } else {
        format!("{:.1}s", a.play.clock.elapsed)
    };
    Some(format!("{mode} · {name} · {clock}"))
}

pub fn command(arg: &str) -> Result<String, String> {
    if arg.is_empty() {
        return Ok(
            "/ysm_blender load | ysm <name> | list | status | audit | play <name> | auto | off"
                .into(),
        );
    }
    if arg == "load" {
        let mut bytes = Vec::new();
        let path = if std::path::Path::new(PATH)
            .try_exists()
            .map_err(|e| format!("{PATH}: {e}"))?
        {
            PATH
        } else if std::path::Path::new(LEGACY_PATH).is_file() {
            LEGACY_PATH
        } else {
            PATH
        };
        std::fs::File::open(path)
            .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
            .map_err(|e| format!("{path}: {e}"))?;
        let a = Avatar::parse(&bytes).ok_or("模型格式或资源上限错误")?;
        let msg = format!(
            "Blender: {} 骨骼 / {} 顶点 / {} 三角形 / {} 本地动作",
            a.asset.joints.len(),
            a.asset.mesh.vertices.len(),
            a.asset.mesh.faces.len(),
            a.asset.clips.len()
        );
        *ACTIVE.lock().map_err(|_| "播放器不可用")? = Some(a);
        publish(None, 0);
        return Ok(msg);
    }
    if arg == "off" {
        *ACTIVE.lock().map_err(|_| "播放器不可用")? = None;
        publish(None, 0);
        return Ok("Blender OFF".into());
    }
    if arg == "status" {
        return status().ok_or("请先 /ysm_blender load".into());
    }
    let mut slot = ACTIVE.lock().map_err(|_| "播放器不可用")?;
    let a = slot.as_mut().ok_or("请先 /ysm_blender load")?;
    if arg == "audit" {
        let src = source().ok_or("当前动作源不可用")?;
        a.bind(src);
        let clips = &a.bridge.as_ref().ok_or("动作未载入")?.binding.clips;
        let added = clips.len() - src.authored_count();
        let clips = &clips[..src.authored_count()];
        let available = clips.iter().filter(|c| c.bound > 0).count();
        let complete = clips
            .iter()
            .filter(|c| c.bound > 0 && c.bound == c.active)
            .count();
        let tracks: usize = clips.iter().map(|c| c.active).sum();
        let bound: usize = clips.iter().map(|c| c.bound).sum();
        return Ok(format!(
            "{} 骨骼 · 有绑定 {available}/{} · 全轨匹配 {complete} · 源轨道 {bound}/{tracks} · 补充 {added}",
            a.asset.joints.len(),
            clips.len()
        ));
    }
    if let Some(q) = arg.strip_prefix("ysm ") {
        drop(slot);
        let (i, _) = source()
            .and_then(|m| m.find_animation(q))
            .ok_or("未知动作: /ysm_anims")?;
        return select(i);
    }
    if arg == "list" {
        return Ok(a.asset.clips.keys().cloned().collect::<Vec<_>>().join(", "));
    }
    if arg == "auto" {
        a.play = Playback::default();
    } else if let Some(n) = arg
        .strip_prefix("play ")
        .filter(|n| a.asset.clips.contains_key(*n))
    {
        a.play = Playback {
            native: Some(n.into()),
            ..Playback::default()
        };
    } else {
        return Err("未知命令或动作".into());
    }
    publish(None, 0);
    Ok(format!("Blender: {arg}"))
}

pub fn draw(draw: &mut dyn BlockEntityDrawContext, live: Live<'_>, pct: f32) -> bool {
    let Ok(mut slot) = ACTIVE.lock() else {
        return false;
    };
    let Some(a) = slot.as_mut() else {
        return false;
    };
    let (state, borrowed) = a.sample(live, draw.animation_time() * 0.05, pct);
    // Manual inspection on land uses the standing camera, 1.22 blocks
    // above the swim camera. Frame the whole stroke (including held items)
    // without changing the pose matrices, player position or swim height.
    let preview = state == "custom" && a.play.current == "swim" && !live.frame.st.swimming;
    if preview {
        draw.push();
        draw.translate([0., 0.65, 0.]);
    }
    for &[i, j, k, color] in &a.asset.mesh.faces {
        let p = &a.skin.points;
        if !draw.quad(
            "block/white_concrete",
            [p[i], p[j], p[k], p[k]],
            [7.9, 7.9, 8.1, 8.1],
            color as u32,
        ) {
            if preview {
                draw.pop();
            }
            return false;
        }
    }
    if live.stacks.iter().any(Option::is_some) {
        let binding = a.bridge.as_ref().filter(|_| borrowed).map(|b| &b.binding);
        let grips = a.skin.grips(&a.asset, binding, pct);
        ytree_engine::draw_hands(draw, live.stacks, grips, state == "extra8/mace_twirl");
    }
    if preview {
        draw.pop();
    }
    crate::LIVE_STATE_IDX.store(crate::state_name_to_idx(state), Relaxed);
    true
}

fn player_state(s: &PlayerAnimState) -> &'static str {
    if s.sleeping {
        "sleep"
    } else if s.riding || s.in_boat {
        "ride"
    } else if s.elytra_flying || s.creative_flying {
        "fly"
    } else if s.swimming {
        "swim"
    } else if s.in_water {
        "swim_stand"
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
