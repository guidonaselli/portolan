//! Checks an export against the v1 contract: the JSON Schema plus unique ids, known sources and relation ends.
use super::contract::ExportDoc;
use serde_json::Value;
use std::collections::HashSet;

const SCHEMA: &str = include_str!("../../../contract/content-export.v1.schema.json");

pub fn check(doc: &Value) -> Vec<String> {
    let schema: Value = serde_json::from_str(SCHEMA).expect("the bundled schema is valid JSON");
    let validator = match jsonschema::validator_for(&schema) {
        Ok(v) => v,
        Err(e) => return vec![format!("schema does not compile: {e}")],
    };
    let mut problems: Vec<String> = validator.iter_errors(doc).map(|e| format!("{} {e}", e.instance_path)).collect();
    if !problems.is_empty() {
        return problems;
    }
    let Ok(d) = serde_json::from_value::<ExportDoc>(doc.clone()) else { return vec!["export does not match the contract types".into()] };
    let mut ids = HashSet::new();
    for e in &d.entities {
        if !ids.insert(e.id.as_str()) {
            problems.push(format!("duplicate entity id {}", e.id));
        }
    }
    let sources: HashSet<&str> = d.sources.iter().map(|s| s.path.as_str()).collect();
    for e in &d.entities {
        if !sources.contains(e.source.path.as_str()) && std::path::Path::new(&e.source.path).extension().is_some() {
            problems.push(format!("{}: source {} is not in sources", e.id, e.source.path));
        }
    }
    for r in &d.relations {
        if !ids.contains(r.from.as_str()) {
            problems.push(format!("relation from unknown {}", r.from));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn doc() -> Value {
        json!({
            "contractVersion": 1,
            "sources": [{"path": "data/a.json", "sha256": "a".repeat(64), "eol": "lf", "bom": false, "bytes": 10}],
            "types": [{"id": "thing", "label": "Thing", "fields": []}],
            "entities": [{"id": "thing:1", "type": "thing", "name": "one", "source": {"path": "data/a.json", "pointer": "/0", "start": 1, "end": 5}, "fields": {}}],
            "relations": [], "problems": [], "metrics": []
        })
    }

    #[test]
    fn a_minimal_export_passes() {
        assert!(check(&doc()).is_empty());
    }

    #[test]
    fn an_entity_without_a_pointer_is_rejected() {
        let mut d = doc();
        d["entities"][0]["source"].as_object_mut().unwrap().remove("pointer");
        assert!(!check(&d).is_empty());
    }

    #[test]
    fn duplicate_ids_unknown_sources_and_dangling_relations_are_rejected() {
        let mut d = doc();
        let mut second = d["entities"][0].clone();
        second["source"]["path"] = json!("data/missing.json");
        d["entities"].as_array_mut().unwrap().push(second);
        d["relations"] = json!([{"from": "thing:404", "to": "thing:1", "kind": "x"}]);
        let p = check(&d).join("\n");
        assert!(p.contains("duplicate") && p.contains("not in sources") && p.contains("unknown thing:404"), "{p}");
    }

    #[test]
    fn the_studio_names_no_game() {
        let mut dirs = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))];
        while let Some(d) = dirs.pop() {
            for f in std::fs::read_dir(d).unwrap().flatten() {
                let p = f.path();
                let name = f.file_name().to_string_lossy().into_owned();
                if p.is_dir() {
                    if name != "target" { dirs.push(p) }
                } else if matches!(p.extension().and_then(|e| e.to_str()), Some("rs" | "toml" | "json")) && name != "validate.rs" && name != "Cargo.lock" {
                    let t = std::fs::read_to_string(&p).unwrap().to_lowercase();
                    for bad in ["wonderland", "isla brisa", "islabrisa", "twl"] {
                        assert!(!t.contains(bad), "{} names the game ({bad})", p.display());
                    }
                }
            }
        }
    }
}
