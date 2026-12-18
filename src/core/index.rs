use super::i18n::{tf, tr};
use super::contract::*;
use std::collections::{HashMap, HashSet};

/// The export with every lookup the views need, built once per export. Everything refers to entities by position.
pub struct Index {
    pub doc: ExportDoc,
    by_id: HashMap<String, usize>,
    by_type: HashMap<String, Vec<usize>>,
    out: HashMap<String, Vec<usize>>,
    into: HashMap<String, Vec<usize>>,
    problems_of: HashMap<String, Vec<usize>>,
    sources: HashMap<String, usize>,
    haystack: Vec<String>,
}

const NONE: &[usize] = &[];

impl Index {
    pub fn build(doc: ExportDoc) -> Self {
        let mut by_type: HashMap<String, Vec<usize>> = HashMap::new();
        let mut by_id = HashMap::new();
        for (i, e) in doc.entities.iter().enumerate() {
            by_id.insert(e.id.clone(), i);
            by_type.entry(e.kind.clone()).or_default().push(i);
        }
        let (mut out, mut into): (HashMap<String, Vec<usize>>, HashMap<String, Vec<usize>>) = Default::default();
        for (i, r) in doc.relations.iter().enumerate() {
            out.entry(r.from.clone()).or_default().push(i);
            into.entry(r.to.clone()).or_default().push(i);
        }
        let mut problems_of: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, p) in doc.problems.iter().enumerate() {
            if let Some(e) = &p.entity {
                problems_of.entry(e.clone()).or_default().push(i);
            }
        }
        let sources = doc.sources.iter().enumerate().map(|(i, s)| (s.path.clone(), i)).collect();
        let haystack = doc.entities.iter().map(|e| format!("{} {}", e.id, e.name).to_lowercase()).collect();
        Self { doc, by_id, by_type, out, into, problems_of, sources, haystack }
    }

    pub fn get(&self, id: &str) -> Option<&Entity> {
        self.by_id.get(id).map(|&i| &self.doc.entities[i])
    }

    pub fn of_type(&self, t: &str) -> &[usize] {
        self.by_type.get(t).map_or(NONE, |v| v)
    }

    pub fn entity(&self, i: usize) -> &Entity {
        &self.doc.entities[i]
    }

    pub fn source(&self, path: &str) -> Option<&Source> {
        self.sources.get(path).map(|&i| &self.doc.sources[i])
    }

    pub fn outgoing(&self, id: &str) -> impl Iterator<Item = &Relation> {
        self.out.get(id).map_or(NONE, |v| v).iter().map(|&i| &self.doc.relations[i])
    }

    pub fn incoming(&self, id: &str) -> impl Iterator<Item = &Relation> {
        self.into.get(id).map_or(NONE, |v| v).iter().map(|&i| &self.doc.relations[i])
    }

    pub fn problems(&self, id: &str) -> impl Iterator<Item = &Problem> {
        self.problems_of.get(id).map_or(NONE, |v| v).iter().map(|&i| &self.doc.problems[i])
    }

    pub fn problem_count(&self, id: &str) -> usize {
        self.problems_of.get(id).map_or(0, Vec::len)
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<&Entity> {
        let q = query.to_lowercase();
        let terms: Vec<&str> = q.split_whitespace().collect();
        if terms.is_empty() {
            return vec![];
        }
        self.haystack.iter().enumerate().filter(|(_, h)| terms.iter().all(|t| h.contains(t))).take(limit).map(|(i, _)| &self.doc.entities[i]).collect()
    }

    /// types with tracked entities first: that is where the pipeline lives
    pub fn types_by_relevance(&self) -> Vec<&TypeDef> {
        let mut t: Vec<&TypeDef> = self.doc.types.iter().collect();
        t.sort_by_key(|t| std::cmp::Reverse(self.of_type(&t.id).first().is_some_and(|&i| self.entity(i).status.is_some())));
        t
    }
}

/// relation kinds that form a path to follow: quest prerequisites and map-to-map connections
pub fn is_chain(kind: &str) -> bool {
    matches!(kind, "requires" | "connects")
}

pub struct Hood<'a> {
    pub ids: Vec<&'a str>,
    pub edges: Vec<&'a Relation>,
}

/// The entity, its chain up to `depth` hops, and one hop of everything else; capped so a hub cannot freeze the view.
pub fn neighbourhood<'a>(ix: &'a Index, id: &'a str, depth: usize, cap: usize) -> Hood<'a> {
    let mut seen: Vec<&str> = vec![id];
    let mut seen_set: HashSet<&str> = HashSet::from([id]);
    let mut frontier = vec![id];
    let mut edges: Vec<&Relation> = vec![];
    for _ in 0..depth {
        if seen.len() >= cap {
            break;
        }
        let mut next = vec![];
        for &n in &frontier {
            for r in ix.outgoing(n).chain(ix.incoming(n)) {
                let other = if r.from == n { r.to.as_str() } else { r.from.as_str() };
                if ix.get(other).is_none() {
                    continue;
                }
                // a hub (an NPC offering eight quests) is shown, not expanded: only the chain grows
                if n != id && !is_chain(&r.kind) {
                    continue;
                }
                if !edges.iter().any(|e| std::ptr::eq(*e, r)) {
                    edges.push(r);
                }
                if !seen_set.contains(other) && seen.len() < cap {
                    seen_set.insert(other);
                    seen.push(other);
                    if is_chain(&r.kind) {
                        next.push(other);
                    }
                }
            }
        }
        frontier = next;
    }
    let edges = edges.into_iter().filter(|r| seen_set.contains(r.from.as_str()) && seen_set.contains(r.to.as_str())).collect();
    Hood { ids: seen, edges }
}

pub fn step_label(k: &str) -> &str {
    match k {
        "written" => tr("escrita"),
        "completable" => tr("completable"),
        "loaded" => tr("cargada"),
        "offered" => tr("ofrecida por NPC"),
        "clientSupport" => tr("soporte del cliente"),
        "liveTested" => tr("probada en vivo"),
        other => other,
    }
}

/// a relation read from the entity it leaves (`false`) or the one it reaches (`true`)
pub fn rel_label(kind: &str, incoming: bool) -> String {
    let pair = match kind {
        "requires" => (tr("requiere"), tr("es requisito de")),
        "rewards" => (tr("da de premio"), tr("es premio de")),
        "offers" => (tr("ofrece"), tr("la ofrece")),
        "drops" => (tr("suelta"), tr("lo suelta")),
        "spawns" => (tr("aparece en"), tr("tiene como monstruo a")),
        "connects" => (tr("conecta con"), tr("conecta con")),
        "plans" => (tr("tiene como plan a"), tr("es plan de")),
        "features" => (tr("destaca a"), tr("se destaca en")),
        "hotspot" => (tr("tiene como zona activa a"), tr("es zona activa de")),
        _ => return if incoming { tf("es {} de", &[&kind]) } else { kind.to_string() },
    };
    (if incoming { pair.1 } else { pair.0 }).to_string()
}

pub fn type_label(kind: &str) -> &str {
    match kind {
        "quest" => tr("Quests"),
        "item" => tr("Ítems"),
        "monster" => tr("Monstruos"),
        "npc" => tr("NPC"),
        "map" => tr("Mapas"),
        "backlog" => tr("Backlog"),
        "system" => tr("Sistemas"),
        "event" => tr("Eventos"),
        "calendar" => tr("Calendario"),
        "sourceRef" => tr("Fuentes citadas"),
        "artMark" => tr("Estado de arte"),
        other => other,
    }
}

/// the Spanish state words of the backlog and systems tables (they are content, but they are the studio's own vocabulary)
pub fn state_text(s: &str) -> String {
    match s {
        "en estudio" => tr("en estudio"),
        "decidida" => tr("decidida"),
        "bloqueada" => tr("bloqueada"),
        "abierta" => tr("abierta"),
        "hecha" => tr("hecha"),
        "idea" => tr("idea"),
        "otra" => tr("otra"),
        "sin estado" => tr("sin estado"),
        "sin clasificar" => tr("sin clasificar"),
        other => other,
    }
    .to_string()
}

pub fn humanize(k: &str) -> String {
    let fixed = match k {
        "requiredLevel" | "level" => tr("Nivel"),
        "itemType" | "mapType" => tr("Tipo"),
        "category" => tr("Categoría"),
        "giver" => tr("Quien la da"),
        "situacion" => tr("Situación"),
        "estado" => tr("Estado"),
        "fuente" => tr("Fuente"),
        "fuente / contexto" => tr("Fuente / contexto"),
        "dominio" => tr("Dominio"),
        "evidencia" => tr("Evidencia"),
        "hueco" => tr("Hueco"),
        "nota" => tr("Nota"),
        "tema" => tr("Tema"),
        "exp" => tr("Exp"),
        "gold" => tr("Oro"),
        "region" => tr("Región"),
        "file" => tr("Archivo"),
        "element" => tr("Elemento"),
        "price" => tr("Precio"),
        "width" => tr("Ancho"),
        "height" => tr("Alto"),
        "depth" => tr("Profundidad"),
        _ => "",
    };
    if !fixed.is_empty() {
        return fixed.to_string();
    }
    let mut s = String::new();
    for (i, c) in k.chars().enumerate() {
        if c.is_uppercase() {
            s.push(' ');
        }
        if i == 0 { s.extend(c.to_uppercase()) } else { s.push(c) }
    }
    s
}

#[cfg(test)]
pub fn fixture() -> Index {
    use serde_json::json;
    let doc: ExportDoc = serde_json::from_value(json!({
        "contractVersion": 1,
        "sources": [{"path": "q.json", "sha256": "a".repeat(64), "eol": "lf", "bom": false, "bytes": 1}],
        "types": [{"id": "quest", "label": "Quest", "fields": [{"name": "exp", "kind": "int"}]}, {"id": "npc", "label": "NPC", "fields": []}],
        "entities": [
            {"id": "quest:1", "type": "quest", "name": "Uno", "source": {"path": "q.json", "pointer": "/0", "start": 1, "end": 2}, "fields": {"exp": 5}, "status": {"loaded": true, "liveTested": null}},
            {"id": "quest:2", "type": "quest", "name": "Dos", "source": {"path": "q.json", "pointer": "/1"}, "fields": {}, "status": {"loaded": false}},
            {"id": "quest:3", "type": "quest", "name": "Tres", "source": {"path": "q.json", "pointer": "/2"}, "fields": {}},
            {"id": "npc:9", "type": "npc", "name": "Ana", "source": {"path": "q.json", "pointer": "/3"}, "fields": {}}
        ],
        "relations": [
            {"from": "quest:2", "to": "quest:1", "kind": "requires"},
            {"from": "quest:3", "to": "quest:2", "kind": "requires"},
            {"from": "npc:9", "to": "quest:1", "kind": "offers"},
            {"from": "npc:9", "to": "quest:3", "kind": "offers"}
        ],
        "problems": [{"severity": "warning", "message": "w", "entity": "quest:1"}],
        "metrics": []
    }))
    .unwrap();
    Index::build(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_matches_every_term_on_id_or_name() {
        let ix = fixture();
        assert_eq!(ix.search("quest dos", 12).len(), 1);
        assert_eq!(ix.search("QUEST", 2).len(), 2);
        assert!(ix.search("   ", 12).is_empty());
    }

    #[test]
    fn the_chain_grows_and_a_hub_is_shown_but_not_expanded() {
        let ix = fixture();
        let h = neighbourhood(&ix, "quest:3", 2, 120);
        assert!(h.ids.contains(&"quest:2") && h.ids.contains(&"quest:1"));
        // npc:9 offers quest:3 (one hop, shown); its other offer is not followed from the npc
        assert!(h.ids.contains(&"npc:9"));
        let from_quest1 = neighbourhood(&ix, "quest:1", 1, 120);
        assert!(from_quest1.ids.contains(&"npc:9") && !from_quest1.ids.contains(&"quest:3"));
    }

    #[test]
    fn the_cap_stops_growth() {
        assert!(neighbourhood(&fixture(), "quest:3", 3, 2).ids.len() <= 2);
    }

    #[test]
    fn steps_tell_cut_from_hand_from_whole() {
        let ix = fixture();
        assert!(!ix.get("quest:1").unwrap().is_cut());
        assert!(ix.get("quest:2").unwrap().is_cut());
        assert_eq!(ix.get("quest:1").unwrap().steps()[1].1, Step::Hand);
    }

    #[test]
    fn labels_read_in_both_directions() {
        assert_eq!(rel_label("requires", true), "es requisito de");
        assert_eq!(rel_label("weird", true), "es weird de");
        assert_eq!(humanize("someFieldName"), "Some Field Name");
        assert_eq!(ix_type_order(), vec!["quest", "npc"]);
    }

    fn ix_type_order() -> Vec<String> {
        fixture().types_by_relevance().iter().map(|t| t.id.clone()).collect()
    }
}
