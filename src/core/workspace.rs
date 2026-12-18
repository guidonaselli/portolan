//! The repo the studio works on: how to run its exporter, and the only paths through which content files are read and written.
use super::contract::*;
use super::error::{Result, PortolanError};
use super::patch::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub export_command: Vec<String>,
    #[serde(default)]
    pub copy_paths: Vec<String>,
    #[serde(default)]
    pub watch: Vec<String>,
    #[serde(default)]
    pub append_paths: Vec<String>,
    /// the content comes from somewhere the studio must not write to (a running server)
    #[serde(default)]
    pub read_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub diff: Diff,
    pub new_problems: Vec<Problem>,
    pub resolved_problems: Vec<Problem>,
}

#[derive(Clone)]
pub struct Workspace {
    pub root: PathBuf,
    pub config: Config,
}

fn key(p: &Problem) -> String {
    format!("{:?}|{}|{}", p.severity, p.entity.as_deref().unwrap_or(""), p.message)
}

fn io(what: &str, e: impl std::fmt::Display) -> PortolanError {
    PortolanError::new("io", format!("{what}: {e}"))
}

/// a folder under the system temp dir that is removed when dropped
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Result<Self> {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let p = std::env::temp_dir().join(format!("studio-{tag}-{}-{stamp}", std::process::id()));
        std::fs::create_dir_all(&p).map_err(|e| io("temp folder", e))?;
        Ok(Self(p))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for f in std::fs::read_dir(from)? {
        let f = f?;
        let target = to.join(f.file_name());
        if f.file_type()?.is_dir() {
            copy_dir(&f.path(), &target)?;
        } else {
            std::fs::copy(f.path(), target)?;
        }
    }
    Ok(())
}

/// `{root}`, `{out}` and `{env:NAME}` (a secret such as a token stays in the environment, not in the file)
fn expand(arg: &str, repo: &Path, out: &Path) -> Result<String> {
    let mut s = arg.replace("{root}", &repo.to_string_lossy()).replace("{out}", &out.to_string_lossy());
    while let Some(i) = s.find("{env:") {
        let end = s[i..].find('}').ok_or_else(|| PortolanError::new("config", format!("unclosed {{env:...}} in {arg}")))? + i;
        let name = &s[i + 5..end];
        let val = std::env::var(name).map_err(|_| PortolanError::new("config", format!("environment variable {name} is not set")))?;
        s.replace_range(i..=end, &val);
    }
    Ok(s)
}

impl Workspace {
    /// `root` is the repo; its `portolan.config.json` says how to export
    pub fn open(root: &Path) -> Result<Self> {
        let root = std::path::absolute(root).map_err(|e| io("repo folder", e))?;
        let cfg = root.join("portolan.config.json");
        let text = std::fs::read_to_string(&cfg).map_err(|e| PortolanError::new("config", format!("{}: {e}", cfg.display())))?;
        let config = serde_json::from_str(&text).map_err(|e| PortolanError::new("config", format!("portolan.config.json: {e}")))?;
        Ok(Self { root, config })
    }

    /// the nearest folder up from `start` that has a `portolan.config.json`
    pub fn find_root(start: &Path) -> Option<PathBuf> {
        start.ancestors().find(|d| d.join("portolan.config.json").is_file()).map(Path::to_path_buf)
    }

    /// Runs the game's exporter over `repo` (the real repo or a copy). Exit code 2 means "the export has errors": the file is still written and the studio shows them.
    pub fn run_export(&self, repo: &Path) -> Result<ExportDoc> {
        let scratch = Scratch::new("export")?;
        let out = scratch.0.join("export.json");
        let args: Vec<String> = self
            .config
            .export_command
            .iter()
            .map(|a| expand(a, repo, &out))
            .collect::<Result<_>>()?;
        let (cmd, rest) = args.split_first().ok_or_else(|| PortolanError::new("config", "exportCommand is empty"))?;
        let mut c = Command::new(cmd);
        c.args(rest).current_dir(&self.root).stdin(Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // no console window
        let result = c.output().map_err(|e| PortolanError::new("exporter", format!("could not start {cmd}: {e}")))?;
        if !out.exists() {
            let err = String::from_utf8_lossy(&result.stderr);
            let tail: String = err.chars().rev().take(800).collect::<Vec<_>>().into_iter().rev().collect();
            return Err(PortolanError::new("exporter", format!("exporter failed ({}): {tail}", result.status.code().unwrap_or(-1))));
        }
        let bytes = std::fs::read(&out).map_err(|e| io("export file", e))?;
        serde_json::from_slice(&bytes).map_err(|e| PortolanError::new("exporter", format!("the export does not follow the contract: {e}")))
    }

    /// only files the exporter listed can be read or written through the API
    pub fn known<'a>(&self, current: &ExportDoc, path: &'a str) -> Result<&'a str> {
        if current.sources.iter().any(|s| s.path == path) {
            Ok(path)
        } else {
            Err(PortolanError::new("unknown-source", format!("{path} is not a content file")))
        }
    }

    pub fn element(&self, current: &ExportDoc, path: &str, sha256: &str, start: usize, end: usize) -> Result<String> {
        let (_, bytes) = read_source(&self.root, self.known(current, path)?)?;
        if sha256_hex(&bytes) != sha256 {
            return Err(PortolanError::new("stale", "the file changed on disk since it was exported; reload before editing"));
        }
        bytes.get(start..end).map(|b| String::from_utf8_lossy(b).into_owned()).ok_or_else(|| PortolanError::new("bad-span", "span outside the file"))
    }

    /// Applies the patch to a copy of the content, re-exports it and compares problems with `current`.
    fn evaluate(&self, current: &ExportDoc, patch: &Patch) -> Result<(Vec<u8>, Preview)> {
        self.writable()?;
        let (_, bytes) = read_source(&self.root, self.known(current, &patch.path)?)?;
        let next = apply_patch(&bytes, patch)?;
        let diff = line_diff(&text_without_bom(&bytes), &text_without_bom(&next));
        let copy = Scratch::new("copy")?;
        for rel in &self.config.copy_paths {
            let from = safe_path(&self.root, rel)?;
            if from.exists() {
                copy_dir(&from, &safe_path(&copy.0, rel)?).map_err(|e| io(rel, e))?;
            }
        }
        write_atomic(&safe_path(&copy.0, &patch.path)?, &next)?;
        let edited = self.run_export(&copy.0)?;
        let was: HashSet<String> = current.problems.iter().map(key).collect();
        let is: HashSet<String> = edited.problems.iter().map(key).collect();
        let preview = Preview {
            diff,
            new_problems: edited.problems.iter().filter(|p| !was.contains(&key(p))).cloned().collect(),
            resolved_problems: current.problems.iter().filter(|p| !is.contains(&key(p))).cloned().collect(),
        };
        Ok((next, preview))
    }

    pub fn read_only(&self) -> bool {
        self.config.read_only
    }

    fn writable(&self) -> Result<()> {
        if self.config.read_only {
            return Err(PortolanError::new("read-only", "this workspace reads its content from a server and cannot edit it"));
        }
        Ok(())
    }

    pub fn preview(&self, current: &ExportDoc, patch: &Patch) -> Result<Preview> {
        self.evaluate(current, patch).map(|(_, p)| p)
    }

    pub fn save(&self, current: &ExportDoc, patch: &Patch) -> Result<Preview> {
        let (next, preview) = self.evaluate(current, patch)?;
        if let Some(bad) = preview.new_problems.iter().find(|p| p.severity == Severity::Error) {
            return Err(PortolanError::new("invalid-entry", bad.message.clone()));
        }
        self.write(&patch.path, patch, &next)?;
        Ok(preview)
    }

    /// checked again right before writing: someone may have saved between the preview and now
    fn write(&self, path: &str, patch: &Patch, next: &[u8]) -> Result<()> {
        let (file, fresh) = read_source(&self.root, path)?;
        apply_patch(&fresh, patch)?;
        write_atomic(&file, next)
    }

    /// Adds one entry to an allowlisted array file; an entry that introduces an error is refused.
    pub fn append(&self, current: &ExportDoc, path: &str, element: &Value) -> Result<Preview> {
        if !self.config.append_paths.iter().any(|p| p == path) {
            return Err(PortolanError::new("bad-request", format!("{path} does not accept new entries")));
        }
        if !element.is_object() {
            return Err(PortolanError::new("bad-request", "the entry must be a JSON object"));
        }
        self.writable()?;
        let path = self.known(current, path)?;
        let (_, bytes) = read_source(&self.root, path)?;
        let mut patch = append_span(&bytes, element)?;
        patch.path = path.to_string();
        let (next, preview) = self.evaluate(current, &patch)?;
        if let Some(bad) = preview.new_problems.iter().find(|p| p.severity == Severity::Error) {
            return Err(PortolanError::new("invalid-entry", bad.message.clone()));
        }
        self.write(path, &patch, &next)?;
        Ok(preview)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// a repo whose "exporter" is a tiny script that copies a prepared export, so the flow is real without the game
    fn repo(marks: &str) -> (tempfile::TempDir, Workspace) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("data")).unwrap();
        std::fs::write(dir.path().join("data/marks.json"), marks).unwrap();
        let script = r#"param($root,$out)
$f = Get-Content -Raw (Join-Path $root 'data/marks.json') | ConvertFrom-Json
$bad = @($f | Where-Object { $_.bad }).Count
$sha = ([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash([IO.File]::ReadAllBytes((Join-Path $root 'data/marks.json')))) -replace '-','').ToLower()
$problems = @(); if ($bad -gt 0) { $problems = @(@{severity='error'; message='bad entry'}) }
$doc = @{contractVersion=1; sources=@(@{path='data/marks.json'; sha256=$sha; eol='lf'; bom=$false; bytes=1}); types=@(); entities=@(); relations=@(); problems=$problems; metrics=@()}
$doc | ConvertTo-Json -Depth 6 | Set-Content $out
if ($bad -gt 0) { exit 2 }"#;
        std::fs::write(dir.path().join("export.ps1"), script).unwrap();
        std::fs::write(
            dir.path().join("portolan.config.json"),
            json!({"exportCommand": ["powershell", "-NoProfile", "-File", "export.ps1", "{root}", "{out}"], "copyPaths": ["data"], "appendPaths": ["data/marks.json"]}).to_string(),
        )
        .unwrap();
        let ws = Workspace::open(dir.path()).unwrap();
        (dir, ws)
    }

    #[test]
    #[cfg(windows)]
    fn append_writes_after_a_clean_preview_and_refuses_an_entry_that_adds_an_error() {
        let (dir, ws) = repo("[]\n");
        let doc = ws.run_export(&ws.root).unwrap();
        ws.append(&doc, "data/marks.json", &json!({"ok": true})).unwrap();
        assert!(std::fs::read_to_string(dir.path().join("data/marks.json")).unwrap().contains("\"ok\": true"));
        let doc = ws.run_export(&ws.root).unwrap();
        let before = std::fs::read(dir.path().join("data/marks.json")).unwrap();
        let err = ws.append(&doc, "data/marks.json", &json!({"bad": true})).unwrap_err();
        assert_eq!(err.code, "invalid-entry");
        assert_eq!(std::fs::read(dir.path().join("data/marks.json")).unwrap(), before, "a refused entry leaves the file alone");
    }

    #[test]
    #[cfg(windows)]
    fn only_listed_files_and_allowlisted_appends_are_reachable() {
        let (_d, ws) = repo("[]\n");
        let doc = ws.run_export(&ws.root).unwrap();
        assert_eq!(ws.append(&doc, "export.ps1", &json!({})).unwrap_err().code, "bad-request");
        assert_eq!(ws.element(&doc, "export.ps1", "0", 0, 1).unwrap_err().code, "unknown-source");
        assert_eq!(ws.element(&doc, "data/marks.json", "0", 0, 1).unwrap_err().code, "stale");
    }

    #[test]
    #[cfg(windows)]
    fn a_save_is_refused_when_the_file_changed_after_the_export() {
        let (dir, ws) = repo("[1]\n");
        let doc = ws.run_export(&ws.root).unwrap();
        let sha = doc.sources[0].sha256.clone();
        std::fs::write(dir.path().join("data/marks.json"), "[2]\n").unwrap();
        let p = Patch { path: "data/marks.json".into(), sha256: sha, start: 1, end: 2, replacement: "3".into(), fragment: false };
        assert_eq!(ws.save(&doc, &p).unwrap_err().code, "stale");
    }

    #[test]
    fn a_read_only_workspace_refuses_every_write() {
        let (_dir, mut ws) = repo("[1]\n");
        let doc = ws.run_export(&ws.root).unwrap();
        ws.config.read_only = true;
        let p = Patch { path: "data/marks.json".into(), sha256: doc.sources[0].sha256.clone(), start: 1, end: 2, replacement: "3".into(), fragment: false };
        assert_eq!(ws.save(&doc, &p).unwrap_err().code, "read-only");
        assert_eq!(ws.preview(&doc, &p).unwrap_err().code, "read-only");
        assert_eq!(ws.append(&doc, "data/marks.json", &json!({"a": 1})).unwrap_err().code, "read-only");
    }

    #[test]
    fn export_arguments_take_secrets_from_the_environment() {
        unsafe { std::env::set_var("STUDIO_TEST_TOKEN", "abc") };
        let got = expand("Authorization: Bearer {env:STUDIO_TEST_TOKEN} {root}", Path::new("R"), Path::new("O")).unwrap();
        assert_eq!(got, "Authorization: Bearer abc R");
        assert_eq!(expand("{env:STUDIO_TEST_MISSING_VAR}", Path::new("R"), Path::new("O")).unwrap_err().code, "config");
    }
}
