//! Java-YSM-style In-Game Model & Animation Quick Preview GUI Panel!
//! Opens via `O` key or `/ysm_gui` over the live world with automatic `ThirdPersonFront` 3D preview.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use mod_api::{
    CameraType, ClientHost, DrawContext, ScreenMouseButtonPressedPreEvent,
    ScreenMouseScrolledPreEvent, ScreenRenderPostEvent,
};

use crate::{
    GESTURE_IDX, ID, MODEL_SPECS, NAMED_ANIM_IDX, PERSONA_IDX, PERSONAS, blender_steve,
    sync_state_to_disk, ytree_engine,
};

static NOTICE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn notice(message: Option<String>) {
    if let Ok(mut slot) = NOTICE.lock() {
        *slot = message;
    }
}

static CLOSE: AtomicBool = AtomicBool::new(false);
static ANIM_SCROLL: AtomicUsize = AtomicUsize::new(0);
static REVEAL_SELECTION: AtomicBool = AtomicBool::new(false);
static PREV_CAMERA: AtomicU32 = AtomicU32::new(0); // 0=First, 1=ThirdBack, 2=ThirdFront

const MARGIN: f32 = 10.0;
const TOP: f32 = 30.0;

struct Layout {
    left_w: f32,
    right_w: f32,
    row_h: f32,
    rx: f32,
}
fn layout(sw: f32, sh: f32) -> Layout {
    let left_w = (sw * 0.31).min(165.0);
    let right_w = (sw * 0.34).min(185.0);
    Layout {
        left_w,
        right_w,
        row_h: row_height(sh),
        rx: sw - MARGIN - right_w,
    }
}
fn row_height(sh: f32) -> f32 {
    ((sh - 102.0) / 12.0).floor().clamp(13.0, 18.0)
}

fn fit(draw: &dyn DrawContext, label: &str, width: f32) -> String {
    if draw.text_width(label) <= width {
        return label.into();
    }
    let mut text = String::new();
    let mut remaining = width - draw.text_width("…");
    for ch in label.chars() {
        remaining -= draw.text_width(ch.encode_utf8(&mut [0; 4]));
        if remaining < 0.0 {
            break;
        }
        text.push(ch);
    }
    text.push('…');
    text
}

fn cam_to_u32(c: CameraType) -> u32 {
    match c {
        CameraType::FirstPerson => 0,
        CameraType::ThirdPersonBack => 1,
        CameraType::ThirdPersonFront => 2,
    }
}

fn u32_to_cam(v: u32) -> CameraType {
    match v {
        1 => CameraType::ThirdPersonBack,
        2 => CameraType::ThirdPersonFront,
        _ => CameraType::FirstPerson,
    }
}

pub fn open_ysm_gui(host: &mut dyn ClientHost) -> bool {
    if host.mod_screen() == Some(ID) {
        host.mod_screen_close(ID);
        return false;
    }
    PREV_CAMERA.store(cam_to_u32(host.camera_type()), Ordering::Relaxed);
    if host.mod_screen_open(ID) {
        host.set_camera_type(CameraType::ThirdPersonFront);
        notice(None);
        ANIM_SCROLL.store(0, Ordering::Relaxed);
        REVEAL_SELECTION.store(true, Ordering::Relaxed);
        true
    } else {
        false
    }
}

pub fn flush_close(host: &mut dyn ClientHost) {
    if CLOSE.swap(false, Ordering::Relaxed) && host.mod_screen() == Some(ID) {
        host.mod_screen_close(ID);
    }
}

pub fn on_screen_closing(host: &dyn ClientHost) {
    CLOSE.store(false, Ordering::Relaxed);
    if host.mod_screen() == Some(ID) {
        let prev = u32_to_cam(PREV_CAMERA.load(Ordering::Relaxed));
        host.set_camera_type(prev);
    }
}

fn hit(mx: f32, my: f32, r: [f32; 4]) -> bool {
    mx >= r[0] && mx <= r[0] + r[2] && my >= r[1] && my <= r[1] + r[3]
}

fn visible_rows(sh: f32) -> usize {
    let row_h = row_height(sh);
    ((sh - 102.0 - row_h) / row_h).floor().max(1.0) as usize
}

pub fn render_ysm_gui(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
    if host.mod_screen() != Some(ID) {
        return;
    }
    let sw = event.screen.rect[2];
    let sh = event.screen.rect[3];
    let [mx, my] = event.screen.mouse;
    let Layout {
        left_w,
        right_w,
        row_h,
        rx,
    } = layout(sw, sh);
    let draw: &mut dyn DrawContext = &mut *event.draw;

    let p_idx = PERSONA_IDX.load(Ordering::Relaxed) as usize % PERSONAS.len();
    let named_raw = NAMED_ANIM_IDX.load(Ordering::Relaxed);
    let ytrees = ytree_engine::get_ytree_models(&MODEL_SPECS);
    let source = ytrees.get(p_idx % ytrees.len()).and_then(|m| m.as_ref());
    let anims: Vec<&str> = source
        .map(|m| m.playable_names())
        .unwrap_or_default();

    // === LEFT PANEL: 3D Model Selector ===
    let lx = MARGIN;
    let ly = TOP;
    let lh = sh - TOP - MARGIN;
    draw.fill([lx, ly, left_w, lh], 0xCC0E_121B);
    draw.fill([lx, ly, left_w, 2.0], 0xFF38_BDF8);
    let status = blender_steve::status();
    let tr = |key: &str, fallback: &str| {
        host.translate(&format!("ysm_models.panel.{key}"))
            .unwrap_or_else(|| fallback.into())
    };
    let (title, tip) = if status.is_some() {
        (
            tr("source", "Blender · YSM 动作源"),
            tr("keep", "切换来源，保留外观"),
        )
    } else {
        (
            tr("preview", "YSM 3D 模型预览"),
            tr("switch", "点击切换实时预览"),
        )
    };
    draw.text(
        &fit(draw, &title, left_w - 14.),
        [lx + 8.0, ly + 8.0],
        0xFFFF_D700,
        true,
    );
    draw.text(
        &fit(draw, &tip, left_w - 14.),
        [lx + 8.0, ly + 20.0],
        0xFF94_A3B8,
        false,
    );

    let mut cy = ly + 36.0;
    for (i, spec) in PERSONAS.iter().enumerate() {
        let rect = [lx + 6.0, cy, left_w - 12.0, row_h - 2.0];
        let active = i == p_idx;
        let hovered = hit(mx, my, rect);
        let bg = if active {
            0xDD1E_3A5F
        } else if hovered {
            0xBB25_2E42
        } else {
            0x8816_1B26
        };
        draw.fill(rect, bg);
        if active {
            draw.fill(
                [rect[0], rect[1], 3.0, rect[3]],
                0xFF00_0000 | spec.primary_rgb,
            );
        }
        let color = if active { 0xFFFF_F59D } else { 0xFFE2_E8F0 };
        let text = fit(draw, spec.short_title, left_w - 22.);
        draw.text(
            &text,
            [rect[0] + 6.0, rect[1] + (row_h - 10.) * 0.5],
            color,
            active,
        );
        cy += row_h;
    }

    // === RIGHT PANEL: Full YAN2 Animation Quick Preview ===
    let ry = TOP;
    let rh = lh;
    draw.fill([rx, ry, right_w, rh], 0xCC0E_121B);
    draw.fill([rx, ry, right_w, 2.0], 0xFFA8_55F7);
    let title = format!("{} · {}", tr("library", "动作库"), anims.len());
    draw.text(&title, [rx + 8.0, ry + 8.0], 0xFFFF_D700, true);
    draw.text(
        &fit(draw, &tr("play", "滚轮翻页 · 点击播放"), right_w - 14.),
        [rx + 8.0, ry + 20.0],
        0xFF94_A3B8,
        false,
    );

    // Top action bar: [恢复自动] button
    let auto_rect = [rx + 6.0, ry + 34.0, right_w - 12.0, row_h - 2.0];
    let is_auto = named_raw == u32::MAX
        && GESTURE_IDX.load(Ordering::Relaxed) == 0
        && !blender_steve::native_selected();
    let auto_bg = if is_auto {
        0xDD14_532D
    } else if hit(mx, my, auto_rect) {
        0xCC1E_40AF
    } else {
        0xAA1F_2937
    };
    draw.fill(auto_rect, auto_bg);
    draw.text(
        &fit(
            draw,
            &if is_auto {
                tr("active", "自动动作已启用")
            } else {
                tr("auto", "恢复自动动作")
            },
            right_w - 22.,
        ),
        [auto_rect[0] + 6.0, auto_rect[1] + (row_h - 10.) * 0.5],
        0xFF86_EFAC,
        true,
    );

    let max_vis = visible_rows(sh);
    let max_scroll = anims.len().saturating_sub(max_vis);
    // Wait for the real screen height before revealing a command selection.
    // Leave the first page intact if the active row is already visible.
    let scroll = if REVEAL_SELECTION.swap(false, Ordering::Relaxed)
        && (named_raw as usize) < anims.len()
    {
        (named_raw as usize + 1).saturating_sub(max_vis)
    } else {
        ANIM_SCROLL.load(Ordering::Relaxed).min(max_scroll)
    };
    ANIM_SCROLL.store(scroll, Ordering::Relaxed);

    let list_y = ry + 34.0 + row_h + 4.0;
    for row in 0..max_vis {
        let idx = scroll + row;
        let Some(&name) = anims.get(idx) else { break };
        let rect = [
            rx + 6.0,
            list_y + row as f32 * row_h,
            right_w - 12.0,
            row_h - 2.0,
        ];
        let active = named_raw as usize == idx;
        let hovered = hit(mx, my, rect);
        let bg = if active {
            0xDD58_1C87
        } else if hovered {
            0xBB2D_3748
        } else {
            0x8816_1B26
        };
        draw.fill(rect, bg);
        if active {
            draw.fill([rect[0], rect[1], 3.0, rect[3]], 0xFFE8_79F9);
        }
        let label = if source.is_some_and(|m| m.is_water_fallback(idx)) {
            format!("{}. {} · {}", idx + 1, name, tr("builtin", "内置"))
        } else {
            format!("{}. {}", idx + 1, name)
        };
        let color = if active { 0xFFFF_F59D } else { 0xFFE2_E8F0 };
        let text = fit(draw, &label, right_w - 22.);
        draw.text(
            &text,
            [rect[0] + 6.0, rect[1] + (row_h - 10.) * 0.5],
            color,
            active,
        );
    }

    // Footer pagination info
    let foot_y = ry + rh - 18.0;
    let page_info = format!(
        "{}–{} / {}",
        if anims.is_empty() { 0 } else { scroll + 1 },
        (scroll + max_vis).min(anims.len()),
        anims.len()
    );
    draw.text(&page_info, [rx + 8.0, foot_y], 0xFF94_A3B8, false);

    // Keep the binding readout off the feet and hotbar.
    let bar_w = (sw - MARGIN * 2.).min(300.);
    let bar_x = (sw - bar_w) * 0.5;
    let bar_y = 6.0;
    draw.fill([bar_x, bar_y, bar_w, 18.0], 0xBB0E_121B);
    let warning = NOTICE.lock().ok().and_then(|s| s.clone());
    let color = if warning.is_some() {
        0xFFFF_B4A1
    } else {
        0xFFE0_F2FE
    };
    let hint = warning
        .or(status)
        .unwrap_or_else(|| tr("close", "按 O 或 ESC 关闭预览"));
    let hint = fit(draw, &hint, bar_w - 14.);
    draw.text(
        &hint,
        [(sw - draw.text_width(&hint)) * 0.5, bar_y + 5.0],
        color,
        true,
    );
}

/// Screen keys go through the screen hook, not the in-game key mapping.
/// Closing is deferred to a mutable client hook (the key hook is read-only).
pub fn key_pressed(key: &str, repeat: bool, height: f32) -> bool {
    match key {
        "key.keyboard.o" => {
            if !repeat {
                CLOSE.store(true, Ordering::Relaxed);
            }
            return true;
        }
        "key.keyboard.home" => {
            blender_steve::resume(0);
            notice(None);
            ANIM_SCROLL.store(0, Ordering::Relaxed);
            return true;
        }
        "key.keyboard.up" | "key.keyboard.down" | "key.keyboard.enter" | "key.keyboard.end" => {}
        _ => return false,
    }
    let p = PERSONA_IDX.load(Ordering::Relaxed) as usize % PERSONAS.len();
    let Some(Some(src)) = ytree_engine::get_ytree_models(&MODEL_SPECS).get(p) else {
        return false;
    };
    let total = src.playable_names().len();
    if total == 0 {
        return false;
    }
    let id = NAMED_ANIM_IDX.load(Ordering::Relaxed) as usize;
    let from = ANIM_SCROLL.load(Ordering::Relaxed);
    let rows = visible_rows(height);
    let next = match key {
        "key.keyboard.end" => total - 1,
        _ if id >= total => from.min(total - 1),
        "key.keyboard.up" => id.saturating_sub(1),
        "key.keyboard.down" => (id + 1).min(total - 1),
        _ => id,
    };
    let scroll = from.clamp((next + 1).saturating_sub(rows), next);
    ANIM_SCROLL.store(scroll, Ordering::Relaxed);
    notice(blender_steve::select(next).err());
    true
}

pub fn handle_mouse_click(
    host: &dyn ClientHost,
    event: &mut ScreenMouseButtonPressedPreEvent<'_>,
) -> bool {
    if host.mod_screen() != Some(ID) || event.button != 0 {
        return false;
    }
    let sw = event.screen.rect[2];
    let sh = event.screen.rect[3];
    let [mx, my] = event.screen.mouse;
    let Layout {
        left_w,
        right_w,
        row_h,
        rx,
    } = layout(sw, sh);

    // Check left model list
    let lx = MARGIN;
    let mut cy = TOP + 36.0;
    for i in 0..PERSONAS.len() {
        let rect = [lx + 6.0, cy, left_w - 12.0, row_h - 2.0];
        if hit(mx, my, rect) {
            PERSONA_IDX.store(i as u32, Ordering::Relaxed);
            blender_steve::resume(0);
            notice(None);
            ANIM_SCROLL.store(0, Ordering::Relaxed);
            sync_state_to_disk(i, 0);
            event.cancelled = true;
            return true;
        }
        cy += row_h;
    }

    // Check right animation panel
    let auto_rect = [rx + 6.0, TOP + 34.0, right_w - 12.0, row_h - 2.0];
    if hit(mx, my, auto_rect) {
        blender_steve::resume(0);
        notice(None);
        sync_state_to_disk(PERSONA_IDX.load(Ordering::Relaxed) as usize, 0);
        event.cancelled = true;
        return true;
    }

    let p_idx = PERSONA_IDX.load(Ordering::Relaxed) as usize % PERSONAS.len();
    let ytrees = ytree_engine::get_ytree_models(&MODEL_SPECS);
    let source = ytrees.get(p_idx % ytrees.len()).and_then(|m| m.as_ref());
    let anims: Vec<&str> = source
        .map(|m| m.playable_names())
        .unwrap_or_default();

    let max_vis = visible_rows(sh);
    let scroll = ANIM_SCROLL.load(Ordering::Relaxed);
    let list_y = TOP + 34.0 + row_h + 4.0;
    for row in 0..max_vis {
        let idx = scroll + row;
        if idx >= anims.len() {
            break;
        }
        let rect = [
            rx + 6.0,
            list_y + row as f32 * row_h,
            right_w - 12.0,
            row_h - 2.0,
        ];
        if hit(mx, my, rect) {
            notice(blender_steve::select(idx).err());
            event.cancelled = true;
            return true;
        }
    }

    false
}

pub fn handle_mouse_scroll(
    host: &dyn ClientHost,
    event: &mut ScreenMouseScrolledPreEvent<'_>,
) -> bool {
    if host.mod_screen() != Some(ID) {
        return false;
    }
    let sh = event.screen.rect[3];
    let p_idx = PERSONA_IDX.load(Ordering::Relaxed) as usize % PERSONAS.len();
    let ytrees = ytree_engine::get_ytree_models(&MODEL_SPECS);
    let total = ytrees
        .get(p_idx % ytrees.len())
        .and_then(|m| m.as_ref())
        .map(|m| m.playable_names().len())
        .unwrap_or(0);
    let max_vis = visible_rows(sh);
    let max_scroll = total.saturating_sub(max_vis);
    let cur = ANIM_SCROLL.load(Ordering::Relaxed);
    let next = if event.scroll[1] < 0.0 {
        (cur + 3).min(max_scroll)
    } else if event.scroll[1] > 0.0 {
        cur.saturating_sub(3)
    } else {
        cur
    };
    ANIM_SCROLL.store(next, Ordering::Relaxed);
    event.cancelled = true;
    true
}
