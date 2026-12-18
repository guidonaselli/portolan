//! Headless entry points for agents and CI: the same core the window uses, JSON in and out.
use crate::core::{patch::Patch, validate, workspace::Workspace};
use std::io::Read;
use std::path::PathBuf;

/// `Some(exit code)` when `args` named a subcommand, `None` to open the window
pub fn run(args: &[String]) -> Option<i32> {
    let cmd = args.get(1)?.as_str();
    let asks = crate::agent::COMMANDS.contains(&cmd);
    if !asks && !matches!(cmd, "check-export" | "preview" | "save" | "bench") {
        return None;
    }
    attach_console();
    if asks {
        return Some(match crate::agent::run(args) {
            Ok((text, code)) => {
                println!("{text}");
                code
            }
            Err(e) => {
                eprintln!("{e}");
                2
            }
        });
    }
    let flag = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let out = match cmd {
        "check-export" => check_export(args.get(2)),
        "bench" => bench(args.get(2)),
        _ => patch_command(cmd == "save", flag("--root")),
    };
    Some(match out {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    })
}

fn check_export(file: Option<&String>) -> Result<String, String> {
    let file = file.ok_or("usage: content-studio check-export <file>")?;
    let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let doc = serde_json::from_str(&text).map_err(|e| format!("{file}: {e}"))?;
    let errors = validate::check(&doc);
    if errors.is_empty() { Ok(format!("{file}: follows contract v1")) } else { Err(errors.join("\n")) }
}

/// stdin is a patch (`path`, `sha256`, `start`, `end`, `replacement`); the answer is the problem diff
fn patch_command(write: bool, root: Option<String>) -> Result<String, String> {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).map_err(|e| e.to_string())?;
    let patch: Patch = serde_json::from_str(&input).map_err(|e| format!("stdin is not a patch: {e}"))?;
    let root = root.map(PathBuf::from).or_else(|| Workspace::find_root(&std::env::current_dir().unwrap_or_default())).ok_or("no studio.config.json found; pass --root")?;
    let ws = Workspace::open(&root).map_err(|e| e.to_string())?;
    let current = ws.run_export(&ws.root).map_err(|e| e.to_string())?;
    let preview = if write { ws.save(&current, &patch) } else { ws.preview(&current, &patch) }.map_err(|e| format!("{}: {}", e.code, e.message))?;
    serde_json::to_string_pretty(&preview).map_err(|e| e.to_string())
}

/// load + index + search + neighbourhood + layout over an export, timed; the UI frame cost is measured with the window
fn bench(file: Option<&String>) -> Result<String, String> {
    use crate::core::index;
    use std::time::Instant;
    let file = file.ok_or("usage: content-studio bench <export.json>")?;
    let t = Instant::now();
    let doc: crate::core::contract::ExportDoc = serde_json::from_slice(&std::fs::read(file).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let parse = t.elapsed();
    let (n, r) = (doc.entities.len(), doc.relations.len());
    let t = Instant::now();
    let ix = index::Index::build(doc);
    let build = t.elapsed();
    let t = Instant::now();
    let hits = ix.search("quest 1", 50).len();
    let search = t.elapsed();
    let t = Instant::now();
    let rows = ix.types_by_relevance().first().map(|t| ix.of_type(&t.id).len()).unwrap_or(0);
    let first = ix.entity(0).id.clone();
    let hood = index::neighbourhood(&ix, &first, 2, 120);
    let hood_n = hood.ids.len();
    let graph = t.elapsed();
    Ok(format!("entities {n}\nrelations {r}\nparse {parse:?}\nindex {build:?}\nsearch({hits} hits) {search:?}\nlargest type rows {rows}\nneighbourhood({hood_n} nodes) {graph:?}"))
}

#[cfg(windows)]
fn attach_console() {
    // the binary uses the windows subsystem so the window opens without a console; borrow the parent's for CLI output
    unsafe { windows_sys::Win32::System::Console::AttachConsole(windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS) };
}
#[cfg(not(windows))]
fn attach_console() {}
