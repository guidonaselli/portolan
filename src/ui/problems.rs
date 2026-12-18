use crate::core::i18n::{tr, tf};
use super::theme::{Face, font};
use super::widgets::*;
use super::{Action, Env, Route};
use crate::core::contract::Severity;
use crate::core::index::Index;
use eframe::egui::{RichText, Ui};

pub struct ProblemsState {
    pub sev: Option<Severity>,
    pub kind: Option<String>,
    pub q: String,
    pub limit: usize,
}

impl Default for ProblemsState {
    fn default() -> Self {
        Self { sev: None, kind: None, q: String::new(), limit: 150 }
    }
}

pub fn problems(ui: &mut Ui, env: &mut Env, st: &mut ProblemsState, ix: &Index) {
    let p = env.p;
    let q = st.q.to_lowercase();
    let kind_of = |x: &crate::core::contract::Problem| x.entity.as_deref().and_then(|id| ix.get(id)).map(|e| e.kind.clone());
    let base: Vec<_> = ix.doc.problems.iter().filter(|x| st.sev.is_none_or(|s| s == x.severity) && x.message.to_lowercase().contains(&q)).collect();
    let mut by_kind: Vec<(String, usize)> = vec![];
    for x in &base {
        if let Some(k) = kind_of(x) {
            match by_kind.iter_mut().find(|(n, _)| *n == k) {
                Some(c) => c.1 += 1,
                None => by_kind.push((k, 1)),
            }
        }
    }
    by_kind.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let rows: Vec<_> = base.iter().copied().filter(|x| st.kind.as_ref().is_none_or(|k| kind_of(x).as_ref() == Some(k))).collect();
    h1(ui, &p, tr("Problemas"));
    sub(ui, &p, &tf("{} de {}", &[&rows.len(), &ix.doc.problems.len()]));
    ui.horizontal(|ui| {
        if search_box(ui, &p, &mut st.q, tr("Filtrar…"), 260.0).changed() {
            st.limit = 150;
        }
        for (s, t) in [(None, tr("Todos")), (Some(Severity::Error), tr("Errores")), (Some(Severity::Warning), tr("Avisos"))] {
            if button(ui, &p, t, if st.sev == s { Kind::On } else { Kind::Normal }, true, false).clicked() {
                st.sev = s;
            }
        }
    });
    if !by_kind.is_empty() {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for (k, n) in &by_kind {
                let on = st.kind.as_ref() == Some(k);
                if button(ui, &p, &format!("{} {}", crate::core::index::type_label(k), n), if on { Kind::On } else { Kind::Normal }, true, true).clicked() {
                    st.kind = if on { None } else { Some(k.clone()) };
                    st.limit = 150;
                }
            }
        });
    }
    ui.add_space(8.0);
    if rows.is_empty() {
        ui.add_space(30.0);
        ui.vertical_centered(|ui| note(ui, &p, if ix.doc.problems.is_empty() { tr("Sin problemas. El contenido cargado valida entero.") } else { tr("Nada coincide.") }));
    }
    for x in rows.iter().take(st.limit) {
        let color = if x.severity == Severity::Error { p.bad } else { p.warn };
        ui.horizontal_wrapped(|ui| {
            problem_bar(ui, color);
            badge(ui, color, if x.severity == Severity::Error { tr("error") } else { tr("aviso") });
            let e = x.entity.as_deref().and_then(|id| ix.get(id));
            if let Some(e) = e {
                if link(ui, &p, &format!("{} {}", e.kind, e.short_id())).clicked() {
                    env.acts.push(Action::Go(Route::Type(e.kind.clone()), Some(e.id.clone())));
                }
            } else if let Some(path) = &x.path {
                ui.label(id_text(&p, path.clone()));
            }
            ui.label(RichText::new(&x.message).font(font(Face::Body, 14.0)).color(p.ink));
        });
        ui.add_space(2.0);
    }
    if rows.len() > st.limit && button(ui, &p, &tf("Mostrar más ({})", &[&(rows.len() - st.limit)]), Kind::Normal, true, false).clicked() {
        st.limit += 300;
    }
}

/// the coloured left rule of a problem line
fn problem_bar(ui: &mut Ui, color: eframe::egui::Color32) {
    let (r, _) = ui.allocate_exact_size(eframe::egui::vec2(3.0, 22.0), eframe::egui::Sense::hover());
    ui.painter().rect_filled(r, 0.0, color);
}
