//! Read-only questions about the content for agents and CI: short, bounded answers, never the whole export.
use crate::core::{
    contract::{Entity, Severity, Step},
    index::{Index, neighbourhood},
    validate,
    workspace::Workspace,
};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

pub const COMMANDS: &[&str] = &["summary", "query", "show", "neighbors", "problems", "verify"];
const USAGE: &str = "content-studio <summary|query <type>|show <id>|neighbors <id>|problems|verify> [--export <file> | --root <dir>]\n  query: [--q text] [--where field=value]... [--fields a,b] [--limit 20]\n  neighbors: [--depth 2]\n  problems: [--entity id] [--severity error|warning] [--limit 30]\n  verify: [--strict]";

struct Args<'a>(&'a [String]);

impl Args<'_> {
    fn one(&self, name: &str) -> Option<&str> {
        self.0.iter().position(|a| a == name).and_then(|i| self.0.get(i + 1)).map(String::as_str)
    }
    fn all(&self, name: &str) -> Vec<&str> {
        self.0.windows(2).filter(|w| w[0] == name).map(|w| w[1].as_str()).collect()
    }
    fn has(&self, name: &str) -> bool {
        self.0.iter().any(|a| a == name)
    }
    fn number(&self, name: &str, default: usize) -> Result<usize, String> {
        self.one(name).map_or(Ok(default), |v| v.parse().map_err(|_| format!("{name} needs a number, got {v}")))
    }
    /// the first argument after the command that is not a flag or a flag's value
    fn positional(&self) -> Option<&str> {
        let mut skip = false;
        for a in self.0.iter().skip(2) {
            if skip {
                skip = false;
            } else if a.starts_with("--") {
                skip = a != "--strict";
            } else {
                return Some(a);
            }
        }
        None
    }
}

/// `Ok((text, exit code))`
pub fn run(args: &[String]) -> Result<(String, i32), String> {
    let a = Args(args);
    // a flag with no value would otherwise be ignored and the question answered as if it had not been asked
    for f in ["--export", "--root", "--where", "--fields", "--q", "--limit", "--depth", "--entity", "--severity"] {
        if let Some(i) = args.iter().position(|x| x == f) && args.get(i + 1).is_none_or(|v| v.starts_with("--")) {
            return Err(format!("{f} needs a value\n{USAGE}"));
        }
    }
    let (doc, contract) = load(&a)?;
    let ix = Index::build(doc);
    let cmd = args[1].as_str();
    match cmd {
        "summary" => Ok((summary(&ix), 0)),
        "query" => query(&ix, &a).map(|t| (t, 0)),
        "show" => show(&ix, a.positional().ok_or(USAGE)?).map(|t| (t, 0)),
        "neighbors" => neighbors(&ix, a.positional().ok_or(USAGE)?, a.number("--depth", 2)?).map(|t| (t, 0)),
        "problems" => problems(&ix, &a).map(|t| (t, 0)),
        _ => Ok(verify(&ix, contract, a.has("--strict"))),
    }
}

/// the export, and the contract violations of its raw JSON (an export that came from the exporter was already parsed against the types)
fn load(a: &Args) -> Result<(crate::core::contract::ExportDoc, Vec<String>), String> {
    if let Some(file) = a.one("--export") {
        let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
        let raw: Value = serde_json::from_slice(&bytes).map_err(|e| format!("{file}: {e}"))?;
        let contract = validate::check(&raw);
        return Ok((serde_json::from_value(raw).map_err(|e| format!("{file}: {e}"))?, contract));
    }
    let root = a.one("--root").map(PathBuf::from).or_else(|| Workspace::find_root(&std::env::current_dir().unwrap_or_default())).ok_or("no studio.config.json found; pass --root or --export")?;
    let ws = Workspace::open(&root).map_err(|e| e.to_string())?;
    ws.run_export(&ws.root).map(|d| (d, vec![])).map_err(|e| e.to_string())
}

fn value_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn summary(ix: &Index) -> String {
    let d = &ix.doc;
    let count = |s: Severity| d.problems.iter().filter(|p| p.severity == s).count();
    let mut out = vec![format!("{} entities, {} relations, {} files, {} errors, {} warnings", d.entities.len(), d.relations.len(), d.sources.len(), count(Severity::Error), count(Severity::Warning))];
    for t in ix.types_by_relevance() {
        let fields: Vec<&str> = t.fields.iter().map(|f| f.name.as_str()).take(12).collect();
        out.push(format!("{}: {} ({}) fields: {}", t.id, ix.of_type(&t.id).len(), t.label, fields.join(",")));
    }
    let cuts = cut_steps(ix);
    if !cuts.is_empty() {
        out.push(format!("cut steps: {}", cuts.iter().map(|(k, (n, of))| format!("{k} {n}/{of}")).collect::<Vec<_>>().join(", ")));
    }
    out.join("\n")
}

/// per tracked step: records that fail it (`false`) out of the records that track it; "no evidence" is not a cut
fn cut_steps(ix: &Index) -> BTreeMap<String, (usize, usize)> {
    let mut by: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for e in &ix.doc.entities {
        for (k, s) in e.steps() {
            let c = by.entry(k.to_string()).or_default();
            c.1 += 1;
            if s == Step::No {
                c.0 += 1;
            }
        }
    }
    by.retain(|_, (n, _)| *n > 0);
    by
}

fn query(ix: &Index, a: &Args) -> Result<String, String> {
    let kind = a.positional().ok_or(USAGE)?;
    if ix.of_type(kind).is_empty() && !ix.doc.types.iter().any(|t| t.id == kind) {
        let known: Vec<&str> = ix.doc.types.iter().map(|t| t.id.as_str()).collect();
        return Err(format!("unknown type {kind}; known: {}", known.join(", ")));
    }
    let filters: Vec<(&str, &str)> = a.all("--where").into_iter().map(|w| w.split_once('=').ok_or(format!("--where needs field=value, got {w}"))).collect::<Result<_, _>>()?;
    let q = a.one("--q").map(str::to_lowercase);
    let fields: Vec<&str> = a.one("--fields").map(|f| f.split(',').collect()).unwrap_or_default();
    let limit = a.number("--limit", 20)?;
    let hits: Vec<&Entity> = ix
        .of_type(kind)
        .iter()
        .map(|&i| ix.entity(i))
        .filter(|e| filters.iter().all(|(f, v)| e.fields.get(*f).is_some_and(|x| value_text(x) == *v)))
        .filter(|e| q.as_ref().is_none_or(|q| e.id.to_lowercase().contains(q) || e.name.to_lowercase().contains(q)))
        .collect();
    let mut out = vec![format!("{} {kind} match", hits.len())];
    for e in hits.iter().take(limit) {
        let extra: Vec<String> = fields.iter().map(|f| format!("{f}={}", e.fields.get(*f).map(value_text).unwrap_or_else(|| "-".into()))).collect();
        out.push(format!("{} | {} | {}", e.id, e.name, extra.join(" ")).trim_end().trim_end_matches('|').trim_end().to_string());
    }
    if hits.len() > limit {
        out.push(format!("... {} more (raise --limit or narrow with --where / --q)", hits.len() - limit));
    }
    Ok(out.join("\n"))
}

fn show(ix: &Index, id: &str) -> Result<String, String> {
    let e = ix.get(id).ok_or_else(|| not_found(ix, id))?;
    let mut out = vec![format!("{} | {} | {}{} bytes {}-{}", e.id, e.name, e.source.path, e.source.pointer, e.source.start.unwrap_or(0), e.source.end.unwrap_or(0))];
    for (k, v) in &e.fields {
        let t = value_text(v);
        out.push(format!("  {k}: {}", if t.chars().count() > 200 { format!("{}…", t.chars().take(200).collect::<String>()) } else { t }));
    }
    let steps = e.steps();
    if !steps.is_empty() {
        out.push(format!("  chain: {}", steps.iter().map(|(k, s)| format!("{k}={}", match s { Step::Yes => "yes", Step::No => "NO", Step::Hand => "by-hand" })).collect::<Vec<_>>().join(" ")));
    }
    for r in ix.outgoing(id) {
        out.push(format!("  -> {} {}", r.kind, r.to));
    }
    for r in ix.incoming(id) {
        out.push(format!("  <- {} {}", r.kind, r.from));
    }
    for p in ix.problems(id) {
        out.push(format!("  {:?}: {}", p.severity, p.message));
    }
    Ok(out.join("\n"))
}

fn not_found(ix: &Index, id: &str) -> String {
    let near: Vec<&str> = ix.search(id, 5).iter().map(|e| e.id.as_str()).collect();
    format!("no entity {id}{}", if near.is_empty() { String::new() } else { format!("; did you mean {}", near.join(", ")) })
}

fn neighbors(ix: &Index, id: &str, depth: usize) -> Result<String, String> {
    let e = ix.get(id).ok_or_else(|| not_found(ix, id))?;
    let hood = neighbourhood(ix, &e.id, depth, 60);
    let mut out = vec![format!("{} nodes around {id} (depth {depth}){}", hood.ids.len(), if hood.ids.len() >= 60 { ", capped at 60: lower --depth" } else { "" })];
    for n in &hood.ids {
        if let Some(x) = ix.get(n) {
            out.push(format!("{} | {}", x.id, x.name));
        }
    }
    for r in &hood.edges {
        out.push(format!("{} -{}-> {}", r.from, r.kind, r.to));
    }
    Ok(out.join("\n"))
}

fn problems(ix: &Index, a: &Args) -> Result<String, String> {
    let sev = match a.one("--severity") {
        None => None,
        Some("error") => Some(Severity::Error),
        Some("warning") => Some(Severity::Warning),
        Some(o) => return Err(format!("--severity is error or warning, got {o}")),
    };
    let entity = a.one("--entity");
    let limit = a.number("--limit", 30)?;
    let hits: Vec<_> = ix.doc.problems.iter().filter(|p| sev.is_none_or(|s| p.severity == s)).filter(|p| entity.is_none_or(|e| p.entity.as_deref() == Some(e))).collect();
    let mut out = vec![format!("{} problems", hits.len())];
    for p in hits.iter().take(limit) {
        out.push(format!("{:?} {} {}", p.severity, p.entity.as_deref().unwrap_or("-"), p.message));
    }
    if hits.len() > limit {
        out.push(format!("... {} more (--limit, --entity, --severity)", hits.len() - limit));
    }
    Ok(out.join("\n"))
}

/// Is everything well formed and connected? Fails on contract violations, duplicate ids, relations to nothing and loader errors; `--strict` also on cut steps and orphans.
fn verify(ix: &Index, contract: Vec<String>, strict: bool) -> (String, i32) {
    let d = &ix.doc;
    let mut fail: Vec<String> = contract.into_iter().filter(|c| !c.contains("duplicate entity id")).collect();
    let mut seen = HashSet::new();
    for e in &d.entities {
        if !seen.insert(e.id.as_str()) {
            fail.push(format!("duplicate id {}", e.id));
        }
    }
    let dangling: Vec<String> = d.relations.iter().filter(|r| ix.get(&r.from).is_none() || ix.get(&r.to).is_none()).map(|r| format!("{} -{}-> {}", r.from, r.kind, r.to)).collect();
    fail.extend(dangling.iter().take(10).map(|r| format!("relation to a missing entity: {r}")));
    if dangling.len() > 10 {
        fail.push(format!("... {} more relations to a missing entity", dangling.len() - 10));
    }
    let errors: Vec<_> = d.problems.iter().filter(|p| p.severity == Severity::Error).collect();
    fail.extend(errors.iter().take(10).map(|p| format!("error {} {}", p.entity.as_deref().unwrap_or("-"), p.message)));
    if errors.len() > 10 {
        fail.push(format!("... {} more errors (content-studio problems --severity error)", errors.len() - 10));
    }

    let mut info = vec![];
    let warnings = d.problems.iter().filter(|p| p.severity == Severity::Warning).count();
    info.push(format!("{warnings} warnings (content-studio problems --severity warning)"));
    let cuts = cut_steps(ix);
    for (k, (n, of)) in &cuts {
        info.push(format!("cut at {k}: {n}/{of}"));
    }
    // a type whose entities are normally linked: the ones with no relation at all are not connected to anything
    let mut orphans: Vec<String> = vec![];
    for t in &d.types {
        let ids = ix.of_type(&t.id);
        let linked = ids.iter().filter(|&&i| ix.outgoing(&ix.entity(i).id).next().is_some() || ix.incoming(&ix.entity(i).id).next().is_some()).count();
        if linked > 0 && linked < ids.len() {
            let lone: Vec<&str> = ids.iter().map(|&i| ix.entity(i).id.as_str()).filter(|id| ix.outgoing(id).next().is_none() && ix.incoming(id).next().is_none()).collect();
            orphans.push(format!("{}: {} of {} not linked to anything (e.g. {})", t.id, lone.len(), ids.len(), lone.iter().take(3).copied().collect::<Vec<_>>().join(", ")));
        }
    }
    info.extend(orphans.iter().map(|o| format!("orphans {o}")));
    if strict {
        if cuts.values().any(|(n, _)| *n > 0) {
            fail.push("strict: some records are cut".into());
        }
        if !orphans.is_empty() {
            fail.push("strict: some records are not linked to anything".into());
        }
    }
    let status = if fail.is_empty() { "OK" } else { "FAIL" };
    let mut out = vec![format!("{status}: {} entities, {} relations, {} sources", d.entities.len(), d.relations.len(), d.sources.len())];
    out.extend(fail.iter().map(|f| format!("  ! {f}")));
    out.extend(info.iter().map(|i| format!("  . {i}")));
    (out.join("\n"), if fail.is_empty() { 0 } else { 1 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::index::fixture;

    fn args(v: &[&str]) -> Vec<String> {
        std::iter::once("content-studio").chain(v.iter().copied()).map(String::from).collect()
    }

    #[test]
    fn query_filters_limits_and_says_how_many_were_left_out() {
        let ix = fixture();
        let out = query(&ix, &Args(&args(&["query", "quest", "--limit", "1"]))).unwrap();
        assert!(out.lines().next().unwrap().contains("match"));
        let total: usize = out.split_whitespace().next().unwrap().parse().unwrap();
        if total > 1 {
            assert!(out.contains("more"));
        }
        assert!(query(&ix, &Args(&args(&["query", "nonsense"]))).unwrap_err().contains("known:"));
    }

    #[test]
    fn show_names_the_entity_its_links_and_suggests_when_the_id_is_wrong() {
        let ix = fixture();
        let id = ix.entity(0).id.clone();
        assert!(show(&ix, &id).unwrap().starts_with(&id));
        assert!(show(&ix, "quest:nope").unwrap_err().starts_with("no entity"));
    }

    #[test]
    fn verify_passes_a_consistent_export_and_fails_a_relation_to_nothing() {
        let ix = fixture();
        let (_, code) = verify(&ix, vec![], false);
        let mut doc = ix.doc.clone();
        doc.relations.push(crate::core::contract::Relation { from: doc.entities[0].id.clone(), to: "quest:missing".into(), kind: "requires".into() });
        let (text, bad) = verify(&Index::build(doc), vec![], false);
        assert_eq!(code, 0);
        assert_eq!(bad, 1);
        assert!(text.contains("missing entity"));
    }

    #[test]
    fn a_flag_without_its_value_is_an_error_not_an_unfiltered_answer() {
        let e = run(&args(&["query", "quest", "--where"])).unwrap_err();
        assert!(e.contains("--where needs a value"));
        assert!(run(&args(&["verify", "--export"])).is_err());
    }
}
