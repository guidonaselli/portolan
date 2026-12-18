use crate::core::i18n::{tr, tf, tn};
use super::theme::{Face, Pal, font, tint};
use super::widgets::*;
use super::{Action, Env, Route, motion};
use crate::core::contract::Step;
use crate::core::index::{Index, is_chain, neighbourhood};
use crate::core::layout::{Params, layered};
use eframe::egui::{self, Align2, CursorIcon, Frame, Margin, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, UiBuilder, Vec2, WidgetInfo, Role, pos2, text::LayoutJob, vec2};
use std::collections::HashMap;
use std::sync::Arc;

const NODE_W: f32 = 176.0;
const NODE_H: f32 = 100.0;
const CAP: usize = 120;

struct GNode {
    id: String,
    pos: Pos2,
    /// where the node was in the previous scene, so a re-centre slides survivors instead of teleporting them
    from: Pos2,
}

impl GNode {
    fn at(&self, k: f32) -> Pos2 {
        self.from + (self.pos - self.from) * k
    }
}

struct GEdge {
    a: usize,
    b: usize,
    cut: bool,
    minor: bool,
}

struct Scene {
    key: (usize, String, usize),
    nodes: Vec<GNode>,
    edges: Vec<GEdge>,
}

#[derive(Clone, Copy)]
struct Cam {
    center: Vec2,
    zoom: f32,
}

struct Travel {
    from: Cam,
    to: Cam,
    start: f64,
}

pub struct GraphState {
    depth: usize,
    only_cut: bool,
    scene: Option<Scene>,
    cam: Cam,
    travel: Option<Travel>,
    seen: HashMap<String, f64>,
    fitted: Option<(String, usize, usize)>,
    /// stage size at the last fit and whether the user has moved the camera since
    fit_size: (i32, i32),
    entered: f64,
    moved: bool,
    morph_start: f64,
}

impl Default for GraphState {
    fn default() -> Self {
        Self { depth: 2, only_cut: false, scene: None, cam: Cam { center: Vec2::ZERO, zoom: 1.0 }, travel: None, seen: HashMap::new(), fitted: None, fit_size: (0, 0), moved: false, entered: -1.0, morph_start: -10.0 }
    }
}

impl GraphState {
    pub fn invalidate(&mut self) {
        self.scene = None;
    }
}

fn scene(ix: &Arc<Index>, id: &str, depth: usize) -> Scene {
    let hood = neighbourhood(ix, id, depth, CAP);
    let at: HashMap<&str, usize> = hood.ids.iter().enumerate().map(|(i, n)| (*n, i)).collect();
    let mut edges = vec![];
    let mut pairs = vec![];
    for r in &hood.edges {
        // a prerequisite sits left of what it unlocks
        let (s, t) = if r.kind == "requires" { (&r.to, &r.from) } else { (&r.from, &r.to) };
        let (Some(&a), Some(&b)) = (at.get(s.as_str()), at.get(t.as_str())) else { continue };
        pairs.push((a, b));
        let cut = |n: &str| ix.get(n).is_some_and(|e| e.is_cut());
        edges.push(GEdge { a, b, cut: cut(&r.from) || cut(&r.to), minor: !is_chain(&r.kind) });
    }
    let placed = layered(hood.ids.len(), &pairs, &Params { node_w: NODE_W, node_h: NODE_H, node_sep: 34.0, rank_sep: 110.0 });
    let nodes = hood.ids.iter().zip(placed).map(|(n, q)| GNode { id: n.to_string(), pos: pos2(q.x, q.y), from: pos2(q.x, q.y) }).collect();
    Scene { key: (Arc::as_ptr(ix) as usize, id.to_string(), depth), nodes, edges }
}

fn fit(scene: &Scene, size: Vec2) -> Cam {
    let (mut lo, mut hi) = (vec2(f32::MAX, f32::MAX), vec2(f32::MIN, f32::MIN));
    for n in &scene.nodes {
        lo = lo.min(n.pos.to_vec2() - vec2(NODE_W / 2.0, NODE_H / 2.0));
        hi = hi.max(n.pos.to_vec2() + vec2(NODE_W / 2.0, NODE_H / 2.0));
    }
    if scene.nodes.is_empty() {
        return Cam { center: Vec2::ZERO, zoom: 1.0 };
    }
    let (w, h) = ((hi.x - lo.x) * 1.36, (hi.y - lo.y) * 1.36);
    Cam { center: (lo + hi) / 2.0, zoom: (size.x / w).min(size.y / h).clamp(0.3, 1.1) }
}

fn lerp_cam(a: Cam, b: Cam, t: f32) -> Cam {
    Cam { center: a.center + (b.center - a.center) * t, zoom: a.zoom + (b.zoom - a.zoom) * t }
}

fn bezier(a: Pos2, b: Pos2, n: usize) -> Vec<Pos2> {
    let c = ((b.x - a.x).abs() * 0.5).max(40.0);
    let (c1, c2) = (a + vec2(c, 0.0), b - vec2(c, 0.0));
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            pos2(u * u * u * a.x + 3.0 * u * u * t * c1.x + 3.0 * u * t * t * c2.x + t * t * t * b.x, u * u * u * a.y + 3.0 * u * u * t * c1.y + 3.0 * u * t * t * c2.y + t * t * t * b.y)
        })
        .collect()
}

pub fn graph(ui: &mut Ui, env: &mut Env, st: &mut GraphState, ix: &Arc<Index>, id: &str) {
    let p = env.p;
    let ctx = ui.ctx().clone();
    let Some(center) = ix.get(id) else {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            note(ui, &p, &tf("No existe el registro {}.", &[&id]));
            if link(ui, &p, tr("Volver al panorama")).clicked() {
                env.acts.push(Action::Go(Route::Home, None));
            }
        });
        return;
    };
    let now = motion::now(&ctx);
    let fresh = st.entered != env.route_started;
    st.entered = env.route_started;
    if fresh {
        st.seen.clear();
        st.fitted = None;
        st.travel = None;
    }
    if st.scene.as_ref().is_none_or(|s| s.key != (Arc::as_ptr(ix) as usize, id.to_string(), st.depth)) {
        let mut next = scene(ix, id, st.depth);
        if let Some(old) = st.scene.as_ref().filter(|_| !fresh) {
            let before: HashMap<&str, Pos2> = old.nodes.iter().map(|n| (n.id.as_str(), n.pos)).collect();
            for n in &mut next.nodes {
                if let Some(&q) = before.get(n.id.as_str()) {
                    n.from = q;
                }
            }
            st.morph_start = now;
        }
        st.scene = Some(next);
    }

    // bar
    Frame::new().fill(p.panel).inner_margin(Margin::symmetric(20, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(center.label()).font(font(Face::Head, 17.0)).color(p.ink));
            ui.label(id_text(&p, &center.id));
            ui.add_space(6.0);
            if button(ui, &p, tr("Solo lo cortado"), if st.only_cut { Kind::On } else { Kind::Normal }, true, false).clicked() {
                st.only_cut = !st.only_cut;
            }
            let mut d = st.depth;
            select(ui, &p, tr("Profundidad"), &mut d, &[(1, "1".to_string()), (2, "2".to_string()), (3, "3".to_string())]);
            st.depth = d;
            let n = st.scene.as_ref().map_or(0, |s| s.nodes.len());
            ui.label(num(&p, format!("{}{}", tn(n, "{} nodo", "{} nodos").replace(' ', "\u{a0}"), if n >= CAP { tr(" (recortado)") } else { "" }), 14.0).color(p.soft));
            if link(ui, &p, tr("volver a la lista")).clicked() {
                env.acts.push(Action::Go(Route::Type(center.kind.clone()), Some(center.id.clone())));
            }
            // the legend always takes its own row, so the bar breaks the same way in every language
            ui.end_row();
            super::grid::legend(ui, &p);
        });
    });
    let y = ui.cursor().top();
    ui.painter().hline(ui.max_rect().x_range(), y - 0.5, Stroke::new(1.0, p.line));

    let size = ui.available_size();
    let (rect, bg) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let scene = st.scene.as_ref().unwrap();
    let fit_key = (id.to_string(), st.depth, scene.nodes.len());
    if st.fitted.as_ref() != Some(&fit_key) {
        let to = fit(scene, rect.size());
        if st.fitted.is_none() {
            st.cam = to;
        } else {
            st.travel = Some(Travel { from: st.cam, to, start: now });
        }
        st.fitted = Some(fit_key);
        st.moved = false;
    }
    // the stage narrows when the sheet opens: glide to the new fit unless the user took the camera
    let size_key = (rect.width() as i32, rect.height() as i32);
    if size_key != st.fit_size {
        st.fit_size = size_key;
        if !st.moved {
            st.travel = Some(Travel { from: st.cam, to: fit(scene, rect.size()), start: now });
        }
    }
    if let Some(t) = &st.travel {
        let k = motion::since(&ctx, t.start, 0.0, 0.38);
        st.cam = lerp_cam(t.from, t.to, k);
        if k >= 0.999 {
            st.travel = None;
        }
    }
    // pan and zoom by hand cancel any travel in progress
    if bg.dragged() {
        st.cam.center -= bg.drag_delta() / st.cam.zoom;
        st.travel = None;
        st.moved = true;
    }
    if bg.hovered() {
        let (scroll, pinch, ptr) = ctx.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta(), i.pointer.hover_pos()));
        let f = (scroll * 0.0015).exp() * pinch;
        if (f - 1.0).abs() > 1e-4 {
            let before = st.cam;
            st.cam.zoom = (st.cam.zoom * f).clamp(0.15, 2.5);
            st.moved = true;
            if let Some(m) = ptr {
                let w = (m - rect.center()) / before.zoom + before.center;
                st.cam.center = w - (m - rect.center()) / st.cam.zoom;
            }
            st.travel = None;
        }
    }
    let cam = st.cam;
    let to_screen = |w: Pos2| rect.center() + (w.to_vec2() - cam.center) * cam.zoom;
    let painter = ui.painter().with_clip_rect(rect);
    let dim = motion::flag(&ctx, egui::Id::unique("graph-dim"), st.only_cut, 0.25);

    let morph = motion::since(&ctx, st.morph_start, 0.0, 0.38);

    // routes first, so the nodes sit on them
    for e in scene.edges.iter() {
        let (na, nb) = (&scene.nodes[e.a], &scene.nodes[e.b]);
        let started = *st.seen.entry(format!("e{}-{}", na.id, nb.id)).or_insert(now);
        let k = motion::since(&ctx, started, 0.0, 0.55);
        let (pa, pb) = (na.at(morph), nb.at(morph));
        let a = pos2(pa.x + 12.0, pa.y - NODE_H / 2.0 + 12.0);
        let b = pos2(pb.x - 12.0, pb.y - NODE_H / 2.0 + 12.0);
        let pts: Vec<Pos2> = bezier(a, b, 28).into_iter().map(to_screen).collect();
        let base = if e.minor { 0.6 } else { 1.0 };
        let fade = if e.cut { 1.0 } else { 1.0 - 0.85 * dim };
        let w = (if e.minor { 1.6 } else { 2.4 }) * cam.zoom.max(0.5);
        if e.cut {
            let stroke = Stroke::new(w, p.bad.gamma_multiply(k * base));
            painter.extend(Shape::dashed_line(&pts, stroke, 7.0 * cam.zoom.max(0.6), 5.0 * cam.zoom.max(0.6)));
        } else {
            let upto = ((pts.len() - 1) as f32 * k).ceil() as usize;
            painter.add(Shape::line(pts[..=upto.min(pts.len() - 1)].to_vec(), Stroke::new(w, p.route.gamma_multiply(base * fade))));
        }
    }

    let mut act: Option<Action> = None;
    for n in &scene.nodes {
        let Some(e) = ix.get(&n.id) else { continue };
        let started = *st.seen.entry(n.id.clone()).or_insert(now);
        let k = motion::since(&ctx, started, 0.0, 0.3);
        let fine = !e.is_cut();
        let alpha = k * (1.0 - 0.8 * dim * f32::from(fine));
        let at = n.at(morph);
        let top = pos2(at.x, at.y - NODE_H / 2.0);
        let z = cam.zoom;
        let c = to_screen(top + vec2(0.0, 12.0)) + vec2(0.0, (1.0 - k) * 6.0 * z);
        let hit = Rect::from_min_size(c - vec2(NODE_W * z / 2.0, 14.0 * z), vec2(NODE_W * z, 88.0 * z));
        let resp = ui.interact(hit.intersect(rect), egui::Id::unique(("gnode", &n.id)), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} {}", e.label(), e.kind)));
        if resp.hovered() {
            ui.output_mut(|o| o.cursor_icon = CursorIcon::PointingHand);
        }
        let hov = motion::flag(&ctx, resp.id.with("h"), resp.hovered(), 0.16);
        let current = n.id == id;
        let r = 12.0 * z * (1.0 + 0.12 * f32::from(current) + 0.06 * hov);
        if current {
            painter.circle_stroke(c, r + 3.0 * z, Stroke::new(6.0 * z, tint(p.accent, 28.0 * alpha)));
        }
        painter.circle_filled(c, r, p.panel.gamma_multiply(alpha));
        ring(&painter, &p, c, r - 2.0 * z, 4.0 * z, e.steps().iter().fold(Ring::Plain, |a, (_, s)| match (a, s) {
            (Ring::Cut, _) | (_, Step::No) => Ring::Cut,
            (Ring::Hand, _) | (_, Step::Hand) => Ring::Hand,
            _ => Ring::Whole,
        }), alpha);
        if e.status.is_none() {
            ring(&painter, &p, c, r - 2.0 * z, 4.0 * z, Ring::Plain, alpha);
        }
        let mut job = LayoutJob::simple(e.label().to_string(), font(Face::Head, (13.0 * z).max(11.0)), p.ink.gamma_multiply(alpha), NODE_W * z);
        job.halign = egui::Align::Center;
        job.wrap.max_rows = 2;
        job.wrap.overflow_character = Some('…');
        let g = painter.layout_job(job);
        let ty = c.y + r + 4.0 * z;
        painter.galley(pos2(c.x - g.size().x / 2.0 - (g.rect.center().x - g.size().x / 2.0).min(0.0) * 0.0, ty), g.clone(), p.ink);
        let t = painter.layout_no_wrap(format!("{} {}", e.kind, e.short_id()), font(Face::Body, (11.5 * z).max(10.0)), p.soft.gamma_multiply(alpha));
        painter.galley(pos2(c.x - t.size().x / 2.0, ty + g.size().y), t.clone(), p.soft);
        if let Some(_) = &e.status {
            let steps = e.steps();
            let w = pips_width(steps.len()) * z;
            paint_pips(&painter, &p, pos2(c.x - w / 2.0, ty + g.size().y + t.size().y + 8.0 * z), &steps, z, alpha);
        }
        if resp.has_focus() {
            painter.rect_stroke(hit, 3.0, Stroke::new(2.0, p.accent), egui::StrokeKind::Outside);
        }
        if resp.double_clicked() {
            act = Some(Action::Go(Route::Graph(n.id.clone()), Some(n.id.clone())));
        } else if resp.clicked() {
            act = Some(Action::Go(Route::Graph(id.to_string()), Some(n.id.clone())));
        }
    }
    if let Some(a) = act {
        env.acts.push(a);
    }

    // zoom controls and the list that stands for the canvas
    let mut zoom_by = 1.0;
    let mut refit = false;
    ui.scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(rect.left_bottom() + vec2(12.0, -12.0 - 3.0 * 36.0), vec2(36.0, 3.0 * 36.0))), |ui| {
        if icon_button(ui, &p, "plus", tr("Acercar")).clicked() {
            zoom_by = 1.25;
        }
        if icon_button(ui, &p, "minus", tr("Alejar")).clicked() {
            zoom_by = 0.8;
        }
        if icon_button(ui, &p, "fit", tr("Encuadrar todo")).clicked() {
            refit = true;
        }
    });
    if zoom_by != 1.0 {
        st.cam.zoom = (st.cam.zoom * zoom_by).clamp(0.15, 2.5);
        st.travel = None;
        st.moved = true;
    }
    if refit {
        let to = fit(st.scene.as_ref().unwrap(), rect.size());
        st.travel = Some(Travel { from: st.cam, to, start: now });
        st.moved = false;
    }
    let list: Vec<(String, String, bool)> = st.scene.as_ref().unwrap().nodes.iter().filter_map(|n| ix.get(&n.id)).map(|e| (e.id.clone(), format!("{} · {} {}", e.label(), e.kind, e.short_id()), e.is_cut())).collect();
    egui::Area::new(egui::Id::unique("graph-list")).order(egui::Order::Middle).pivot(Align2::RIGHT_BOTTOM).fixed_pos(rect.right_bottom() - vec2(12.0, 12.0)).show(&ctx, |ui| {
        Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.line)).corner_radius(3).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
            ui.set_opacity(motion::since(&ctx, env.route_started, 0.0, 0.22));
            ui.set_max_width(320.0);
            egui::CollapsingHeader::new(RichText::new(tf("Lista equivalente ({})", &[&list.len()])).font(font(Face::Body, 13.0)).color(p.ink)).show(ui, |ui| {
                egui::ScrollArea::vertical().max_height((rect.height() * 0.4).max(80.0)).show(ui, |ui| {
                    for (nid, text, cut) in &list {
                        if link(ui, &p, &format!("{text}{}", if *cut { tr(" — cortada") } else { "" })).clicked() {
                            env.acts.push(Action::Go(Route::Graph(id.to_string()), Some(nid.clone())));
                        }
                    }
                });
            });
        });
    });
}

#[derive(Clone, Copy)]
enum Ring {
    Plain,
    Whole,
    Cut,
    Hand,
}

/// the node's ring: solid when whole, dashed when cut, dotted when to be proved by hand
fn ring(painter: &egui::Painter, p: &Pal, c: Pos2, r: f32, w: f32, kind: Ring, alpha: f32) {
    let col = |c: egui::Color32| c.gamma_multiply(alpha);
    match kind {
        Ring::Plain => {
            painter.circle_stroke(c, r, Stroke::new(w, col(p.edge)));
        }
        Ring::Whole => {
            painter.circle_stroke(c, r, Stroke::new(w, col(p.ok)));
        }
        Ring::Cut => {
            for i in 0..8 {
                let a0 = i as f32 / 8.0 * std::f32::consts::TAU;
                let pts: Vec<Pos2> = (0..=6).map(|s| a0 + s as f32 / 6.0 * std::f32::consts::TAU / 8.0 * 0.62).map(|a| c + vec2(a.cos(), a.sin()) * r).collect();
                painter.add(Shape::line(pts, Stroke::new(w, col(p.bad))));
            }
        }
        Ring::Hand => {
            for i in 0..12 {
                let a = i as f32 / 12.0 * std::f32::consts::TAU;
                painter.circle_filled(c + vec2(a.cos(), a.sin()) * r, w * 0.5, col(p.warn));
            }
        }
    }
}
