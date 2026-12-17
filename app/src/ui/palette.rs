use crate::core::i18n::tr;
use super::theme::{Face, font, tint};
use super::widgets::focus_ring;
use super::{Env, icons, motion};
use crate::core::index::Index;
use eframe::egui::{self, Align2, CursorIcon, Frame, Key, Margin, Order, RichText, Sense, Stroke, WidgetInfo, Role, pos2, vec2};

#[derive(Default)]
pub struct PaletteState {
    q: String,
    at: usize,
    opened: Option<f64>,
    closing: Option<f64>,
}

impl PaletteState {
    pub fn begin_close(&mut self, now: f64) {
        self.closing.get_or_insert(now);
    }
}

pub enum Outcome {
    Keep,
    Close,
    Pick(String),
}

/// Ctrl+K: search over every area; arrows move, Enter opens, Esc or a click outside closes.
pub fn show(ctx: &egui::Context, env: &Env, st: &mut PaletteState, ix: &Index) -> Outcome {
    let p = env.p;
    let t0 = *st.opened.get_or_insert_with(|| motion::now(ctx));
    let closing = st.closing;
    let appear = match closing {
        Some(c) => 1.0 - motion::since(ctx, c, 0.0, 0.12),
        None => motion::since(ctx, t0, 0.0, 0.18),
    };
    if closing.is_some() && appear <= 0.001 {
        return Outcome::Close;
    }
    let screen = ctx.content_rect();
    let mut out = Outcome::Keep;

    // the scrim swallows every click behind the palette
    egui::Area::new(egui::Id::unique("palette-scrim")).order(Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
        ui.painter().rect_filled(r, 0.0, p.scrim.gamma_multiply(appear));
        if resp.clicked() {
            out = Outcome::Close;
        }
    });

    let hits = ix.search(&st.q, 12);
    ctx.input_mut(|i| {
        if i.consume_key(egui::Modifiers::NONE, Key::ArrowDown) {
            st.at = (st.at + 1).min(hits.len().saturating_sub(1));
        }
        if i.consume_key(egui::Modifiers::NONE, Key::ArrowUp) {
            st.at = st.at.saturating_sub(1);
        }
    });
    let enter = ctx.input(|i| i.key_pressed(Key::Enter));
    let w = (screen.width() * 0.92).min(620.0);
    let top = screen.top() + screen.height() * 0.14;
    egui::Area::new(egui::Id::unique("palette")).order(Order::Tooltip).fixed_pos(pos2(screen.center().x - w / 2.0, top + (1.0 - appear) * 8.0)).show(ctx, |ui| {
        ui.set_opacity(appear);
        Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.line)).corner_radius(6).shadow(ui.visuals().window_shadow).show(ui, |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let before = st.q.clone();
            let r = ui.add(egui::TextEdit::singleline(&mut st.q).hint_text(RichText::new(tr("Buscar por nombre o id…")).color(p.soft)).font(font(Face::Body, 16.0)).desired_width(w).margin(Margin::symmetric(16, 14)).frame(egui::Frame::NONE));
            r.request_focus();
            r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, tr("Buscar")));
            let y = r.rect.bottom();
            ui.painter().hline(r.rect.x_range(), y, Stroke::new(2.0, p.accent));
            if st.q != before {
                st.at = 0;
            }
            if hits.is_empty() {
                ui.add_space(2.0);
                Frame::new().inner_margin(Margin::symmetric(16, 14)).show(ui, |ui| {
                    ui.label(RichText::new(if st.q.is_empty() { tr("Escribí para buscar entre todas las áreas") } else { tr("Sin resultados") }).color(p.soft));
                });
            } else {
                ui.add_space(6.0);
                Frame::new().inner_margin(Margin::symmetric(6, 0)).show(ui, |ui| {
                    for (i, e) in hits.iter().enumerate() {
                        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
                        resp.widget_info(|| WidgetInfo::selected(Role::Button, true, i == st.at, format!("{} {} {}", e.label(), e.kind, e.short_id())));
                        if resp.hovered() {
                            ui.output_mut(|o| o.cursor_icon = CursorIcon::PointingHand);
                        }
                        if resp.hovered() && ctx.input(|i| i.pointer.delta() != egui::Vec2::ZERO) {
                            st.at = i;
                        }
                        if i == st.at {
                            ui.painter().rect_filled(rect, 3.0, tint(p.accent, 16.0));
                            ui.scroll_to_rect(rect, None);
                        }
                        icons::paint(ui.painter(), rect.left_center() + vec2(18.0, 0.0), 18.0, &e.kind, p.ink);
                        ui.painter().text(rect.left_center() + vec2(38.0, 0.0), Align2::LEFT_CENTER, e.label(), font(Face::Body, 14.0), p.ink);
                        ui.painter().text(rect.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, format!("{} {}", e.kind, e.short_id()), font(Face::Mono, 12.0), p.soft);
                        if resp.has_focus() {
                            focus_ring(ui, &p, rect, 3.0);
                        }
                        if resp.clicked() {
                            out = Outcome::Pick(e.id.clone());
                        }
                    }
                });
                ui.add_space(6.0);
            }
        });
    });
    if enter && closing.is_none() && let Some(e) = hits.get(st.at) {
        out = Outcome::Pick(e.id.clone());
    }
    if matches!(out, Outcome::Close) {
        st.begin_close(motion::now(ctx));
        out = Outcome::Keep;
    }
    out
}
