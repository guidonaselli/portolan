//! Motion tokens: one ease-out curve, short durations, and everything collapses to a single frame when the system asks for reduced motion.
use eframe::egui::{self, Id};
use std::sync::atomic::{AtomicBool, Ordering};

static REDUCED: AtomicBool = AtomicBool::new(false);

pub fn set_reduced(v: bool) {
    REDUCED.store(v, Ordering::Relaxed);
}

pub fn reduced() -> bool {
    REDUCED.load(Ordering::Relaxed)
}

/// Windows "Show animations in Windows" off means reduced motion
#[cfg(windows)]
pub fn system_prefers_reduced() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
    let mut on: i32 = 1;
    // SAFETY: the pointer is a valid i32 the call fills in
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as *mut _, 0) };
    ok != 0 && on == 0
}

#[cfg(not(windows))]
pub fn system_prefers_reduced() -> bool {
    false
}

/// cubic-bezier(.23, 1, .32, 1): fast start, long settle
pub fn out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let (x1, y1, x2, y2) = (0.23f32, 1.0f32, 0.32f32, 1.0f32);
    let bez = |a: f32, b: f32, s: f32| 3.0 * a * (1.0 - s).powi(2) * s + 3.0 * b * (1.0 - s) * s * s + s.powi(3);
    let mut s = t;
    for _ in 0..8 {
        let x = bez(x1, x2, s) - t;
        let dx = 3.0 * x1 * (1.0 - s).powi(2) + 6.0 * (x2 - x1) * (1.0 - s) * s + 3.0 * (1.0 - x2) * s * s;
        if dx.abs() < 1e-5 {
            break;
        }
        s = (s - x / dx).clamp(0.0, 1.0);
    }
    bez(y1, y2, s)
}

fn secs(s: f32) -> f32 {
    if reduced() { 0.001 } else { s }
}

/// 0..1 following `on`, eased
pub fn flag(ctx: &egui::Context, id: Id, on: bool, duration: f32) -> f32 {
    // the stored value stays linear so a reversal mid-flight continues from where it is; the curve is applied on the way out
    out(ctx.animate_bool_with_time_and_easing(id, on, secs(duration), |t| t))
}

/// progress 0..1 of something that started at `start` (seconds of egui time), asking for frames until it ends
pub fn since(ctx: &egui::Context, start: f64, delay: f32, duration: f32) -> f32 {
    if reduced() {
        return 1.0;
    }
    let delay = if reduced() { 0.0 } else { delay };
    let t = ((ctx.input(|i| i.time) - start) as f32 - delay) / secs(duration);
    if t < 1.0 {
        ctx.request_repaint();
    }
    out(t)
}

pub fn now(ctx: &egui::Context) -> f64 {
    ctx.input(|i| i.time)
}
