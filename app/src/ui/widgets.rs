//! Controls drawn by hand from the Atlas tokens: a platform default control is a defect in a capture, so each one is painted here and given an accessible name.
use crate::core::i18n::{tr, tf};
use super::motion;
use super::theme::{Face, Pal, font, mix, tint};
use crate::core::contract::Step;
use eframe::egui::{self, Color32, CursorIcon, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, WidgetInfo, Role, pos2, vec2};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Normal,
    Primary,
    /// a toggle that is on
    On,
}

pub fn focus_ring(ui: &Ui, p: &Pal, rect: Rect, radius: f32) {
    ui.painter().rect_stroke(rect.expand(2.0), radius + 2.0, Stroke::new(2.0, p.accent), StrokeKind::Outside);
}

pub fn button(ui: &mut Ui, p: &Pal, label: &str, kind: Kind, enabled: bool, mini: bool) -> Response {
    button_named(ui, p, label, label, kind, enabled, mini)
}

/// `name` is what a screen reader says when the visible `label` is not enough on its own
pub fn button_named(ui: &mut Ui, p: &Pal, label: &str, name: &str, kind: Kind, enabled: bool, mini: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), font(Face::Body, if mini { 13.0 } else { 14.0 }), egui::Color32::PLACEHOLDER);
    let pad = if mini { vec2(10.0, 2.0) } else { vec2(12.0, 6.0) };
    let size = vec2(galley.size().x + pad.x * 2.0, (galley.size().y + pad.y * 2.0).max(28.0));
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| WidgetInfo::selected(Role::Button, enabled, kind == Kind::On, name));
    if enabled {
        ui.output_mut(|o| {
            if resp.hovered() {
                o.cursor_icon = CursorIcon::PointingHand
            }
        });
    }
    let ctx = ui.ctx();
    let hover = motion::flag(ctx, resp.id.with("hover"), enabled && resp.hovered(), 0.16);
    let down = motion::flag(ctx, resp.id.with("down"), enabled && resp.is_pointer_button_down_on(), 0.12);
    let r = rect.scale_from_center(1.0 - 0.03 * down);
    let (fill, border, text) = match kind {
        Kind::Primary => (mix(p.accent, p.ink, 0.12 * down), p.accent, p.accent_ink),
        Kind::On => (p.ink, p.ink, p.bg),
        Kind::Normal => (tint(p.accent, 8.0 * hover + 8.0 * down), mix(p.edge, p.accent, hover), p.ink),
    };
    let fade = if enabled { 1.0 } else { 0.5 };
    let paint = ui.painter();
    paint.rect_filled(r, 3.0, fill.gamma_multiply(fade));
    paint.rect_stroke(r, 3.0, Stroke::new(1.0, border.gamma_multiply(fade)), StrokeKind::Inside);
    paint.galley(r.center() - galley.size() / 2.0 + vec2(0.0, 1.0), galley, text.gamma_multiply(fade));
    if resp.has_focus() {
        focus_ring(ui, p, r, 3.0);
    }
    resp
}

/// square button that carries only an icon: its name is what a screen reader says
pub fn icon_button(ui: &mut Ui, p: &Pal, icon: &str, name: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let hover = motion::flag(ui.ctx(), resp.id.with("hover"), resp.hovered(), 0.16);
    if resp.hovered() {
        ui.output_mut(|o| o.cursor_icon = CursorIcon::PointingHand);
    }
    ui.painter().rect_filled(rect, 3.0, tint(p.accent, 10.0 * hover));
    ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, mix(p.edge, p.accent, hover)), StrokeKind::Inside);
    super::icons::paint(ui.painter(), rect.center(), 18.0, icon, p.ink);
    if resp.has_focus() {
        focus_ring(ui, p, rect, 3.0);
    }
    resp.on_hover_text(name)
}

pub fn h1(ui: &mut Ui, p: &Pal, text: &str) {
    ui.label(RichText::new(text).font(font(Face::Head, 28.0)).color(p.ink));
}

pub fn h2(ui: &mut Ui, p: &Pal, text: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(text).font(font(Face::Head, 21.0)).color(p.ink));
}

/// section title with a rule under it, as in the sheet
pub fn h3(ui: &mut Ui, p: &Pal, text: &str) {
    ui.add_space(18.0);
    ui.label(RichText::new(text).font(font(Face::Head, 16.0)).color(p.ink));
    let y = ui.cursor().top() + 1.0;
    let r = ui.max_rect();
    ui.painter().hline(r.x_range(), y, Stroke::new(1.0, p.line));
    ui.add_space(8.0);
}

pub fn note(ui: &mut Ui, p: &Pal, text: &str) {
    ui.label(RichText::new(text).font(font(Face::Body, 14.0)).color(p.soft));
}

pub fn sub(ui: &mut Ui, p: &Pal, text: &str) {
    ui.label(RichText::new(text).font(font(Face::Num, 14.0)).color(p.soft));
    ui.add_space(12.0);
}

pub fn error_text(ui: &mut Ui, p: &Pal, text: &str) {
    ui.label(RichText::new(text).font(font(Face::Body, 14.0)).color(p.bad));
}

pub fn num(p: &Pal, text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text.into()).font(font(Face::Num, size)).color(p.ink)
}

pub fn id_text(p: &Pal, text: impl Into<String>) -> RichText {
    RichText::new(text.into()).font(font(Face::Mono, 12.0)).color(p.soft)
}

/// Paints the step markers at `origin` (left-middle) at scale `k`: ring + glyph, never colour alone.
pub fn paint_pips(painter: &egui::Painter, p: &Pal, origin: egui::Pos2, steps: &[(&str, Step)], k: f32, fade: f32) {
    for (i, (_, s)) in steps.iter().enumerate() {
        let c = pos2(origin.x + (6.0 + i as f32 * 16.0) * k, origin.y);
        match s {
            Step::Yes => {
                painter.circle_filled(c, 6.0 * k, p.ok.gamma_multiply(fade));
            }
            Step::No => {
                let col = p.bad.gamma_multiply(fade);
                painter.circle_stroke(c, 5.0 * k, Stroke::new(2.0 * k, col));
                let d = 3.0 * k;
                painter.line_segment([c + vec2(-d, d), c + vec2(d, -d)], Stroke::new(2.0 * k, col));
            }
            Step::Hand => {
                painter.circle_stroke(c, 5.0 * k, Stroke::new(2.0 * k, p.warn.gamma_multiply(fade)));
            }
        }
    }
}

pub fn pips_width(n: usize) -> f32 {
    n as f32 * 12.0 + n.saturating_sub(1) as f32 * 4.0
}

/// the step markers of a record
pub fn pips(ui: &mut Ui, p: &Pal, steps: &[(&str, Step)]) -> Response {
    let n = steps.len();
    let (rect, resp) = ui.allocate_exact_size(vec2(pips_width(n).max(1.0), 14.0), Sense::hover());
    let done = steps.iter().filter(|(_, s)| *s == Step::Yes).count();
    let name = tf("{} de {} pasos", &[&done, &n]);
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
    paint_pips(ui.painter(), p, rect.left_center(), steps, 1.0, 1.0);
    resp.on_hover_ui(|ui| {
        for (k, s) in steps {
            let state = match s {
                Step::Yes => tr("sí"),
                Step::No => tr("no"),
                Step::Hand => tr("sin evidencia"),
            };
            ui.label(format!("{}: {state}", crate::core::index::step_label(k)));
        }
    })
}

pub fn badge(ui: &mut Ui, color: Color32, text: &str) {
    let g = ui.painter().layout_no_wrap(text.to_string(), font(Face::Num, 13.0), color);
    let (rect, resp) = ui.allocate_exact_size(g.size() + vec2(16.0, 2.0), Sense::hover());
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    ui.painter().rect_stroke(rect, 10.0, Stroke::new(1.0, color), StrokeKind::Inside);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, color);
}

/// inline text link: accent, underlined on hover, keyboard focusable
pub fn link(ui: &mut Ui, p: &Pal, text: &str) -> Response {
    let g = ui.painter().layout_no_wrap(text.to_string(), font(Face::Body, 14.0), p.accent);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x, g.size().y.max(24.0)), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Link, true, text));
    if resp.hovered() {
        ui.output_mut(|o| o.cursor_icon = CursorIcon::PointingHand);
    }
    let pos = pos2(rect.left(), rect.center().y - g.size().y / 2.0);
    let under = motion::flag(ui.ctx(), resp.id.with("u"), resp.hovered() || resp.has_focus(), 0.12);
    ui.painter().galley(pos, g.clone(), p.accent);
    if under > 0.01 {
        ui.painter().hline(rect.left()..=rect.left() + g.size().x * under, pos.y + g.size().y - 1.0, Stroke::new(1.0, p.accent));
    }
    if resp.has_focus() {
        focus_ring(ui, p, rect, 2.0);
    }
    resp
}

pub fn search_box(ui: &mut Ui, p: &Pal, text: &mut String, hint: &str, width: f32) -> Response {
    let resp = ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(RichText::new(hint).color(p.soft))
            .desired_width(width)
            .margin(vec2(10.0, 6.0))
            .font(font(Face::Body, 14.0)),
    );
    if resp.has_focus() {
        ui.painter().rect_stroke(resp.rect, 3.0, Stroke::new(2.0, p.accent), StrokeKind::Inside);
    }
    resp
}

/// a labelled selector (the control behind "Tipo", "Eje X"); `ComboBox` carries the name for assistive tech
pub fn select<T: PartialEq + Clone>(ui: &mut Ui, p: &Pal, label: &str, current: &mut T, options: &[(T, String)]) -> bool {
    let before = current.clone();
    ui.label(RichText::new(label).color(p.soft));
    let text = options.iter().find(|(v, _)| v == current).map(|(_, t)| t.clone()).unwrap_or_default();
    egui::ComboBox::from_id_salt(label).selected_text(RichText::new(text).font(font(Face::Body, 14.0))).width(120.0).show_ui(ui, |ui| {
        for (v, t) in options {
            ui.selectable_value(current, v.clone(), RichText::new(t).font(font(Face::Body, 14.0)));
        }
    });
    *current != before
}


/// the atlas mark: a ring with its route pips, slowly turning once at start-up
/// the Atlas mark: a compass ring with an opening, and a route joining three waypoints; `MARK` is mirrored in `studio/brand/make_icons.py`
pub const MARK: [[f32; 2]; 3] = [[-0.42, 0.30], [-0.02, -0.18], [0.40, 0.12]];
pub const MARK_GAP: [f32; 2] = [-1.15, -0.45];

pub fn brand(painter: &egui::Painter, c: egui::Pos2, r: f32, p: &Pal, now: f64) {
    let k = if super::motion::reduced() { 1.0 } else { super::motion::out(((now - 0.1) / 0.55).clamp(0.0, 1.0) as f32) };
    let sw = (r * 0.11).max(1.4);
    let n = 48;
    let (a0, a1) = (MARK_GAP[1], MARK_GAP[0] + std::f32::consts::TAU);
    let ring: Vec<egui::Pos2> = (0..=n).map(|i| { let a = a0 + (a1 - a0) * i as f32 / n as f32; c + vec2(a.cos(), a.sin()) * r }).collect();
    painter.add(egui::Shape::line(ring, Stroke::new(sw, p.ink)));
    let pts: Vec<egui::Pos2> = MARK.iter().map(|m| c + vec2(m[0], m[1]) * r).collect();
    let len = [(pts[1] - pts[0]).length(), (pts[2] - pts[1]).length()];
    let reach = k * (len[0] + len[1]);
    let mut left = reach;
    for i in 0..2 {
        let f = (left / len[i]).clamp(0.0, 1.0);
        if f > 0.0 {
            painter.line_segment([pts[i], pts[i] + (pts[i + 1] - pts[i]) * f], Stroke::new(sw * 0.8, p.accent));
        }
        left -= len[i];
    }
    for (i, col) in [p.ok, p.accent, p.warn].into_iter().enumerate() {
        let reached = if i == 0 { 1.0 } else { ((reach - if i == 1 { len[0] } else { len[0] + len[1] } + 2.0) / 4.0).clamp(0.0, 1.0) };
        painter.circle_filled(pts[i], r * if i == 1 { 0.17 } else { 0.13 } * reached.max(0.001), col);
    }
}

/// a flat caption button (minimize, maximize, close) that fills its whole cell
pub fn window_button(ui: &mut Ui, p: &Pal, rect: Rect, icon: &str, name: &str, danger: bool) -> Response {
    let resp = ui.interact(rect, ui.next_auto_id().with(icon), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let h = motion::flag(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let fill = if danger { tint(p.bad, 100.0 * h) } else { tint(p.ink, 10.0 * h) };
    ui.painter().rect_filled(rect, 0.0, fill);
    let ink = if danger { mix(p.ink, Color32::WHITE, h) } else { p.ink };
    super::icons::paint(ui.painter(), rect.center(), 16.0, icon, ink);
    if resp.has_focus() {
        focus_ring(ui, p, rect.shrink(3.0), 2.0);
    }
    resp.on_hover_text(name)
}
