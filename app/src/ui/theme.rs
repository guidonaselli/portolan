//! Atlas tokens (`studio/DESIGN.md`): parchment by day, night chart by night, one teal accent, serif headings, humanist body.
use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, Visuals};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
pub struct Pal {
    pub bg: Color32,
    pub panel: Color32,
    pub ink: Color32,
    pub soft: Color32,
    pub line: Color32,
    pub edge: Color32,
    pub accent: Color32,
    pub accent_ink: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub bad: Color32,
    pub route: Color32,
    pub ring: Color32,
    pub scrim: Color32,
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

pub const LIGHT: Pal = Pal {
    bg: rgb(0xf3ead6),
    panel: rgb(0xfbf6e9),
    ink: rgb(0x1c3150),
    soft: rgb(0x4c5c74),
    line: rgb(0xcdbb95),
    edge: rgb(0x8a774d),
    accent: rgb(0x0f6b6b),
    accent_ink: rgb(0xfbf6e9),
    ok: rgb(0x2f6f4a),
    warn: rgb(0x8a5708),
    bad: rgb(0xb3402f),
    route: rgb(0x7d6a45),
    ring: Color32::from_rgba_unmultiplied_const(0x0f, 0x6b, 0x6b, 0x14),
    scrim: Color32::from_rgba_unmultiplied_const(0x2b, 0x24, 0x16, 0x73),
};

pub const DARK: Pal = Pal {
    bg: rgb(0x0f1b26),
    panel: rgb(0x162533),
    ink: rgb(0xe8dfc8),
    soft: rgb(0xa8b3bd),
    line: rgb(0x2f4659),
    edge: rgb(0x5f7c93),
    accent: rgb(0x5fc4bd),
    accent_ink: rgb(0x0f1b26),
    ok: rgb(0x6fcf97),
    warn: rgb(0xe6b450),
    bad: rgb(0xff8a78),
    route: rgb(0xb59f72),
    ring: Color32::from_rgba_unmultiplied_const(0x5f, 0xc4, 0xbd, 0x14),
    scrim: Color32::from_rgba_unmultiplied_const(0, 0, 0, 0xbb),
};

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2]), l(a[3], b[3]))
}

/// `color` at `percent` of opacity (the `color-mix(in srgb, c N%, transparent)` of the web build)
pub fn tint(c: Color32, percent: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], (percent * 2.55).round() as u8)
}

impl Pal {
    pub fn lerp(a: &Pal, b: &Pal, t: f32) -> Pal {
        let m = |f: fn(&Pal) -> Color32| mix(f(a), f(b), t);
        Pal {
            bg: m(|p| p.bg),
            panel: m(|p| p.panel),
            ink: m(|p| p.ink),
            soft: m(|p| p.soft),
            line: m(|p| p.line),
            edge: m(|p| p.edge),
            accent: m(|p| p.accent),
            accent_ink: m(|p| p.accent_ink),
            ok: m(|p| p.ok),
            warn: m(|p| p.warn),
            bad: m(|p| p.bad),
            route: m(|p| p.route),
            ring: m(|p| p.ring),
            scrim: m(|p| p.scrim),
        }
    }
}

#[derive(Clone, Copy)]
pub enum Face {
    Body,
    BodyBold,
    Head,
    HeadItalic,
    /// figures: same family as the body, whose default digits are lining and tabular (egui cannot ask a font for `lnum`/`tnum`)
    Num,
    Mono,
}

pub fn font(face: Face, size: f32) -> FontId {
    let family = match face {
        Face::Body => FontFamily::Proportional,
        Face::BodyBold => FontFamily::Name("body-bold".into()),
        Face::Head => FontFamily::Name("head".into()),
        Face::HeadItalic => FontFamily::Name("head-italic".into()),
        Face::Num => FontFamily::Name("num".into()),
        Face::Mono => FontFamily::Monospace,
    };
    FontId::new(size, family)
}

/// System fonts are loaded from the machine, never bundled (their licences do not travel); a missing one falls back to the built-in set.
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    let dir = std::path::Path::new("C:/Windows/Fonts");
    let mut load = |key: &str, file: &str| -> bool {
        match std::fs::read(dir.join(file)) {
            Ok(bytes) => {
                defs.font_data.insert(key.to_string(), Arc::new(FontData::from_owned(bytes)));
                true
            }
            Err(_) => false,
        }
    };
    let have = [
        ("calibri", "calibri.ttf"),
        ("calibri-bold", "calibrib.ttf"),
        ("constantia-bold", "constanb.ttf"),
        ("constantia-italic", "constani.ttf"),
        ("segoe", "segoeui.ttf"),
        ("cascadia", "CascadiaCode.ttf"),
        ("consolas", "consola.ttf"),
    ]
    .map(|(k, f)| (k, load(k, f)));
    let has = |k: &str| have.iter().any(|(n, ok)| *n == k && *ok);
    let fallback: Vec<String> = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let chain = |first: &[&str]| -> Vec<String> {
        first.iter().filter(|k| has(k)).map(|k| k.to_string()).chain(fallback.iter().cloned()).collect()
    };
    defs.families.insert(FontFamily::Proportional, chain(&["calibri", "segoe"]));
    defs.families.insert(FontFamily::Name("body-bold".into()), chain(&["calibri-bold", "calibri", "segoe"]));
    defs.families.insert(FontFamily::Name("head".into()), chain(&["constantia-bold", "segoe"]));
    defs.families.insert(FontFamily::Name("head-italic".into()), chain(&["constantia-italic", "segoe"]));
    defs.families.insert(FontFamily::Name("num".into()), chain(&["calibri", "segoe"]));
    let mono_fallback: Vec<String> = defs.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    let mono: Vec<String> = ["cascadia", "consolas"].iter().filter(|k| has(k)).map(|k| k.to_string()).chain(mono_fallback).collect();
    defs.families.insert(FontFamily::Monospace, mono);
    ctx.set_fonts(defs);
}

/// Widget visuals for one palette; custom-painted widgets read the same `Pal`.
pub fn apply(ctx: &egui::Context, p: &Pal, dark: bool) {
    let mut v = if dark { Visuals::dark() } else { Visuals::light() };
    let r = CornerRadius::same(3);
    v.override_text_color = Some(p.ink);
    v.panel_fill = p.bg;
    v.window_fill = p.panel;
    v.window_stroke = Stroke::new(1.0, p.line);
    v.window_corner_radius = CornerRadius::same(6);
    v.extreme_bg_color = p.panel;
    v.faint_bg_color = tint(p.accent, 6.0);
    v.hyperlink_color = p.accent;
    v.error_fg_color = p.bad;
    v.warn_fg_color = p.warn;
    v.selection.bg_fill = tint(p.accent, 30.0);
    v.selection.stroke = Stroke::new(2.0, p.accent);
    v.popup_shadow = egui::epaint::Shadow::NONE;
    v.window_shadow = egui::epaint::Shadow { offset: [0, 18], blur: 48, spread: 0, color: Color32::from_black_alpha(if dark { 190 } else { 110 }) };
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.panel;
    w.noninteractive.weak_bg_fill = p.panel;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.ink);
    w.noninteractive.corner_radius = r;
    for (s, stroke) in [(&mut w.inactive, p.edge), (&mut w.hovered, p.accent), (&mut w.active, p.accent), (&mut w.open, p.accent)] {
        s.corner_radius = r;
        s.bg_stroke = Stroke::new(1.0, stroke);
        s.fg_stroke = Stroke::new(1.0, p.ink);
        s.expansion = 0.0;
    }
    w.inactive.weak_bg_fill = Color32::TRANSPARENT;
    w.inactive.bg_fill = p.panel;
    w.hovered.weak_bg_fill = tint(p.accent, 8.0);
    w.hovered.bg_fill = tint(p.accent, 8.0);
    w.active.weak_bg_fill = tint(p.accent, 16.0);
    w.active.bg_fill = tint(p.accent, 16.0);
    w.open.weak_bg_fill = tint(p.accent, 8.0);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size.y = 28.0;
        s.spacing.scroll.bar_width = 8.0;
        s.spacing.scroll.floating = true;
        s.animation_time = if super::motion::reduced() { 0.0 } else { 1.0 / 12.0 };
        s.scroll_animation = if super::motion::reduced() { egui::style::ScrollAnimation::none() } else { Default::default() };
        s.interaction.tooltip_delay = 0.25;
        s.text_styles.insert(egui::TextStyle::Body, font(Face::Body, 14.0));
        s.text_styles.insert(egui::TextStyle::Button, font(Face::Body, 14.0));
        s.text_styles.insert(egui::TextStyle::Small, font(Face::Body, 12.0));
        s.text_styles.insert(egui::TextStyle::Monospace, font(Face::Mono, 12.5));
        s.text_styles.insert(egui::TextStyle::Heading, font(Face::Head, 20.0));
    });
}
