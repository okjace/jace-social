//! Animations: short (120-200 ms), driven by time, and only while something moves. Each helper
//! asks egui for the next frame only until its animation ends, so an idle app draws nothing, and
//! with motion off (your setting, your account's "reduce motion" or the computer's) every helper
//! returns the end state straight away.

use eframe::egui::{self, Context, Id, LayerId, Rect, emath::TSTransform};

/// Hover and press fades.
pub const FAST: f32 = 0.12;
/// Things appearing: messages, windows, badges, switching views.
pub const NORMAL: f32 = 0.18;

const KEY: &str = "motion-on";

pub fn on(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(Id::new(KEY))).unwrap_or(true)
}

/// Turn motion on or off (egui's own fades of windows and menus follow).
pub fn set(ctx: &Context, on: bool) {
    if ctx.data(|d| d.get_temp::<bool>(Id::new(KEY))) == Some(on) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(Id::new(KEY), on));
    ctx.all_styles_mut(|s| {
        s.animation_time = if on { NORMAL * 0.8 } else { 0.0 };
        s.scroll_animation = if on { egui::style::ScrollAnimation::duration(0.22) } else { egui::style::ScrollAnimation::none() };
    });
}

/// 0 → 1 as `on` turns true, back as it turns false (hover, press, selection).
pub fn fade(ctx: &Context, id: Id, on: bool) -> f32 {
    if !self::on(ctx) {
        return if on { 1.0 } else { 0.0 };
    }
    ctx.animate_bool_with_time(id, on, FAST)
}

/// A number gliding to `target`.
pub fn glide(ctx: &Context, id: Id, target: f32, secs: f32) -> f32 {
    if !on(ctx) {
        return target;
    }
    ctx.animate_value_with_time(id, target, secs)
}

/// How far an animation that started at `start` (egui time) is: 0 → 1, eased.
pub fn since(ctx: &Context, start: f64, secs: f32) -> f32 {
    if !on(ctx) {
        return 1.0;
    }
    let now = ctx.input(|i| i.time);
    let t = ((now - start) as f32 / secs).clamp(0.0, 1.0);
    if t < 1.0 {
        ctx.request_repaint();
    }
    egui::emath::easing::cubic_out(t)
}

/// A badge's scale: it pops when its number goes up.
pub fn pop(ctx: &Context, id: Id, n: u32) -> f32 {
    let now = ctx.input(|i| i.time);
    let (last, at) = ctx.data(|d| d.get_temp::<(u32, f64)>(id)).unwrap_or((n, f64::MIN));
    let at = if n > last { now } else { at };
    if n != last || at == now {
        ctx.data_mut(|d| d.insert_temp(id, (n, at)));
    }
    if at == f64::MIN {
        return 1.0;
    }
    let p = since(ctx, at, NORMAL * 1.3);
    // up to 1.35x, back to 1
    1.0 + 0.35 * (1.0 - p) * (p * 4.0).min(1.0)
}

/// Since when `key` has been showing (egui time), counting from the frame it appeared.
pub fn shown_since(ctx: &Context, id: Id) -> f64 {
    let (pass, now) = (ctx.cumulative_pass_nr(), ctx.input(|i| i.time));
    let (last, at) = ctx.data(|d| d.get_temp::<(u64, f64)>(id)).unwrap_or((0, now));
    let at = if last + 1 < pass { now } else { at };
    ctx.data_mut(|d| d.insert_temp(id, (pass, at)));
    at
}

/// A modal window grows from 96 % as it opens: call this each frame before showing it.
pub fn grow_modal(ctx: &Context, id: Id) {
    let rect = ctx.memory(|m| m.area_rect(id)).unwrap_or_else(|| Rect::from_center_size(ctx.content_rect().center(), egui::Vec2::ZERO));
    grow_in(ctx, LayerId::new(egui::Order::Foreground, id), rect);
}

/// A layer grows from 96 % as it appears (call every frame it's shown, with its rect).
pub fn grow_in(ctx: &Context, layer: LayerId, rect: Rect) {
    let at = shown_since(ctx, layer.id.with("grow"));
    let p = since(ctx, at, NORMAL);
    let t = if p >= 1.0 {
        TSTransform::IDENTITY
    } else {
        let s = 0.96 + 0.04 * p;
        TSTransform::new(rect.center().to_vec2() * (1.0 - s), s)
    };
    ctx.set_transform_layer(layer, t);
}

/// The computer's "reduce motion" setting, where it can be read.
pub fn os_reduces_motion() -> bool {
    #[cfg(target_os = "linux")]
    {
        // GNOME (and others using its settings): enable-animations; KDE: AnimationDurationFactor=0
        let gnome = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
            .stderr(std::process::Stdio::null())
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "false")
            .unwrap_or(false);
        let kde = directories::BaseDirs::new()
            .and_then(|b| std::fs::read_to_string(b.config_dir().join("kdeglobals")).ok())
            .is_some_and(|s| s.lines().any(|l| l.replace(' ', "") == "AnimationDurationFactor=0"));
        gnome || kde
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
        let mut on: i32 = 1;
        let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as *mut _, 0) };
        ok != 0 && on == 0
    }
    #[cfg(target_os = "macos")]
    {
        use objc2::msg_send;
        use objc2::runtime::{AnyClass, AnyObject};
        unsafe {
            let Some(cls) = AnyClass::get(c"NSWorkspace") else { return false };
            let ws: *mut AnyObject = msg_send![cls, sharedWorkspace];
            if ws.is_null() {
                return false;
            }
            let b: bool = msg_send![&*ws, accessibilityDisplayShouldReduceMotion];
            b
        }
    }
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    {
        false
    }
}

// ------------------------------------------------------------------- measuring (JACE_FRAMES=1)

static FRAMES: parking_lot::Mutex<Vec<f32>> = parking_lot::Mutex::new(Vec::new());

pub fn record_frame(cpu: f32) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("JACE_FRAMES").is_some()) {
        FRAMES.lock().push(cpu);
    }
}

/// Frames drawn so far and their CPU time: count, mean, 95th percentile, worst (ms).
pub fn frame_stats() -> Option<String> {
    let mut v = FRAMES.lock().clone();
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    let p95 = v[(v.len() * 95 / 100).min(v.len() - 1)];
    Some(format!("frames {} cpu mean {:.2} ms p95 {:.2} ms max {:.2} ms", v.len(), mean * 1000.0, p95 * 1000.0, v[v.len() - 1] * 1000.0))
}
