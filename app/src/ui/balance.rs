use crate::core::i18n::{tr, tf, tn};
use super::theme::{Face, Pal, font};
use super::widgets::*;
use super::{Action, Env, Route};
use crate::core::index::{Index, type_label};
use eframe::egui::{self, Align2, CursorIcon, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

pub struct BalanceState {
    ty: String,
    x: String,
    y: String,
    clip: bool,
    shown: usize,
}

impl Default for BalanceState {
    fn default() -> Self {
        Self { ty: String::new(), x: String::new(), y: String::new(), clip: true, shown: 40 }
    }
}

/// five round ticks between lo and hi
fn ticks(lo: f64, hi: f64) -> Vec<f64> {
    let span = if hi - lo == 0.0 { 1.0 } else { hi - lo };
    let raw = span / 4.0;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].iter().find(|m| **m * mag >= raw).copied().unwrap_or(10.0) * mag;
    let mut out = vec![];
    let mut v = (lo / step).ceil() * step;
    while v <= hi + 1e-9 {
        out.push((v * 1e6).round() / 1e6);
        v += step;
    }
    out
}

/// numeric fields of a type, and only those present in at least 5 records
fn numeric(ix: &Index, t: &str) -> Vec<String> {
    let mut count: std::collections::BTreeMap<&str, usize> = Default::default();
    for &i in ix.of_type(t) {
        for (k, v) in &ix.entity(i).fields {
            if v.is_number() {
                *count.entry(k.as_str()).or_default() += 1;
            }
        }
    }
    count.into_iter().filter(|(_, n)| *n >= 5).map(|(k, _)| k.to_string()).collect()
}

fn fmt(v: f64) -> String {
    if v.fract() == 0.0 { format!("{}", v as i64) } else { format!("{:.1}", v) }
}

struct Pt {
    id: String,
    x: f64,
    y: f64,
}

pub fn balance(ui: &mut Ui, env: &mut Env, st: &mut BalanceState, ix: &Index) {
    let p = env.p;
    h1(ui, &p, tr("Balance"));
    let types: Vec<String> = ix.doc.types.iter().map(|t| t.id.clone()).filter(|t| numeric(ix, t).len() >= 2).collect();
    if types.is_empty() {
        note(ui, &p, tr("Ningún tipo tiene dos campos numéricos para comparar."));
        return;
    }
    if !types.contains(&st.ty) {
        st.ty = if types.iter().any(|t| t == "quest") { "quest".into() } else { types[0].clone() };
    }
    let fields = numeric(ix, &st.ty);
    if !fields.contains(&st.x) {
        st.x = fields.iter().find(|f| f.to_lowercase().contains("level") || f.to_lowercase().contains("depth")).unwrap_or(&fields[0]).clone();
    }
    if !fields.contains(&st.y) || st.y == st.x {
        let like = |f: &&String| ["exp", "gold", "price", "hp"].iter().any(|k| f.to_lowercase().contains(k));
        st.y = fields.iter().find(|f| **f != st.x && like(f)).or_else(|| fields.iter().find(|f| **f != st.x)).unwrap().clone();
    }
    ui.label(RichText::new(tr("Un campo contra otro, por registro y promedio por valor: sirve para ver curvas que se rompen. Hacé clic en un punto para abrir su ficha; el teclado usa la tabla de abajo.")).font(font(Face::Body, 14.0)).color(p.soft));
    ui.add_space(10.0);

    let all: Vec<Pt> = ix
        .of_type(&st.ty)
        .iter()
        .filter_map(|&i| {
            let e = ix.entity(i);
            Some(Pt { id: e.id.clone(), x: e.fields.get(&st.x)?.as_f64()?, y: e.fields.get(&st.y)?.as_f64()? })
        })
        .collect();
    let mut sorted: Vec<f64> = all.iter().map(|q| q.y).collect();
    sorted.sort_by(f64::total_cmp);
    let cap = sorted.get((sorted.len() as f64 * 0.95) as usize).copied().unwrap_or(0.0);
    let hide = st.clip && sorted.len() > 20 && sorted.last().copied().unwrap_or(0.0) > cap * 3.0;
    let pts: Vec<&Pt> = if hide { all.iter().filter(|q| q.y <= cap).collect() } else { all.iter().collect() };
    let hidden = all.len() - pts.len();

    ui.horizontal_wrapped(|ui| {
        let opts: Vec<(String, String)> = types.iter().map(|t| (t.clone(), type_label(t).to_string())).collect();
        let mut t = st.ty.clone();
        if select(ui, &p, tr("Tipo"), &mut t, &opts) {
            st.ty = t;
            st.x.clear();
            st.y.clear();
        }
        let f: Vec<(String, String)> = fields.iter().map(|f| (f.clone(), f.clone())).collect();
        ui.add_space(8.0);
        select(ui, &p, tr("Eje X"), &mut st.x, &f);
        ui.add_space(8.0);
        select(ui, &p, tr("Eje Y"), &mut st.y, &f);
        ui.add_space(8.0);
        if button(ui, &p, tr("Ocultar extremos"), if st.clip { Kind::On } else { Kind::Normal }, true, false).on_hover_text(tr("Oculta los puntos sobre 3 veces el percentil 95 del eje Y")).clicked() {
            st.clip = !st.clip;
        }
        ui.label(num(&p, format!("{}{}", tn(pts.len(), "{} registro", "{} registros"), if hidden > 0 { tf(" · {} extremos ocultos", &[&hidden]) } else { String::new() }), 14.0).color(p.soft));
    });
    ui.add_space(8.0);
    if pts.is_empty() {
        note(ui, &p, tr("Ningún registro tiene los dos campos."));
        return;
    }
    let (x0, x1) = pts.iter().fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q.x), a.1.max(q.x)));
    let pad = if x1 > x0 { (x1 - x0) * 0.03 } else { 1.0 };
    let (y0, y1) = pts.iter().fold((0.0f64, f64::MIN), |a, q| (a.0.min(q.y), a.1.max(q.y)));
    let ymin = pts.iter().map(|q| q.y).fold(f64::MAX, f64::min);
    let summary = tf("{} según {} en {}: de {} a {}; {} de {} a {}.", &[&st.y, &st.x, &type_label(&st.ty), &fmt(ymin), &fmt(y1), &st.x, &fmt(x0), &fmt(x1)]);
    ui.label(num(&p, summary.clone(), 14.0).color(p.soft));
    ui.add_space(6.0);

    let w = ui.available_width().min(860.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, (w * 0.5).max(240.0)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &summary));
    let (pl, pr, pt, pb) = (64.0, 16.0, 14.0, 54.0);
    let plot = egui::Rect::from_min_max(rect.min + vec2(pl, pt), rect.max - vec2(pr, pb));
    let sx = |v: f64| plot.left() + ((v - (x0 - pad)) / (x1 - x0 + 2.0 * pad)) as f32 * plot.width();
    let sy = |v: f64| plot.bottom() - ((v - y0) / if y1 - y0 == 0.0 { 1.0 } else { y1 - y0 }) as f32 * plot.height();
    let painter = ui.painter();
    painter.rect_filled(rect, 3.0, p.panel);
    painter.rect_stroke(rect, 3.0, Stroke::new(1.0, p.line), StrokeKind::Inside);
    painter.line_segment([plot.left_bottom(), plot.right_bottom()], Stroke::new(1.0, p.edge));
    painter.line_segment([plot.left_top(), plot.left_bottom()], Stroke::new(1.0, p.edge));
    for v in ticks(y0, y1) {
        painter.text(pos2(plot.left() - 8.0, sy(v)), Align2::RIGHT_CENTER, fmt(v), font(Face::Num, 13.0), p.soft);
    }
    for v in ticks(x0, x1) {
        painter.text(pos2(sx(v), plot.bottom() + 8.0), Align2::CENTER_TOP, fmt(v), font(Face::Num, 13.0), p.soft);
    }
    painter.text(pos2(plot.center().x, rect.bottom() - 4.0), Align2::CENTER_BOTTOM, &st.x, font(Face::Body, 13.0), p.soft);
    let yl = painter.layout_no_wrap(st.y.clone(), font(Face::Body, 13.0), p.soft);
    painter.add(egui::epaint::TextShape::new(pos2(rect.left() + 6.0, plot.center().y + yl.size().x / 2.0), yl, p.soft).with_angle(-std::f32::consts::FRAC_PI_2));

    let hover = resp.hover_pos().and_then(|m| pts.iter().take(4000).map(|q| (q, pos2(sx(q.x), sy(q.y)))).filter(|(_, c)| c.distance(m) <= 14.0).min_by(|a, b| a.1.distance(m).total_cmp(&b.1.distance(m))));
    for q in pts.iter().take(4000) {
        let c = pos2(sx(q.x), sy(q.y));
        let on = hover.as_ref().is_some_and(|(h, _)| std::ptr::eq(*h, q));
        painter.circle(c, if on { 7.0 } else { 4.5 }, p.route.gamma_multiply(if on { 1.0 } else { 0.6 }), Stroke::new(if on { 2.5 } else { 1.0 }, if on { p.accent } else { p.panel }));
    }
    let mut by: std::collections::BTreeMap<i64, Vec<f64>> = Default::default();
    for q in &pts {
        by.entry((q.x * 1000.0) as i64).or_default().push(q.y);
    }
    let mean: Vec<egui::Pos2> = by.iter().map(|(k, ys)| pos2(sx(*k as f64 / 1000.0), sy(ys.iter().sum::<f64>() / ys.len() as f64))).collect();
    painter.add(egui::Shape::line(mean.clone(), Stroke::new(5.0, p.panel)));
    painter.add(egui::Shape::line(mean, Stroke::new(2.0, p.accent)));
    if let Some((q, c)) = hover {
        ui.output_mut(|o| o.cursor_icon = CursorIcon::PointingHand);
        let text = format!("{}: {} {}, {} {}", q.id, st.x, fmt(q.x), st.y, fmt(q.y));
        let g = ui.painter().layout_no_wrap(text, font(Face::Num, 13.0), p.bg);
        let r = egui::Rect::from_min_size(c + vec2(10.0, -30.0), g.size() + vec2(14.0, 8.0)).translate(vec2((plot.right() - (c.x + 10.0 + g.size().x + 14.0)).min(0.0), 0.0));
        ui.painter().rect_filled(r, 3.0, p.ink);
        ui.painter().galley(r.min + vec2(7.0, 4.0), g, p.bg);
        if resp.clicked() {
            env.acts.push(Action::Go(Route::Balance, Some(q.id.clone())));
        }
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 4.5, p.route);
        ui.label(RichText::new(tr("registro")).color(p.soft));
        let (r, _) = ui.allocate_exact_size(vec2(22.0, 14.0), Sense::hover());
        ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(2.0, p.accent));
        ui.label(RichText::new(tf("promedio por {}", &[&st.x])).color(p.soft));
    });
    ui.add_space(10.0);
    egui::CollapsingHeader::new(RichText::new(tr("Los mismos datos como tablas")).font(font(Face::Body, 14.0)).color(p.ink)).show(ui, |ui| {
        h3(ui, &p, &tf("Promedio por {}", &[&st.x]));
        egui::Grid::new("bal-mean").num_columns(3).spacing(vec2(24.0, 4.0)).show(ui, |ui| {
            for h in [st.x.as_str(), &tf("{} (promedio)", &[&st.y]), tr("registros")] {
                ui.label(RichText::new(h).font(font(Face::BodyBold, 14.0)));
            }
            ui.end_row();
            for (k, ys) in &by {
                ui.label(num(&p, fmt(*k as f64 / 1000.0), 14.0));
                ui.label(num(&p, fmt((ys.iter().sum::<f64>() / ys.len() as f64 * 10.0).round() / 10.0), 14.0));
                ui.label(num(&p, ys.len().to_string(), 14.0));
                ui.end_row();
            }
        });
        h3(ui, &p, tr("Cada registro"));
        let mut rows: Vec<&&Pt> = pts.iter().collect();
        rows.sort_by(|a, b| b.y.total_cmp(&a.y));
        egui::Grid::new("bal-rows").num_columns(3).spacing(vec2(24.0, 4.0)).show(ui, |ui| {
            for h in [tr("Registro"), st.x.as_str(), st.y.as_str()] {
                ui.label(RichText::new(h).font(font(Face::BodyBold, 14.0)));
            }
            ui.end_row();
            for q in rows.iter().take(st.shown) {
                if link(ui, &p, &q.id).clicked() {
                    env.acts.push(Action::Go(Route::Balance, Some(q.id.clone())));
                }
                ui.label(num(&p, fmt(q.x), 14.0));
                ui.label(num(&p, fmt(q.y), 14.0));
                ui.end_row();
            }
        });
        if st.shown < pts.len() && button(ui, &p, &tf("Mostrar más ({} restantes)", &[&(pts.len() - st.shown)]), Kind::Normal, true, true).clicked() {
            st.shown += 100;
        }
    });
    let _: Option<&Pal> = None;
}
