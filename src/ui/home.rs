use crate::core::i18n::{tr, tf, tn};
use super::theme::{Face, font};
use super::widgets::*;
use super::{Action, Env, Route, motion};
use crate::core::contract::{Severity, Step};
use crate::core::index::state_text;
use crate::core::index::{Index, step_label, type_label};
use eframe::egui::{self, Align2, CursorIcon, RichText, Sense, Stroke, StrokeKind, Ui, WidgetInfo, Role, pos2, vec2};
use std::collections::BTreeMap;

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

pub fn home(ui: &mut Ui, env: &mut Env, ix: &Index) {
    let p = env.p;
    let errors = ix.doc.problems.iter().filter(|x| x.severity == Severity::Error).count();
    let warnings = ix.doc.problems.len() - errors;
    h1(ui, &p, tr("Panorama"));
    sub(ui, &p, &format!("{} · {} · {}", tn(ix.doc.entities.len(), "{} entidad", "{} entidades"), tn(ix.doc.relations.len(), "{} relación", "{} relaciones"), tn(ix.doc.sources.len(), "{} archivo", "{} archivos")));

    // for each tracked step, how many records are cut there: the first thing to look at
    let mut steps: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut order: Vec<String> = vec![];
    for e in &ix.doc.entities {
        for (k, s) in e.steps() {
            let t = steps.entry(k.to_string()).or_insert_with(|| {
                order.push(k.to_string());
                (0, 0)
            });
            t.0 += 1;
            if s == Step::No {
                t.1 += 1;
            }
        }
    }
    h2(ui, &p, tr("Lo cortado"));
    ui.add_space(4.0);
    let mut any = false;
    for k in &order {
        let (total, cut) = steps[k];
        if cut == 0 {
            continue;
        }
        any = true;
        cut_bar(ui, env, &tf("{}: falla", &[&step_label(k)]), cut, total);
    }
    if !any {
        note(ui, &p, tr("Ningún paso cortado."));
    }
    note(ui, &p, tr("Los pasos sin evidencia (soporte del cliente, probada en vivo) no cuentan como cortados: están a mano."));

    decisions(ui, env, ix);

    h2(ui, &p, tr("Áreas"));
    ui.add_space(6.0);
    let start = env.route_started;
    let types = ix.types_by_relevance();
    let avail = ui.available_width();
    let cols = ((avail + 14.0) / (250.0 + 14.0)).floor().max(1.0);
    let w = (avail - 14.0 * (cols - 1.0)) / cols;
    let mut cards: Vec<(String, String, String, Option<(f32, String)>, Route)> = vec![];
    for t in &types {
        let rows = ix.of_type(&t.id);
        let tracked: Vec<_> = rows.iter().map(|&i| ix.entity(i)).filter(|e| e.status.is_some()).collect();
        let meter = (!tracked.is_empty()).then(|| {
            let live = tracked.iter().filter(|e| e.status.as_ref().is_some_and(|s| s.get("loaded").and_then(|v| v.as_bool()) == Some(true))).count();
            let offered = tracked.iter().filter(|e| e.status.as_ref().is_some_and(|s| s.get("offered").and_then(|v| v.as_bool()) == Some(true))).count();
            (live as f32 / tracked.len() as f32, tf("{} cargadas · {} ofrecidas por un NPC", &[&live, &offered]))
        });
        cards.push((type_label(&t.id).to_string(), rows.len().to_string(), String::new(), meter, Route::Type(t.id.clone())));
    }
    cards.push((tr("Problemas").into(), ix.doc.problems.len().to_string(), tf("{} errores · {} avisos", &[&errors, &warnings]), None, Route::Problems));
    for chunk in cards.chunks(cols as usize).enumerate() {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            for (j, c) in chunk.1.iter().enumerate() {
                let n = chunk.0 * cols as usize + j;
                card(ui, env, w, n, start, c);
            }
        });
        ui.add_space(14.0 - ui.spacing().item_spacing.y.min(14.0));
    }

    if !ix.doc.metrics.is_empty() {
        h2(ui, &p, tr("Métricas"));
        ui.add_space(4.0);
    }
    for m in &ix.doc.metrics {
        ui.label(RichText::new(capitalize(&m.label)).font(font(Face::Head, 15.0)).color(p.ink));
        let mut g: Vec<(&String, i64)> = m.by_group.iter().map(|(k, v)| (k, v.as_i64().unwrap_or(0))).collect();
        g.sort_by_key(|x| std::cmp::Reverse(x.1));
        let line = g.iter().map(|(k, n)| format!("{k}: {n}")).collect::<Vec<_>>().join(" · ");
        ui.label(num(&p, if line.is_empty() { tr("ninguno").to_string() } else { line }, 14.0));
        ui.add_space(12.0);
    }
}

fn cut_bar(ui: &mut Ui, env: &Env, label: &str, cut: usize, total: usize) {
    let p = env.p;
    let (rect, resp) = ui.allocate_exact_size(vec2((ui.available_width() - 16.0).clamp(240.0, 640.0), 22.0), Sense::hover());
    resp.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, tf("{} {} de {}", &[&label, &cut, &total])));
    let painter = ui.painter();
    painter.text(rect.left_center(), Align2::LEFT_CENTER, label, font(Face::Body, 14.0), p.ink);
    let track = egui::Rect::from_min_max(pos2(rect.left() + 200.0, rect.center().y - 4.0), pos2(rect.right() - 58.0, rect.center().y + 4.0));
    painter.rect_filled(track, 4.0, p.line);
    let grow = motion::since(ui.ctx(), env.route_started, 0.0, 0.5);
    let fill = egui::Rect::from_min_size(track.min, vec2(track.width() * (cut as f32 / total as f32) * grow, track.height()));
    painter.rect_filled(fill, 4.0, p.bad);
    painter.text(rect.right_center(), Align2::RIGHT_CENTER, format!("{cut}/{total}"), font(Face::Num, 14.0), p.ink);
}

fn card(ui: &mut Ui, env: &mut Env, w: f32, n: usize, start: f64, c: &(String, String, String, Option<(f32, String)>, Route)) {
    let p = env.p;
    let (title, count, line, meter, route) = c;
    let appear = motion::since(ui.ctx(), start, n.min(6) as f32 * 0.03, 0.26);
    let h = 108.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h + 4.0), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Link, true, format!("{title}, {count}")));
    if resp.hovered() {
        ui.output_mut(|o| o.cursor_icon = CursorIcon::PointingHand);
    }
    let hover = motion::flag(ui.ctx(), resp.id.with("hover"), resp.hovered(), 0.16);
    let lift = -2.0 * hover;
    let r = egui::Rect::from_min_size(rect.min + vec2(0.0, 2.0 + lift), vec2(w, h));
    let a = appear;
    let painter = ui.painter();
    if hover > 0.0 {
        painter.rect_filled(r.translate(vec2(0.0, 5.0)).shrink(6.0), 8.0, super::theme::tint(p.accent, 10.0 * hover));
    }
    painter.rect_filled(r, 3.0, p.panel.gamma_multiply(a));
    painter.rect_stroke(r, 3.0, Stroke::new(1.0, super::theme::mix(p.line, p.accent, hover).gamma_multiply(a)), StrokeKind::Inside);
    painter.text(r.min + vec2(16.0, 14.0), Align2::LEFT_TOP, title, font(Face::Body, 14.0), p.soft.gamma_multiply(a));
    painter.text(r.min + vec2(16.0, 32.0), Align2::LEFT_TOP, count, font(Face::Num, 28.0), p.ink.gamma_multiply(a));
    let mut y = 70.0;
    let detail = meter.as_ref().map(|m| m.1.as_str()).unwrap_or(line.as_str());
    if !detail.is_empty() {
        painter.text(r.min + vec2(16.0, y), Align2::LEFT_TOP, detail, font(Face::Num, 14.0), p.soft.gamma_multiply(a));
        y += 24.0;
    }
    if let Some((frac, _)) = meter {
        let track = egui::Rect::from_min_size(r.min + vec2(16.0, y), vec2(w - 32.0, 4.0));
        painter.rect_filled(track, 2.0, p.line.gamma_multiply(a));
        let grow = motion::since(ui.ctx(), start, 0.1 + n.min(6) as f32 * 0.03, 0.5);
        painter.rect_filled(egui::Rect::from_min_size(track.min, vec2(track.width() * frac * grow, 4.0)), 2.0, p.ok.gamma_multiply(a));
    }
    if resp.has_focus() {
        focus_ring(ui, &p, r, 3.0);
    }
    if resp.clicked() {
        env.acts.push(Action::Go(route.clone(), None));
    }
}

/// the owner's inbox: backlog rows that are not decided yet, grouped by their state
fn decisions(ui: &mut Ui, env: &mut Env, ix: &Index) {
    let p = env.p;
    let mut open: BTreeMap<String, usize> = BTreeMap::new();
    let mut no_state = 0;
    for &i in ix.of_type("backlog") {
        let s = ix.entity(i).field_text("situacion");
        let s = if s.is_empty() { tr("sin clasificar").to_string() } else { s };
        if s == "sin estado" {
            no_state += 1;
        } else if s != "decidida" && s != "hecha" {
            *open.entry(s).or_default() += 1;
        }
    }
    if open.is_empty() {
        return;
    }
    ui.add_space(14.0);
    h2(ui, &p, tr("Decisiones abiertas"));
    let mut v: Vec<_> = open.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    ui.horizontal_wrapped(|ui| {
        for (k, n) in &v {
            if button_named(ui, &p, &format!("{}  {n}", state_text(k)), &tf("{} filas {}, abrir el backlog", &[&n, &state_text(k)]), Kind::Normal, true, false).clicked() {
                env.acts.push(Action::Go(Route::Type("backlog".into()), None));
            }
        }
    });
    if no_state > 0 {
        note(ui, &p, &tn(no_state, "{} fila más no declara estado.", "{} filas más no declaran estado."));
    }
    ui.add_space(12.0);
}
