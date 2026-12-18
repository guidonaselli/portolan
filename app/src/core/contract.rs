//! Content export contract v1 (`studio/contract/content-export.v1.schema.json`).
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    pub path: String,
    pub sha256: String,
    pub eol: String,
    pub bom: bool,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldDef {
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TypeDef {
    pub id: String,
    pub label: String,
    pub fields: Vec<FieldDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntitySource {
    pub path: String,
    pub pointer: String,
    pub start: Option<usize>,
    pub end: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entity {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub source: EntitySource,
    pub fields: Map<String, Value>,
    /// `null` is "no evidence either way", kept apart from `false`
    pub status: Option<Map<String, Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Relation {
    pub from: String,
    pub to: String,
    pub kind: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Problem {
    pub severity: Severity,
    pub message: String,
    pub entity: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Metric {
    pub id: String,
    pub label: String,
    #[serde(rename = "byGroup")]
    pub by_group: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportDoc {
    #[serde(rename = "contractVersion")]
    pub contract_version: u32,
    pub sources: Vec<Source>,
    pub types: Vec<TypeDef>,
    pub entities: Vec<Entity>,
    pub relations: Vec<Relation>,
    pub problems: Vec<Problem>,
    pub metrics: Vec<Metric>,
}

/// One step of an entity's pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Yes,
    No,
    /// no evidence: to be proved by hand
    Hand,
}

impl Step {
    pub fn of(v: &Value) -> Step {
        match v {
            Value::Bool(true) => Step::Yes,
            Value::Bool(false) => Step::No,
            _ => Step::Hand,
        }
    }
}

impl Entity {
    pub fn label(&self) -> &str {
        if self.name.is_empty() { &self.id } else { &self.name }
    }

    /// the id without its `<type>:` prefix
    pub fn short_id(&self) -> &str {
        self.id.get(self.kind.len() + 1..).unwrap_or(&self.id)
    }

    pub fn steps(&self) -> Vec<(&str, Step)> {
        self.status.iter().flatten().map(|(k, v)| (k.as_str(), Step::of(v))).collect()
    }

    /// a step is false: the record is cut there
    pub fn is_cut(&self) -> bool {
        self.steps().iter().any(|(_, s)| *s == Step::No)
    }

    pub fn field_text(&self, name: &str) -> String {
        self.fields.get(name).map(show).unwrap_or_default()
    }

    /// `field_text` as the interface shows it: the states the backlog and systems tables use come out in the interface language
    pub fn field_view(&self, name: &str) -> String {
        let t = self.field_text(name);
        if matches!(name, "situacion" | "estado") { super::index::state_text(&t) } else { t }
    }
}

/// How a field value reads in a table or a sheet.
pub fn show(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(show).collect::<Vec<_>>().join(", "),
        Value::Number(n) => n.to_string(),
        other => other.to_string(),
    }
}
