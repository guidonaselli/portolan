//! The studio window: shell (bar, areas, stage, sheet, palette), routing, background jobs and persistence.
use crate::core::i18n::{self, Lang, tf, tr};
mod balance;
mod graph;
mod grid;
mod home;
mod icons;
mod motion;
mod palette;
mod problems;
mod sheet;
mod shots;
mod theme;
mod widgets;

use crate::core::contract::ExportDoc;
use crate::core::error::{Result as StudioResult, StudioError};
use crate::core::index::{Index, type_label};
use crate::core::patch::Patch;
use crate::core::workspace::{Preview, Workspace};
use eframe::egui::{self, Align, Align2, CursorIcon, Frame, Layout, Margin, Order, Panel, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, Role, pos2, vec2};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::Arc;
use theme::{DARK, Face, LIGHT, Pal, font, tint};
use widgets::{Kind, button, button_named};

#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    Home,
    Problems,
    Balance,
    Type(String),
    Graph(String),
}

pub enum Action {
    Go(Route, Option<String>),
    Sheet(Option<String>),
    Reload,
    Element { id: String, path: String, sha256: String, start: usize, end: usize },
    Preview(Patch),
    Save { patch: Patch, note: String },
    Append { path: String, element: serde_json::Value, note: String, target: Target },
}

#[derive(Clone, Copy, PartialEq)]
pub enum Target {
    Mark,
    Annotation,
}

/// what a view needs from the shell, and where it puts what it wants the shell to do
pub struct Env {
    pub p: Pal,
    pub acts: Vec<Action>,
    pub sheet: Option<String>,
    pub route_started: f64,
}

enum Msg {
    Export(StudioResult<ExportDoc>),
    Element { id: String, r: StudioResult<String> },
    Preview(StudioResult<Preview>),
    Saved { r: StudioResult<Preview>, note: String },
    Appended { r: StudioResult<Preview>, note: String, target: Target },
}

pub struct App {
    ws: Result<Workspace, String>,
    ix: Option<Arc<Index>>,
    load_error: Option<String>,
    reload_error: Option<String>,
    exporting: bool,
    stale: Arc<AtomicBool>,
    route: Route,
    sheet_id: Option<String>,
    history: Vec<(Route, Option<String>)>,
    route_started: f64,
    dark: bool,
    palette: Option<palette::PaletteState>,
    notice: Option<String>,
    notice_started: f64,
    notice_closing: Option<f64>,
    notice_pulse: f64,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    sheet: sheet::SheetState,
    grid: grid::GridState,
    problems: problems::ProblemsState,
    balance: balance::BalanceState,
    graph: graph::GraphState,
    last_motion_check: f64,
    shots: Option<shots::Run>,
    shot_pointer: Option<(f32, f32, bool)>,
    shot_down: bool,
    /// the record the sheet last showed, kept while it slides out after closing
    sheet_shown: Option<String>,
    manual_shot: shots::Slot,
    _watcher: Option<notify::RecommendedWatcher>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, root: Option<std::path::PathBuf>, shots_dir: Option<std::path::PathBuf>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        motion::set_reduced(motion::system_prefers_reduced());
        i18n::set(cc.storage.and_then(|s| s.get_string("lang")).and_then(|l| i18n::from_code(&l)).unwrap_or_else(i18n::system));
        let dark = cc.storage.and_then(|s| s.get_string("theme")).map(|t| t == "dark").unwrap_or_else(|| matches!(cc.egui_ctx.system_theme(), Some(egui::Theme::Dark)));
        let ws = match root {
            Some(r) => Workspace::open(&r).map_err(|e| e.message),
            None => Err(tr("No encontré studio.config.json: abrí el estudio desde la carpeta del repo o pasá --root <carpeta>.").to_string()),
        };
        let (tx, rx) = channel();
        let stale = Arc::new(AtomicBool::new(false));
        let watcher = ws.as_ref().ok().and_then(|w| watch(w, stale.clone(), cc.egui_ctx.clone()));
        let mut app = Self {
            ws,
            ix: None,
            load_error: None,
            reload_error: None,
            exporting: false,
            stale,
            route: Route::Home,
            sheet_id: None,
            history: vec![],
            route_started: 0.0,
            dark,
            palette: None,
            notice: None,
            notice_started: 0.0,
            notice_closing: None,
            notice_pulse: -10.0,
            tx,
            rx,
            sheet: Default::default(),
            grid: Default::default(),
            problems: Default::default(),
            balance: Default::default(),
            graph: Default::default(),
            last_motion_check: 0.0,
            shots: None,
            shot_pointer: None,
            shot_down: false,
            sheet_shown: None,
            manual_shot: Default::default(),
            _watcher: watcher,
        };
        app.start_export(&cc.egui_ctx);
        app.shots = shots_dir.map(|d| shots::Run::new(d, shots_scenes()));
        app
    }

    fn spawn(&self, ctx: &egui::Context, job: impl FnOnce() -> Msg + Send + 'static) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(job());
            ctx.request_repaint();
        });
    }

    fn start_export(&mut self, ctx: &egui::Context) {
        let Ok(ws) = self.ws.clone() else { return };
        if self.exporting {
            return;
        }
        self.exporting = true;
        self.spawn(ctx, move || Msg::Export(ws.run_export(&ws.root)));
    }

    /// a notice already on screen is replaced in place and pulses, so a second save is visible
    fn raise_notice(&mut self, ctx: &egui::Context, note: String) {
        if self.notice.is_some() && self.notice_closing.is_none() {
            self.notice_pulse = motion::now(ctx);
        } else {
            self.notice_started = 0.0;
        }
        self.notice_closing = None;
        self.notice = Some(note);
    }

    fn go(&mut self, ctx: &egui::Context, route: Route, sheet: Option<String>) {
        if route != self.route || sheet != self.sheet_id {
            self.history.push((self.route.clone(), self.sheet_id.clone()));
            self.history.truncate(100);
        }
        if !same_view(&route, &self.route) {
            self.route_started = motion::now(ctx);
            match &route {
                Route::Type(_) => self.grid = Default::default(),
                Route::Problems => self.problems = Default::default(),
                _ => {}
            }
        }
        self.route = route;
        self.sheet_id = sheet;
    }

    fn drain(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Export(r) => {
                    self.exporting = false;
                    match r {
                        Ok(doc) => {
                            if self.ix.is_none() {
                                self.route_started = motion::now(ctx);
                            }
                            self.ix = Some(Arc::new(Index::build(doc)));
                            self.graph.invalidate();
                            self.stale.store(false, Ordering::Relaxed);
                            self.reload_error = None;
                            self.load_error = None;
                        }
                        Err(e) if self.ix.is_none() => self.load_error = Some(e.message),
                        Err(e) => self.reload_error = Some(e.message),
                    }
                }
                Msg::Element { id, r } => self.sheet.on_element(&id, r),
                Msg::Preview(r) => self.sheet.on_preview(r),
                Msg::Saved { r, note } => match r {
                    Ok(_) => {
                        self.sheet.on_saved();
                        self.raise_notice(ctx, note);
                        self.start_export(ctx);
                    }
                    Err(e) => self.sheet.on_save_error(e),
                },
                Msg::Appended { r, note, target } => match r {
                    Ok(_) => {
                        self.sheet.on_appended(target, None);
                        self.raise_notice(ctx, note);
                        self.start_export(ctx);
                    }
                    Err(e) => self.sheet.on_appended(target, Some(e.message)),
                },
            }
        }
    }

    fn run(&mut self, ctx: &egui::Context, acts: Vec<Action>) {
        for a in acts {
            match a {
                Action::Go(r, s) => self.go(ctx, r, s),
                Action::Sheet(s) => {
                    let r = self.route.clone();
                    self.go(ctx, r, s)
                }
                Action::Reload => self.start_export(ctx),
                Action::Element { id, path, sha256, start, end } => {
                    let (Ok(ws), Some(ix)) = (self.ws.clone(), self.ix.clone()) else { continue };
                    self.spawn(ctx, move || Msg::Element { id, r: ws.element(&ix.doc, &path, &sha256, start, end) });
                }
                Action::Preview(patch) => {
                    let (Ok(ws), Some(ix)) = (self.ws.clone(), self.ix.clone()) else { continue };
                    self.spawn(ctx, move || Msg::Preview(ws.preview(&ix.doc, &patch)));
                }
                Action::Save { patch, note } => {
                    let (Ok(ws), Some(ix)) = (self.ws.clone(), self.ix.clone()) else { continue };
                    self.spawn(ctx, move || Msg::Saved { r: ws.save(&ix.doc, &patch), note });
                }
                Action::Append { path, element, note, target } => {
                    let (Ok(ws), Some(ix)) = (self.ws.clone(), self.ix.clone()) else { continue };
                    self.spawn(ctx, move || Msg::Appended { r: ws.append(&ix.doc, &path, &element), note, target });
                }
            }
        }
    }
}

fn watch(ws: &Workspace, stale: Arc<AtomicBool>, ctx: egui::Context) -> Option<notify::RecommendedWatcher> {
    use notify::{RecursiveMode, Watcher};
    let (tx, rx) = channel::<()>();
    let mut w = notify::recommended_watcher(move |_| {
        let _ = tx.send(());
    })
    .ok()?;
    let mut any = false;
    for rel in &ws.config.watch {
        let dir = ws.root.join(rel);
        if dir.exists() && w.watch(&dir, RecursiveMode::Recursive).is_ok() {
            any = true;
        }
    }
    // 400 ms of quiet after the last change, so a save that touches several files raises one notice
    std::thread::spawn(move || {
        while rx.recv().is_ok() {
            while rx.recv_timeout(std::time::Duration::from_millis(400)).is_ok() {}
            stale.store(true, Ordering::Relaxed);
            ctx.request_repaint();
        }
    });
    any.then_some(w)
}

impl eframe::App for App {
    /// review captures only: puts the pointer where the scene asks, to show hover and pressed
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        let m = egui::Modifiers::NONE;
        match self.shot_pointer {
            Some((x, y, down)) => {
                let pos = pos2(x, y);
                raw.events.push(egui::Event::PointerMoved(pos));
                if down != self.shot_down {
                    raw.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: down, modifiers: m });
                    self.shot_down = down;
                }
            }
            None if self.shot_down => {
                // leave the widget before releasing so the held press never becomes a click
                raw.events.push(egui::Event::PointerGone);
                raw.events.push(egui::Event::PointerButton { pos: pos2(0.0, 0.0), button: egui::PointerButton::Primary, pressed: false, modifiers: m });
                self.shot_down = false;
            }
            None => {}
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = motion::now(&ctx);
        if now - self.last_motion_check > 3.0 {
            self.last_motion_check = now;
            motion::set_reduced(motion::system_prefers_reduced());
        }
        self.drain(&ctx);
        self.drive_shots(&ctx);
        let k = motion::flag(&ctx, egui::Id::unique("theme"), self.dark, 0.22);
        let p = Pal::lerp(&LIGHT, &DARK, k);
        theme::apply(&ctx, &p, self.dark);
        ui.painter().rect_filled(ui.max_rect(), 0.0, p.bg);

        let mut env = Env { p, acts: vec![], sheet: self.sheet_id.clone(), route_started: self.route_started };
        self.shortcuts(&ctx, &mut env);
        self.bar(ui, &mut env);
        let Some(ix) = self.ix.clone() else {
            self.waiting(ui, &mut env);
            let acts = std::mem::take(&mut env.acts);
            self.run(&ctx, acts);
            return;
        };
        self.nav(ui, &mut env, &ix);
        self.sheet_panel(ui, &mut env, &ix);
        self.stage(ui, &mut env, &ix);
        self.overlays(ui, &mut env, &ix);
        let acts = std::mem::take(&mut env.acts);
        self.run(&ctx, acts);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("theme", if self.dark { "dark" } else { "light" }.to_string());
        storage.set_string("lang", i18n::code(i18n::lang()).to_string());
    }
}

fn shots_scenes() -> Vec<shots::Scene> {
    let mut v = vec![];
    for dark in [false, true] {
        let t = if dark { "dark" } else { "light" };
        let mut add = |n: &str, route: Route, sheet: Option<&str>| v.push(shots::Scene { name: format!("{n}-{t}"), route, sheet: sheet.map(String::from), dark, pointer: None });
        add("home", Route::Home, None);
        add("quests", Route::Type("quest".into()), None);
        add("quests-sheet", Route::Type("quest".into()), Some("quest:1001"));
        add("backlog", Route::Type("backlog".into()), None);
        add("graph", Route::Graph("quest:1001".into()), Some("quest:1001"));
        add("balance", Route::Balance, None);
        add("problems", Route::Problems, None);
        for (n, route, sheet, x, y, down) in [
            ("hover-nav", Route::Home, None, 67.0, 164.0, false),
            ("hover-button", Route::Home, None, 1035.0, 25.0, false),
            ("pressed-button", Route::Home, None, 1035.0, 25.0, true),
            ("hover-confirm", Route::Type("quest".into()), Some("quest:1001"), 1218.0, 315.0, false),
        ] {
            v.push(shots::Scene { name: format!("{n}-{t}"), route, sheet: sheet.map(String::from), dark, pointer: Some((x, y, down)) });
        }
    }
    v
}

impl App {
    fn drive_shots(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::F12)) {
            shots::request(ctx, &self.manual_shot);
        }
        let manual = self.manual_shot.lock().unwrap().take();
        if self.shots.is_none() {
            if let Some(img) = manual {
                let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("Screenshots"))).unwrap_or_default();
                let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                shots::save(&dir, &format!("studio-{stamp}"), &img);
            }
            return;
        }
        if self.ix.is_none() {
            return;
        }
        let Some(mut run) = self.shots.take() else { return };
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1280.0, 800.0)));
        let (scene, done) = run.step(ctx);
        self.shot_pointer = scene.and_then(|s| s.pointer);
        if let Some(s) = scene {
            let (route, sheet, dark) = (s.route.clone(), s.sheet.clone(), s.dark);
            if route != self.route || sheet != self.sheet_id || dark != self.dark {
                self.go(ctx, route, sheet);
                self.dark = dark;
            }
        }
        if done {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.shots = Some(run);
    }

    fn shortcuts(&mut self, ctx: &egui::Context, env: &mut Env) {
        let (palette, esc, back) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::K),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                i.consume_key(egui::Modifiers::ALT, egui::Key::ArrowLeft),
            )
        });
        if palette {
            match &mut self.palette {
                Some(st) => st.begin_close(motion::now(ctx)),
                None => self.palette = Some(Default::default()),
            }
        } else if esc {
            if let Some(st) = &mut self.palette {
                st.begin_close(motion::now(ctx));
            } else if self.sheet_id.is_some() {
                env.acts.push(Action::Sheet(None));
            }
        }
        if back && let Some((r, s)) = self.history.pop() {
            let was = self.route.clone();
            self.route = r.clone();
            self.sheet_id = s;
            if !same_view(&was, &r) {
                self.route_started = motion::now(ctx);
            }
        }
    }

    fn waiting(&mut self, ui: &mut Ui, env: &mut Env) {
        let p = env.p;
        Frame::new().inner_margin(Margin::symmetric(28, 24)).show(ui, |ui| {
            if let Err(e) = &self.ws {
                widgets::h1(ui, &p, tr("No se pudo abrir el repo"));
                widgets::error_text(ui, &p, e);
            } else if let Some(e) = &self.load_error {
                widgets::h1(ui, &p, tr("No se pudo leer el contenido"));
                widgets::error_text(ui, &p, e);
                ui.add_space(8.0);
                if button(ui, &p, tr("Reintentar"), Kind::Normal, true, false).clicked() {
                    env.acts.push(Action::Reload);
                }
            } else {
                widgets::h1(ui, &p, tr("Leyendo el contenido…"));
                widgets::note(ui, &p, tr("El exportador corre los validadores del juego; tarda unos segundos."));
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            }
        });
    }

    fn bar(&mut self, ui: &mut Ui, env: &mut Env) {
        let p = env.p;
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized).unwrap_or(false);
        Panel::top("bar").exact_size(BAR_H).frame(Frame::new().fill(p.panel)).show(ui, |ui| {
            let full = ui.max_rect();
            // the whole strip is the window's handle: drag to move, double click to maximize
            let handle = ui.interact(full, egui::Id::unique("bar-handle"), Sense::click_and_drag());
            if handle.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if handle.double_clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            }
            let painter = ui.painter().clone();
            painter.hline(full.x_range(), full.bottom() - 0.5, Stroke::new(1.0, p.line));
            // brand: the atlas mark, the name, and a short route line that ties it to the content below
            let mid = full.left_center() + vec2(30.0, 0.0);
            widgets::brand(&painter, mid, 12.0, &p, motion::now(&ctx));
            if !motion::reduced() && motion::now(&ctx) < 0.7 {
                ctx.request_repaint();
            }
            let name = painter.layout_no_wrap("Content Studio".into(), font(Face::Head, 17.0), p.ink);
            painter.galley(pos2(full.left() + 52.0, mid.y - 17.0), name.clone(), p.ink);
            painter.text(pos2(full.left() + 53.0, mid.y + 11.0), Align2::LEFT_CENTER, tr("Mapa de contenido"), font(Face::HeadItalic, 12.0), p.soft);
            painter.hline(full.left() + 52.0..=full.left() + 52.0 + name.size().x, full.bottom() - 1.5, Stroke::new(2.0, p.accent));

            // search, centred in the strip
            let sr = Rect::from_center_size(full.center(), vec2(320.0, 30.0));
            let resp = ui.interact(sr, egui::Id::unique("bar-search"), Sense::click());
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, tr("Buscar (Ctrl+K)")));
            let h = motion::flag(&ctx, resp.id.with("h"), resp.hovered(), 0.16);
            if resp.hovered() {
                ui.output_mut(|o| o.cursor_icon = CursorIcon::PointingHand);
            }
            painter.rect_filled(sr, 15.0, theme::tint(p.accent, 6.0 + 6.0 * h));
            painter.rect_stroke(sr, 15.0, Stroke::new(1.0, theme::mix(p.edge, p.accent, h)), StrokeKind::Inside);
            icons::paint(&painter, sr.left_center() + vec2(18.0, 0.0), 16.0, "search", p.soft);
            painter.text(sr.left_center() + vec2(34.0, 0.0), Align2::LEFT_CENTER, tr("Buscar…"), font(Face::Body, 14.0), p.soft);
            painter.text(sr.right_center() - vec2(14.0, 0.0), Align2::RIGHT_CENTER, "Ctrl K", font(Face::Mono, 11.0), p.soft);
            if resp.has_focus() {
                widgets::focus_ring(ui, &p, sr, 15.0);
            }
            if resp.clicked() {
                self.palette = Some(Default::default());
            }

            // window controls, flush with the edge
            let mut x = full.right();
            for (icon, name, danger) in [("close", tr("Cerrar ventana"), true), (if maximized { "restore" } else { "maximize" }, if maximized { tr("Restaurar") } else { tr("Maximizar") }, false), ("minimize", tr("Minimizar"), false)] {
                let r = Rect::from_min_max(pos2(x - 46.0, full.top()), pos2(x, full.bottom() - 1.0));
                x -= 46.0;
                if widgets::window_button(ui, &p, r, icon, name, danger).clicked() {
                    ctx.send_viewport_cmd(match icon {
                        "close" => egui::ViewportCommand::Close,
                        "minimize" => egui::ViewportCommand::Minimized(true),
                        _ => egui::ViewportCommand::Maximized(!maximized),
                    });
                }
            }
            // app actions to the left of them
            let area = Rect::from_min_max(pos2(sr.right() + 12.0, full.top()), pos2(x - 8.0, full.bottom()));
            let mut row = ui.new_child(UiBuilder::new().max_rect(area).layout(Layout::right_to_left(Align::Center)));
            let current = if i18n::lang() == Lang::Es { "ES" } else { "EN" };
            if button_named(&mut row, &p, current, tr("Idioma"), Kind::Normal, true, true).clicked() {
                i18n::set(if i18n::lang() == Lang::Es { Lang::En } else { Lang::Es });
            }
            if widgets::icon_button(&mut row, &p, if self.dark { "sun" } else { "moon" }, if self.dark { tr("Pasar a claro") } else { tr("Pasar a oscuro") }).clicked() {
                self.dark = !self.dark;
            }
            if self.stale.load(Ordering::Relaxed) {
                let r = button(&mut row, &p, tr("Los archivos cambiaron: recargar"), Kind::Normal, !self.exporting, false);
                row.painter().rect_stroke(r.rect, 3.0, Stroke::new(1.0, p.warn), StrokeKind::Inside);
                if r.clicked() {
                    env.acts.push(Action::Reload);
                }
            } else if widgets::icon_button(&mut row, &p, "refresh", if self.exporting { tr("Exportando…") } else { tr("Recargar") }).clicked() && !self.exporting {
                env.acts.push(Action::Reload);
            }
        });
        if let Some(e) = self.reload_error.clone() {
            banner(ui, &p, &tf("No se pudo volver a exportar: {}. Lo que ves es la última exportación buena.", &[&e]), |act| match act {
                BannerAct::Retry => env.acts.push(Action::Reload),
                BannerAct::Close => self.reload_error = None,
            }, true);
        }
        if !maximized {
            resize_edges(&ctx);
        }
    }

    fn nav(&mut self, ui: &mut Ui, env: &mut Env, ix: &Index) {
        let p = env.p;
        Panel::left("areas").exact_size(232.0).frame(Frame::new().fill(p.panel).inner_margin(Margin::same(12))).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let mut item = |ui: &mut Ui, icon: &str, label: &str, count: Option<usize>, to: Route| {
                    let here = self.route == to;
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
                    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, here, label));
                    if resp.hovered() {
                        ui.output_mut(|o| o.cursor_icon = CursorIcon::PointingHand);
                    }
                    let h = motion::flag(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.16);
                    let cur = motion::flag(ui.ctx(), resp.id.with("cur"), here, 0.24);
                    ui.painter().rect_filled(rect, 3.0, tint(p.accent, 8.0 * h * (1.0 - cur) + 14.0 * cur));
                    if cur > 0.0 {
                        let hgt = (rect.height() - 16.0) * cur;
                        ui.painter().rect_filled(Rect::from_center_size(pos2(rect.left() - 12.0 + 1.5 + 12.0, rect.center().y), vec2(3.0, hgt)).translate(vec2(-12.0, 0.0)), 1.5, p.accent);
                    }
                    icons::paint(ui.painter(), rect.left_center() + vec2(17.0, 0.0), 18.0, icon, p.ink);
                    let face = if here { Face::BodyBold } else { Face::Body };
                    ui.painter().text(rect.left_center() + vec2(36.0, 0.0), Align2::LEFT_CENTER, label, font(face, 14.0), p.ink);
                    if let Some(n) = count {
                        ui.painter().text(rect.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, n.to_string(), font(Face::Num, 13.0), p.soft);
                    }
                    if resp.has_focus() {
                        widgets::focus_ring(ui, &p, rect, 3.0);
                    }
                    if resp.clicked() {
                        env.acts.push(Action::Go(to, None));
                    }
                };
                item(ui, "home", tr("Panorama"), None, Route::Home);
                section(ui, &p, tr("Áreas"));
                for t in ix.types_by_relevance() {
                    item(ui, &t.id, type_label(&t.id), Some(ix.of_type(&t.id).len()), Route::Type(t.id.clone()));
                }
                section(ui, &p, tr("Seguimiento"));
                item(ui, "balance", tr("Balance"), None, Route::Balance);
                item(ui, "problems", tr("Problemas"), Some(ix.doc.problems.len()), Route::Problems);
            });
        });
    }

    fn sheet_panel(&mut self, ui: &mut Ui, env: &mut Env, ix: &Index) {
        let p = env.p;
        let open = self.sheet_id.as_deref().and_then(|id| ix.get(id)).is_some();
        let t = motion::flag(ui.ctx(), egui::Id::unique("sheet-open"), open, if open { 0.22 } else { 0.14 });
        if open {
            self.sheet_shown = self.sheet_id.clone();
        }
        if t <= 0.001 {
            self.sheet_shown = None;
            return;
        }
        const W: f32 = 380.0;
        // the stage gives up the full width at once (one reflow, not one per frame); only the sheet slides
        Panel::right("sheet").exact_size(W).frame(Frame::new().fill(p.bg)).show(ui, |ui| {
            let r = ui.max_rect();
            let slide = (1.0 - t) * W * 0.4;
            let full = Rect::from_min_size(pos2(r.right() - W + slide, r.top()), vec2(W, r.height()));
            let mut inner = ui.new_child(UiBuilder::new().max_rect(full));
            inner.set_clip_rect(r);
            inner.set_opacity(t);
            inner.painter().rect_filled(full, 0.0, p.panel);
            if let Some(e) = self.sheet_shown.as_deref().and_then(|id| ix.get(id)) {
                sheet::show(&mut inner, env, &mut self.sheet, ix, e, t);
            }
        });
    }

    fn stage(&mut self, ui: &mut Ui, env: &mut Env, ix: &Arc<Index>) {
        let p = env.p;
        let flush = matches!(self.route, Route::Graph(_));
        let margin = if flush { Margin::ZERO } else { Margin::symmetric(28, 24) };
        egui::CentralPanel::default().frame(Frame::new().fill(p.bg).inner_margin(margin)).show(ui, |ui| {
            rings(ui, &p);
            let started = self.route_started;
            let appear = motion::since(ui.ctx(), started, 0.0, 0.22);
            ui.set_opacity(appear);
            if let Some(id) = &self.sheet_id && ix.get(id).is_none() {
                banner(ui, &p, &tf("No existe el registro {}. Puede haber cambiado de id.", &[&id]), |a| {
                    if matches!(a, BannerAct::Close) {
                        env.acts.push(Action::Sheet(None))
                    }
                }, false);
            }
            match self.route.clone() {
                Route::Home => egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| home::home(ui, env, ix)).inner,
                Route::Problems => egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| problems::problems(ui, env, &mut self.problems, ix)).inner,
                Route::Balance => egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| balance::balance(ui, env, &mut self.balance, ix)).inner,
                Route::Type(t) => grid::grid(ui, env, &mut self.grid, ix, &t),
                Route::Graph(id) => graph::graph(ui, env, &mut self.graph, ix, &id),
            }
        });
    }

    fn overlays(&mut self, ui: &mut Ui, env: &mut Env, ix: &Index) {
        let p = env.p;
        let ctx = ui.ctx().clone();
        if let Some(mut st) = self.palette.take() {
            match palette::show(&ctx, env, &mut st, ix) {
                palette::Outcome::Keep => self.palette = Some(st),
                palette::Outcome::Close => {}
                palette::Outcome::Pick(id) => {
                    if let Some(e) = ix.get(&id) {
                        env.acts.push(Action::Go(Route::Type(e.kind.clone()), Some(id)));
                    }
                }
            }
        }
        if let Some(n) = self.notice.clone() {
            let mut close = false;
            if self.notice_started == 0.0 {
                self.notice_started = motion::now(&ctx);
            }
            let appear = match self.notice_closing {
                Some(c) => 1.0 - motion::since(&ctx, c, 0.0, 0.12),
                None => motion::since(&ctx, self.notice_started, 0.0, 0.2),
            };
            let pulse = 1.0 - motion::since(&ctx, self.notice_pulse, 0.0, 0.3);
            egui::Area::new(egui::Id::unique("notice")).order(Order::Foreground).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -18.0 + (1.0 - appear) * 8.0)).show(&ctx, |ui| {
                ui.set_opacity(appear);
                Frame::new().fill(theme::mix(p.ink, p.accent, pulse)).corner_radius(3).inner_margin(Margin::symmetric(16, 8)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&n).font(font(Face::Body, 14.0)).color(p.bg));
                        let r = ui.add(egui::Button::new(RichText::new(tr("Cerrar")).color(p.bg)).stroke(Stroke::new(1.0, p.bg)).fill(egui::Color32::TRANSPARENT));
                        close = r.clicked();
                    });
                });
            });
            if close {
                self.notice_closing.get_or_insert(motion::now(&ctx));
            }
            if self.notice_closing.is_some() && appear <= 0.001 {
                self.notice = None;
                self.notice_started = 0.0;
                self.notice_closing = None;
            }
        }
    }
}

/// moving inside one view (the graph re-centred, the sheet changed) keeps its entrance; another area or view replays it
fn same_view(a: &Route, b: &Route) -> bool {
    match (a, b) {
        (Route::Type(x), Route::Type(y)) => x == y,
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

const BAR_H: f32 = 52.0;

/// the window has no frame of its own, so its edges are resize handles
fn resize_edges(ctx: &egui::Context) {
    use egui::{CursorIcon as C, ResizeDirection as D};
    let rect = ctx.content_rect();
    let (pos, pressed) = ctx.input(|i| (i.pointer.hover_pos(), i.pointer.primary_pressed()));
    let Some(m) = pos else { return };
    const G: f32 = 5.0;
    let (l, r, t, b) = (m.x - rect.left() < G, rect.right() - m.x < G, m.y - rect.top() < G, rect.bottom() - m.y < G);
    let (dir, cursor) = match (l, r, t, b) {
        (true, _, true, _) => (D::NorthWest, C::ResizeNorthWest),
        (_, true, true, _) => (D::NorthEast, C::ResizeNorthEast),
        (true, _, _, true) => (D::SouthWest, C::ResizeSouthWest),
        (_, true, _, true) => (D::SouthEast, C::ResizeSouthEast),
        (true, ..) => (D::West, C::ResizeHorizontal),
        (_, true, ..) => (D::East, C::ResizeHorizontal),
        (_, _, true, _) => (D::North, C::ResizeVertical),
        (.., true) => (D::South, C::ResizeVertical),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if pressed {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
    }
}

enum BannerAct {
    Retry,
    Close,
}

fn banner(ui: &mut Ui, p: &Pal, text: &str, mut act: impl FnMut(BannerAct), retry: bool) {
    Frame::new().fill(theme::mix(p.panel, p.bad, 0.14)).stroke(Stroke::new(1.0, p.bad)).inner_margin(Margin::symmetric(16, 8)).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(text).font(font(Face::Body, 14.0)).color(p.ink));
            if retry && button(ui, p, tr("Reintentar"), Kind::Normal, true, false).clicked() {
                act(BannerAct::Retry);
            }
            if button(ui, p, tr("Cerrar"), Kind::Normal, true, false).clicked() {
                act(BannerAct::Close);
            }
        });
    });
}

fn section(ui: &mut Ui, p: &Pal, text: &str) {
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(RichText::new(text).font(font(Face::HeadItalic, 15.0)).color(p.soft));
    });
    ui.add_space(2.0);
}

/// faint contour rings at the lower right of the stage, like the relief lines of a chart
fn rings(ui: &Ui, p: &Pal) {
    let r = ui.max_rect();
    let clip = ui.clip_rect();
    let painter = ui.painter().with_clip_rect(clip);
    let c = pos2(r.left() + r.width() * 0.82, r.top() + r.height() * 1.10);
    let far = [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()].iter().map(|q| q.distance(c)).fold(0.0, f32::max);
    let near = if r.contains(c) { 0.0 } else { r.distance_to_pos(c) };
    let mut k = 1;
    loop {
        let radius = 38.0 + (k - 1) as f32 * 39.0 + 0.5;
        if radius > far + 40.0 {
            break;
        }
        if radius >= near - 2.0 {
            painter.circle_stroke(c, radius, Stroke::new(1.0, p.ring));
        }
        k += 1;
    }
}

pub fn friendly(e: &StudioError) -> String {
    if e.code == "stale" { tf("El archivo cambió en disco. Recargá antes de guardar. {}", &[&e.message]) } else { e.message.clone() }
}
