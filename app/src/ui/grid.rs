use crate::core::i18n::{tr, tf};
use super::theme::{Face, Pal, font, tint};
use super::widgets::*;
use super::{Action, Env, Route, icons, motion};
use crate::core::contract::{Entity, Step};
use crate::core::index::{Index, humanize, type_label};
use eframe::egui::{self, CursorIcon, Frame, Rect, Sense, Stroke, StrokeKind, Ui, WidgetInfo, Role, pos2, text::LayoutJob, vec2};
use std::sync::Arc;

pub struct GridState {
    pub q: String,
    pub only_cut: bool,
    pub only_problems: bool,
    pub sort: (String, i8),
    cache: Option<(Key, Vec<usize>)>,
}

type Key = (usize, String, String, bool, bool, String, i8);

impl Default for GridState {
    fn default() -> Self {
        Self { q: String::new(), only_cut: false, only_problems: false, sort: ("id".into(), 1), cache: None }
    }
}

const PREFERRED: [&str; 13] = ["situacion", "category", "giver", "requiredLevel", "level", "exp", "gold", "itemType", "mapType", "element", "region", "price", "file"];

/// the columns that tell rows apart: scalar fields with more than one distinct value, the useful ones first
fn columns(ix: &Index, t: &str) -> Vec<String> {
    let rows = ix.of_type(t);
    let names = ix.doc.types.iter().find(|x| x.id == t).map(|x| x.fields.iter().map(|f| f.name.clone()).collect::<Vec<_>>()).unwrap_or_default();
    let varied: Vec<String> = names
        .into_iter()
        .filter(|n| !n.ends_with("Key") && !matches!(n.as_str(), "id" | "estado" | "idea" | "tema"))
        .filter(|n| {
            let vals: std::collections::HashSet<String> = rows.iter().map(|&i| ix.entity(i).fields.get(n).map(|v| v.to_string()).unwrap_or_default()).collect();
            let filled = rows.iter().filter(|&&i| ix.entity(i).fields.get(n).is_some_and(|v| (v.is_string() && !v.as_str().unwrap_or_default().is_empty()) || v.is_number() || v.is_boolean())).count();
            // a column that is empty in almost every row only costs width
            vals.len() > 1 && filled >= 2.max(rows.len() / 20)
        })
        .collect();
    let mut out: Vec<String> = PREFERRED.iter().filter(|n| varied.iter().any(|v| v == *n)).map(|s| s.to_string()).collect();
    out.extend(varied.into_iter().filter(|n| !PREFERRED.contains(&n.as_str())));
    out.truncate(3);
    out
}

fn sort_value(ix: &Index, e: &Entity, col: &str) -> (f64, String) {
    match col {
        "status" => (e.steps().iter().filter(|(_, s)| *s == Step::Yes).count() as f64, String::new()),
        "id" => {
            let s = e.short_id();
            (s.parse::<f64>().unwrap_or(f64::NAN), s.to_string())
        }
        "name" => (f64::NAN, e.label().to_lowercase()),
        "problems" => (ix.problem_count(&e.id) as f64, String::new()),
        c => match e.fields.get(c) {
            Some(serde_json::Value::Number(n)) => (n.as_f64().unwrap_or(0.0), String::new()),
            Some(v) => (f64::NAN, crate::core::contract::show(v)),
            None => (f64::NAN, String::new()),
        },
    }
}

/// "item 2" before "item 10", as the web's `localeCompare(numeric)`
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut s = String::new();
                    while let Some(&c) = it.peek() {
                        if !c.is_ascii_digit() {
                            break;
                        }
                        s.push(c);
                        it.next();
                    }
                    s.parse::<u128>().unwrap_or(0)
                };
                let (n, m) = (take(&mut ai), take(&mut bi));
                if n != m {
                    return n.cmp(&m);
                }
            }
            (Some(x), Some(y)) => {
                let o = x.to_lowercase().cmp(y.to_lowercase());
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
                ai.next();
                bi.next();
            }
        }
    }
}

pub fn ellipsized(ui: &Ui, text: &str, size: f32, face: Face, color: egui::Color32, width: f32) -> Arc<egui::Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_string(), font(face, size), color);
    job.wrap.max_width = width.max(1.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    ui.painter().layout_job(job)
}

pub fn grid(ui: &mut Ui, env: &mut Env, st: &mut GridState, ix: &Arc<Index>, t: &str) {
    let p = env.p;
    let all = ix.of_type(t);
    let cols = columns(ix, t);
    let has_status = all.first().is_some_and(|&i| ix.entity(i).status.is_some()) || all.iter().any(|&i| ix.entity(i).status.is_some());

    let key: Key = (Arc::as_ptr(ix) as usize, t.to_string(), st.q.clone(), st.only_cut, st.only_problems, st.sort.0.clone(), st.sort.1);
    if st.cache.as_ref().is_none_or(|(k, _)| *k != key) {
        let terms: Vec<String> = st.q.to_lowercase().split_whitespace().map(String::from).collect();
        let mut rows: Vec<usize> = all
            .iter()
            .copied()
            .filter(|&i| {
                let e = ix.entity(i);
                (!st.only_cut || e.is_cut()) && (!st.only_problems || ix.problem_count(&e.id) > 0) && {
                    let hay = format!("{} {} {}", e.id, e.name, e.field_text("situacion")).to_lowercase();
                    terms.iter().all(|t| hay.contains(t))
                }
            })
            .collect();
        let dir = st.sort.1 as i32;
        let col = st.sort.0.clone();
        rows.sort_by(|&a, &b| {
            let (x, y) = (sort_value(ix, ix.entity(a), &col), sort_value(ix, ix.entity(b), &col));
            let o = match (x.0.is_nan(), y.0.is_nan()) {
                (false, false) => x.0.total_cmp(&y.0),
                _ => natural(&x.1, &y.1),
            };
            if dir < 0 { o.reverse() } else { o }
        });
        st.cache = Some((key, rows));
    }
    let rows = &st.cache.as_ref().unwrap().1;

    h1(ui, &p, type_label(t));
    sub(ui, &p, &tf("{} de {}", &[&rows.len(), &all.len()]));
    ui.horizontal_wrapped(|ui| {
        search_box(ui, &p, &mut st.q, tr("Filtrar…"), 260.0);
        if has_status && button(ui, &p, tr("Solo lo cortado"), if st.only_cut { Kind::On } else { Kind::Normal }, true, false).clicked() {
            st.only_cut = !st.only_cut;
        }
        if button(ui, &p, tr("Con problemas"), if st.only_problems { Kind::On } else { Kind::Normal }, true, false).clicked() {
            st.only_problems = !st.only_problems;
        }
    });
    if has_status {
        ui.add_space(4.0);
        ui.horizontal(|ui| legend(ui, &p));
    }
    ui.add_space(8.0);

    // column widths from the same template as the web grid: 84 | name 1.8fr | variable 1fr (min 80) | status 84 | problems 64
    let width = ui.available_width();
    // columns that would squeeze the name below its floor are left out (an open sheet narrows the stage)
    let fixed_min = 84.0 + if has_status { 84.0 } else { 0.0 } + 64.0 + 160.0 + 24.0 + 8.0 * (3.0 + f32::from(has_status));
    let room = ((width - fixed_min) / (80.0 + 8.0)).floor().max(0.0) as usize;
    let cols = &cols[..cols.len().min(room)];
    let n_cols = 2 + cols.len() + usize::from(has_status) + 1;
    let fixed = 84.0 + if has_status { 84.0 } else { 0.0 } + 64.0;
    let flex = (width - 24.0 - fixed - 8.0 * (n_cols as f32 - 1.0)).max(0.0);
    let unit = flex / (1.8 + cols.len() as f32);
    let (name_w, var_w) = ((1.8 * unit).max(160.0), unit.max(80.0));
    let mut spec: Vec<(String, String, f32)> = vec![("id".into(), "Id".into(), 84.0), ("name".into(), tr("Nombre").into(), name_w)];
    spec.extend(cols.iter().map(|c| (c.clone(), humanize(c), var_w)));
    if has_status {
        spec.push(("status".into(), tr("Estado").into(), 84.0));
    }
    spec.push(("problems".into(), tr("Prob.").into(), 64.0));

    let avail_h = (ui.available_height() - 4.0).max(200.0);
    Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.edge)).corner_radius(3).show(ui, |ui| {
        ui.set_width(width - 2.0);
        // header
        let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
        ui.painter().hline(hr.x_range(), hr.bottom() - 0.5, Stroke::new(1.0, p.line));
        let mut x = hr.left() + 12.0;
        for (key, text, w) in &spec {
            let cell = Rect::from_min_size(pos2(x, hr.top()), vec2(*w, 36.0));
            let id = ui.scope_id().with(("head", key));
            let resp = ui.interact(cell, id, Sense::click());
            let sorted = st.sort.0 == *key;
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, tf("Ordenar por {}", &[&text])));
            if resp.hovered() {
                ui.output_mut(|o| o.cursor_icon = CursorIcon::PointingHand);
            }
            let g = ellipsized(ui, text, 14.0, Face::BodyBold, if resp.hovered() { p.accent } else { p.soft }, w - 18.0);
            let gs = g.size();
            ui.painter().galley(pos2(x, cell.center().y - gs.y / 2.0), g, p.soft);
            if sorted {
                icons::paint(ui.painter(), pos2(x + gs.x + 10.0, cell.center().y), 14.0, if st.sort.1 == 1 { "up" } else { "down" }, p.ink);
            }
            if resp.has_focus() {
                focus_ring(ui, &p, cell, 2.0);
            }
            if resp.clicked() {
                st.sort = (key.clone(), if sorted && st.sort.1 == 1 { -1 } else { 1 });
            }
            x += w + 8.0;
        }
        let selected = env.sheet.clone();
        let scroll_h = (avail_h - 40.0).max(160.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(scroll_h).show_rows(ui, 40.0, rows.len(), |ui, range| {
            for ri in range {
                let e = ix.entity(rows[ri]);
                row(ui, env, ix, e, &spec, selected.as_deref() == Some(e.id.as_str()), t);
            }
        });
    });
    if rows.is_empty() {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| note(ui, &p, tr("Nada coincide con el filtro.")));
    }
}

fn row(ui: &mut Ui, env: &mut Env, ix: &Index, e: &Entity, spec: &[(String, String, f32)], selected: bool, t: &str) {
    let p = env.p;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, format!("{} {}", e.label(), e.short_id())));
    if resp.hovered() {
        ui.output_mut(|o| o.cursor_icon = CursorIcon::PointingHand);
    }
    let h = motion::flag(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.14);
    let sel = motion::flag(ui.ctx(), resp.id.with("s"), selected, 0.14);
    ui.painter().rect_filled(rect, 0.0, tint(p.accent, 8.0 * h * (1.0 - sel) + 14.0 * sel));
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, tint(p.line, 55.0)));
    let mut x = rect.left() + 12.0;
    for (key, _, w) in spec {
        let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(*w, 40.0));
        let c = pos2(x, rect.center().y);
        match key.as_str() {
            "id" => {
                let g = ellipsized(ui, e.short_id(), 12.0, Face::Mono, p.soft, *w);
                ui.painter().galley(pos2(c.x, c.y - g.size().y / 2.0), g, p.soft);
            }
            "name" => {
                let g = ellipsized(ui, e.label(), 14.0, Face::Body, p.ink, *w);
                ui.painter().galley(pos2(c.x, c.y - g.size().y / 2.0), g, p.ink);
            }
            "status" => {
                let steps = e.steps();
                if !steps.is_empty() {
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cell).layout(egui::Layout::left_to_right(egui::Align::Center)));
                    pips(&mut child, &p, &steps);
                }
            }
            "problems" => {
                let n = ix.problem_count(&e.id);
                if n > 0 {
                    let g = ui.painter().layout_no_wrap(n.to_string(), font(Face::Num, 13.0), p.warn);
                    let r = Rect::from_center_size(pos2(x + 16.0, c.y), g.size() + vec2(14.0, 2.0));
                    ui.painter().rect_stroke(r, 10.0, Stroke::new(1.0, p.warn), StrokeKind::Inside);
                    ui.painter().galley(r.center() - g.size() / 2.0, g, p.warn);
                }
            }
            k => {
                let g = ellipsized(ui, &e.field_text(k), 14.0, Face::Num, p.ink, *w);
                ui.painter().galley(pos2(c.x, c.y - g.size().y / 2.0), g, p.ink);
            }
        }
        x += w + 8.0;
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(rect, 0.0, Stroke::new(2.0, p.accent), StrokeKind::Inside);
    }
    if let Some(m) = resp.hover_pos() {
        // a cell that was cut shows its whole text under the pointer
        let mut x = rect.left() + 12.0;
        for (key, _, w) in spec {
            if m.x >= x && m.x < x + w {
                let full = match key.as_str() {
                    "name" => e.label().to_string(),
                    "id" | "status" | "problems" => String::new(),
                    k => e.field_text(k),
                };
                if full.chars().count() as f32 * 7.0 > *w {
                    resp.clone().on_hover_text(full);
                }
            }
            x += w + 8.0;
        }
    }
    if resp.clicked() {
        env.acts.push(Action::Go(Route::Type(t.to_string()), Some(e.id.clone())));
    }
}

pub fn legend(ui: &mut Ui, p: &Pal) {
    ui.add_space(6.0);
    for (s, t) in [(Step::Yes, tr("sí")), (Step::No, tr("no (cortado)")), (Step::Hand, tr("a mano, sin evidencia"))] {
        pips(ui, p, &[("", s)]);
        ui.label(egui::RichText::new(t).font(font(Face::Body, 12.5)).color(p.soft));
        ui.add_space(6.0);
    }
}
