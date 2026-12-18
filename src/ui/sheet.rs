use crate::core::i18n::{tr, tf};
use super::theme::{Face, Pal, font, tint};
use super::widgets::*;
use super::{Action, Env, Route, Target, friendly, icons};
use crate::core::contract::{Entity, Step, show as show_value};
use crate::core::error::PortolanError;
use crate::core::index::{Index, rel_label, step_label};
use crate::core::patch::Patch;
use crate::core::quick::{quick_fields, set_scalar};
use crate::core::workspace::Preview;
use eframe::egui::{self, Align, Layout, RichText, Sense, Stroke, Ui, vec2};
use serde_json::{Value, json};

#[derive(Default)]
pub struct SheetState {
    id: String,
    editing: bool,
    requested: bool,
    orig: Option<String>,
    text: String,
    quick: Vec<(String, String)>,
    error: Option<PortolanError>,
    preview: Option<Preview>,
    busy: bool,
    marking: bool,
    mark_error: Option<String>,
    kind: usize,
    reference: String,
    annot_error: Option<String>,
    annot_busy: bool,
}

const KINDS: [(&str, &str); 3] = [("wlo", "Fuente de WLO"), ("research", "Hallazgo de investigación"), ("heuristic", "Heurística propia")];
const ART: [(&str, &str); 3] = [("missing", "Falta"), ("provisional", "Provisorio"), ("final", "Final")];
const NO_NOTES: [&str; 6] = ["sourceRef", "artMark", "backlog", "system", "event", "calendar"];

impl SheetState {
    pub fn on_element(&mut self, id: &str, r: Result<String, PortolanError>) {
        if id != self.id {
            return;
        }
        match r {
            Ok(t) => {
                self.quick = quick_fields(&t)
                    .into_iter()
                    .take(8)
                    .map(|q| (q.key, if q.raw.starts_with('"') { serde_json::from_str::<String>(&q.raw).unwrap_or(q.raw) } else { q.raw }))
                    .collect();
                self.text = t.clone();
                self.orig = Some(t);
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub fn on_preview(&mut self, r: Result<Preview, PortolanError>) {
        self.busy = false;
        match r {
            Ok(p) => self.preview = Some(p),
            Err(e) => {
                self.error = Some(e);
                self.preview = None;
            }
        }
    }

    pub fn on_saved(&mut self) {
        *self = Self { id: std::mem::take(&mut self.id), ..Default::default() };
    }

    pub fn on_save_error(&mut self, e: PortolanError) {
        self.busy = false;
        self.error = Some(e);
        self.preview = None;
    }

    pub fn on_appended(&mut self, target: Target, err: Option<String>) {
        match target {
            Target::Mark => {
                self.marking = false;
                self.mark_error = err;
            }
            Target::Annotation => {
                self.annot_busy = false;
                if err.is_none() {
                    self.reference.clear();
                }
                self.annot_error = err;
            }
        }
    }
}

pub fn today() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0) as i64;
    // days since 1970-01-01 to a civil date (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn show(ui: &mut Ui, env: &mut Env, st: &mut SheetState, ix: &Index, e: &Entity, open: f32) {
    let p = env.p;
    if st.id != e.id {
        *st = SheetState { id: e.id.clone(), ..Default::default() };
    }
    ui.set_opacity(open.clamp(0.0, 1.0));
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 20, right: 20, top: 18, bottom: 28 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    if icon_button(ui, &p, "close", tr("Cerrar ficha (Esc)")).clicked() {
                        env.acts.push(Action::Sheet(None));
                    }
                    ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let r = ui.label(RichText::new(e.label()).font(font(Face::Head, 20.0)).color(p.ink));
                            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, tf("Ficha de {}", &[&e.label()])));
                            ui.label(id_text(&p, e.short_id()));
                        });
                    });
                });
            });
            if e.status.is_some() {
                steps(ui, env, st, e);
            }
            let problems: Vec<_> = ix.problems(&e.id).collect();
            if !problems.is_empty() {
                h3(ui, &p, &tf("Problemas ({})", &[&problems.len()]));
                for x in problems.iter().take(12) {
                    problem_line(ui, &p, x.severity == crate::core::contract::Severity::Error, &x.message);
                }
            }
            h3(ui, &p, tr("Datos"));
            fields(ui, &p, e);
            if !NO_NOTES.contains(&e.kind.as_str()) {
                annotations(ui, env, st, e);
            }
            relations(ui, env, ix, e);
            h3(ui, &p, tr("Origen"));
            let span = match (e.source.start, e.source.end) {
                (Some(s), Some(n)) => tf(" · bytes {}–{}", &[&s, &n]),
                _ => String::new(),
            };
            ui.label(RichText::new(format!("{}{}{}", e.source.path, e.source.pointer, span)).font(font(Face::Mono, 12.0)).color(p.soft));
            if !env.read_only {
                h3(ui, &p, tr("Editar"));
                editor(ui, env, st, ix, e);
            }
        });
    });
}

fn problem_line(ui: &mut Ui, p: &Pal, error: bool, text: &str) {
    let color = if error { p.bad } else { p.warn };
    egui::Frame::new().fill(tint(color, 8.0)).inner_margin(egui::Margin { left: 10, right: 6, top: 4, bottom: 4 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let r = ui.label(RichText::new(text).font(font(Face::Body, 14.0)).color(p.ink));
        let bar = egui::Rect::from_min_max(r.rect.left_top() - vec2(10.0, 4.0), egui::pos2(r.rect.left() - 7.0, r.rect.bottom() + 4.0));
        ui.painter().rect_filled(bar, 0.0, color);
    });
}

fn steps(ui: &mut Ui, env: &mut Env, st: &mut SheetState, e: &Entity) {
    let p = env.p;
    let list = e.steps();
    ui.add_space(18.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Recorrido")).font(font(Face::Head, 16.0)).color(p.ink));
        pips(ui, &p, &list);
    });
    let y = ui.cursor().top();
    ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0, p.line));
    ui.add_space(6.0);
    for (k, s) in &list {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
            let (icon, color, word) = match s {
                Step::Yes => ("check", p.ok, tr("sí")),
                Step::No => ("cross", p.bad, tr("no")),
                Step::Hand => ("hand", p.warn, tr("a mano")),
            };
            icons::paint(ui.painter(), r.center(), 14.0, icon, color);
            ui.label(RichText::new(step_label(k)).font(font(Face::Body, 14.0)).color(if *s == Step::No { p.bad } else { p.ink }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if e.kind == "quest" && !env.read_only && matches!(*k, "clientSupport" | "liveTested") {
                    let label = if *s == Step::Yes { tr("Quitar sí") } else { tr("Confirmar sí") };
                    if button_named(ui, &p, label, &format!("{label}: {}", step_label(k)), Kind::Normal, !st.marking, true).clicked() {
                        st.marking = true;
                        st.mark_error = None;
                        let value = *s != Step::Yes;
                        env.acts.push(Action::Append {
                            path: "docs/world/QUEST_MARKS.json".into(),
                            element: json!({"questId": e.short_id().parse::<i64>().unwrap_or(0), "step": k, "value": value, "date": today()}),
                            note: tf("{}: {} en {}", &[&step_label(k), &if value { tr("marcada") } else { tr("quitada") }, &e.label()]),
                            target: Target::Mark,
                        });
                    }
                }
                ui.label(RichText::new(word).font(font(Face::Body, 13.0)).color(if *s == Step::Yes { p.ok } else { p.soft }));
            });
        });
    }
    if let Some(m) = &st.mark_error {
        error_text(ui, &p, m);
    }
}

fn fields(ui: &mut Ui, p: &Pal, e: &Entity) {
    let rows: Vec<(&String, String)> = e
        .fields
        .iter()
        .filter(|(_, v)| !(v.is_null() || v.as_str() == Some("") || v.as_array().is_some_and(Vec::is_empty)))
        .map(|(k, v)| (k, if matches!(k.as_str(), "situacion" | "estado") { crate::core::index::state_text(&show_value(v)) } else { show_value(v) }))
        .collect();
    egui::Grid::new(("fields", &e.id)).num_columns(2).spacing(vec2(14.0, 4.0)).show(ui, |ui| {
        for (k, v) in rows {
            ui.label(RichText::new(k).font(font(Face::Body, 14.0)).color(p.soft));
            ui.add(egui::Label::new(RichText::new(v).font(font(Face::Num, 14.0)).color(p.ink)).wrap());
            ui.end_row();
        }
    });
}

fn annotations(ui: &mut Ui, env: &mut Env, st: &mut SheetState, e: &Entity) {
    let p = env.p;
    h3(ui, &p, tr("Fuente y arte"));
    let art = ART.iter().find(|(k, _)| *k == e.field_text("artState")).map(|x| tr(x.1)).unwrap_or(tr("sin estado"));
    let src = e.field_text("balanceSource");
    note(ui, &p, &tf("Fuente: {} · Arte: {}", &[&if src.is_empty() { tr("sin citar").to_string() } else { src }, &art]));
    if env.read_only {
        return;
    }
    let needs_ref = KINDS[st.kind].0 != "heuristic";
    ui.horizontal(|ui| {
        let mut k = st.kind;
        egui::ComboBox::from_id_salt("annot-kind").selected_text(tr(KINDS[k].1)).width(150.0).show_ui(ui, |ui| {
            for (i, (_, t)) in KINDS.iter().enumerate() {
                ui.selectable_value(&mut k, i, tr(*t));
            }
        });
        if k != st.kind {
            st.kind = k;
            st.annot_error = None;
        }
        let hint = if needs_ref { tr("Referencia obligatoria") } else { tr("Referencia (opcional)") };
        if search_box(ui, &p, &mut st.reference, hint, (ui.available_width() - 80.0).max(60.0)).changed() {
            st.annot_error = None;
        }
        if button(ui, &p, tr("Citar"), Kind::Normal, !st.annot_busy && (!needs_ref || !st.reference.trim().is_empty()), true).clicked() {
            st.annot_busy = true;
            env.acts.push(Action::Append {
                path: "docs/world/SOURCES.json".into(),
                element: json!({"entity": e.id, "kind": KINDS[st.kind].0, "ref": st.reference.trim(), "date": today()}),
                note: tf("Fuente citada en {}", &[&e.label()]),
                target: Target::Annotation,
            });
        }
    });
    note(ui, &p, if needs_ref && st.reference.trim().is_empty() { tr("Falta la referencia: archivo, página o hallazgo que respalda el valor.") } else { tr("Se agrega a docs/world/SOURCES.json.") });
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Arte")).color(p.ink));
        for (k, t) in ART.map(|(k, t)| (k, tr(t))) {
            if button(ui, &p, t, if e.field_text("artState") == k { Kind::On } else { Kind::Normal }, !st.annot_busy, true).clicked() {
                st.annot_busy = true;
                env.acts.push(Action::Append {
                    path: "docs/world/ART_STATE.json".into(),
                    element: json!({"entity": e.id, "state": k, "date": today()}),
                    note: tf("Arte de {}: {}", &[&e.label(), &t]),
                    target: Target::Annotation,
                });
            }
        }
    });
    if let Some(m) = &st.annot_error {
        error_text(ui, &p, &tf("No se pudo guardar: {}", &[&m]));
    }
}

fn relations(ui: &mut Ui, env: &mut Env, ix: &Index, e: &Entity) {
    let p = env.p;
    let out: Vec<_> = ix.outgoing(&e.id).take(40).collect();
    let into: Vec<_> = ix.incoming(&e.id).take(40).collect();
    if out.is_empty() && into.is_empty() {
        return;
    }
    h3(ui, &p, tr("Relaciones"));
    if link(ui, &p, tr("ver grafo")).clicked() {
        env.acts.push(Action::Go(Route::Graph(e.id.clone()), Some(e.id.clone())));
    }
    let mut line = |ui: &mut Ui, label: String, other: &str| {
        ui.horizontal_wrapped(|ui| {
            ui.add_sized(vec2(110.0, 22.0), egui::Label::new(RichText::new(label).font(font(Face::Body, 13.0)).color(p.soft)));
            match ix.get(other) {
                Some(t) => {
                    if link(ui, &p, t.label()).clicked() {
                        env.acts.push(Action::Go(Route::Type(t.kind.clone()), Some(t.id.clone())));
                    }
                    ui.label(id_text(&p, t.short_id()));
                }
                None => {
                    ui.label(id_text(&p, other));
                }
            }
        });
    };
    for r in out {
        line(ui, rel_label(&r.kind, false), &r.to);
    }
    for r in into {
        line(ui, rel_label(&r.kind, true), &r.from);
    }
}

fn editor(ui: &mut Ui, env: &mut Env, st: &mut SheetState, ix: &Index, e: &Entity) {
    let p = env.p;
    if !st.editing {
        if button(ui, &p, tr("Editar este registro"), Kind::Normal, true, false).clicked() {
            st.editing = true;
        }
        return;
    }
    let (Some(start), Some(end), Some(src)) = (e.source.start, e.source.end, ix.source(&e.source.path)) else {
        note(ui, &p, tr("Este tipo vive en un archivo completo (no en un arreglo): se edita en su herramienta (Tiled para los TMX)."));
        return;
    };
    if st.orig.is_none() {
        if let Some(err) = &st.error {
            error_text(ui, &p, &err.message);
        } else {
            note(ui, &p, tr("Leyendo…"));
            if !st.requested {
                st.requested = true;
                env.acts.push(Action::Element { id: e.id.clone(), path: e.source.path.clone(), sha256: src.sha256.clone(), start, end });
            }
        }
        return;
    }
    let orig = st.orig.clone().unwrap();
    if !st.quick.is_empty() {
        egui::Grid::new("quick").num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
            for i in 0..st.quick.len() {
                let key = st.quick[i].0.clone();
                ui.label(RichText::new(&key).font(font(Face::Mono, 12.0)).color(p.soft));
                let r = ui.add(egui::TextEdit::singleline(&mut st.quick[i].1).desired_width(ui.available_width()).margin(vec2(8.0, 5.0)));
                if r.changed() {
                    st.preview = None;
                    st.text = set_scalar(&st.text, &key, &st.quick[i].1);
                }
                ui.end_row();
            }
        });
        ui.add_space(6.0);
    }
    let valid = serde_json::from_str::<Value>(&st.text).is_ok();
    let changed = st.text != orig;
    let r = ui
        .scope(|ui| {
            ui.visuals_mut().extreme_bg_color = p.bg;
            ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, if valid { p.line } else { p.bad });
            ui.add(egui::TextEdit::multiline(&mut st.text).font(font(Face::Mono, 12.5)).desired_width(f32::INFINITY).desired_rows(14).margin(vec2(10.0, 10.0)).code_editor())
        })
        .inner;
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, tf("JSON de {}", &[&e.label()])));
    if r.changed() {
        st.preview = None;
    }
    if !valid {
        error_text(ui, &p, tr("El JSON no es válido todavía."));
    }
    let has_new_error = st.preview.as_ref().is_some_and(|x| x.new_problems.iter().any(|q| q.severity == crate::core::contract::Severity::Error));
    let text_now = st.text.clone();
    let patch = || Patch { path: e.source.path.clone(), sha256: src.sha256.clone(), start, end, replacement: text_now.clone(), fragment: false };
    ui.horizontal_wrapped(|ui| {
        if button(ui, &p, tr("Ver cambios"), Kind::Normal, valid && changed && !st.busy, false).clicked() {
            st.busy = true;
            st.error = None;
            env.acts.push(Action::Preview(patch()));
        }
        if button(ui, &p, tr("Guardar"), Kind::Primary, valid && changed && !st.busy && st.preview.is_some() && !has_new_error, false).clicked() {
            st.busy = true;
            st.error = None;
            env.acts.push(Action::Save { patch: patch(), note: tf("Guardado: {}", &[&e.label()]) });
        }
        if button(ui, &p, tr("Descartar"), Kind::Normal, changed && !st.busy, false).clicked() {
            st.text = orig.clone();
            st.preview = None;
        }
    });
    note(
        ui,
        &p,
        if !changed {
            tr("Todavía no cambiaste nada.")
        } else if st.preview.is_none() {
            tr("Mirá los cambios antes de guardar.")
        } else if has_new_error {
            tr("Hay errores nuevos: corregilos para guardar.")
        } else {
            tr("Listo para guardar.")
        },
    );
    if st.busy {
        note(ui, &p, tr("Validando contra el contenido real…"));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
    }
    if let Some(err) = &st.error {
        error_text(ui, &p, &friendly(err));
    }
    if let Some(pv) = &st.preview {
        egui::Frame::new().fill(p.bg).stroke(Stroke::new(1.0, p.line)).corner_radius(3).inner_margin(8).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if pv.diff.removed.len() + pv.diff.added.len() == 0 {
                ui.label(RichText::new(tr("Sin cambios en el archivo.")).font(font(Face::Mono, 12.0)).color(p.soft));
            }
            for l in &pv.diff.removed {
                ui.label(RichText::new(format!("- {l}")).font(font(Face::Mono, 12.0)).color(p.bad));
            }
            for l in &pv.diff.added {
                ui.label(RichText::new(format!("+ {l}")).font(font(Face::Mono, 12.0)).color(p.ok));
            }
        });
        h3(ui, &p, &tf("Problemas nuevos ({})", &[&pv.new_problems.len()]));
        for q in &pv.new_problems {
            problem_line(ui, &p, q.severity == crate::core::contract::Severity::Error, &q.message);
        }
        h3(ui, &p, &tf("Resueltos ({})", &[&pv.resolved_problems.len()]));
        for q in pv.resolved_problems.iter().take(8) {
            problem_line_ok(ui, &p, &q.message);
        }
        note(ui, &p, tr("Un error nuevo bloquea el guardado; los avisos no."));
    }
}

fn problem_line_ok(ui: &mut Ui, p: &Pal, text: &str) {
    egui::Frame::new().fill(tint(p.ok, 8.0)).inner_margin(egui::Margin { left: 10, right: 6, top: 4, bottom: 4 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let r = ui.label(RichText::new(text).font(font(Face::Body, 14.0)).color(p.ink));
        let bar = egui::Rect::from_min_max(r.rect.left_top() - vec2(10.0, 4.0), egui::pos2(r.rect.left() - 7.0, r.rect.bottom() + 4.0));
        ui.painter().rect_filled(bar, 0.0, p.ok);
    });
}
