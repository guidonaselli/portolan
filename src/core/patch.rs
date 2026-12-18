//! Write-back by byte span: replaces one element of a JSON file and nothing else, keeping BOM, line endings and every other byte.
use super::error::{Result, PortolanError};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Patch {
    pub path: String,
    pub sha256: String,
    pub start: usize,
    pub end: usize,
    pub replacement: String,
    /// an insertion piece: only the whole file has to be valid JSON
    #[serde(default)]
    pub fragment: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Diff {
    pub removed: Vec<String>,
    pub added: Vec<String>,
    pub line: usize,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// `rel` joined under `root`; a path that leaves the root is refused (the trust boundary of every read and write).
pub fn safe_path(root: &Path, rel: &str) -> Result<PathBuf> {
    // a drive letter or backslash is a path escape on Windows and a plain name elsewhere; the contract says forward slashes only
    if rel.contains(':') || rel.contains('\\') {
        return Err(PortolanError::new("outside-root", format!("{rel} is outside the repo")));
    }
    let mut out = root.to_path_buf();
    for c in Path::new(rel).components() {
        match c {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            _ => return Err(PortolanError::new("outside-root", format!("{rel} is outside the repo"))),
        }
    }
    Ok(out)
}

pub fn read_source(root: &Path, rel: &str) -> Result<(PathBuf, Vec<u8>)> {
    let file = safe_path(root, rel)?;
    if !file.exists() {
        return Err(PortolanError::new("missing", format!("{rel} does not exist")));
    }
    let bytes = std::fs::read(&file).map_err(|e| PortolanError::new("io", format!("{rel}: {e}")))?;
    Ok((file, bytes))
}

fn strip_bom(b: &[u8]) -> &[u8] {
    b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(b)
}

fn has_crlf(b: &[u8]) -> bool {
    b.windows(2).any(|w| w == b"\r\n")
}

/// New file bytes, or an error when the file changed on disk, the span is wrong or the result would not be valid JSON.
pub fn apply_patch(bytes: &[u8], p: &Patch) -> Result<Vec<u8>> {
    if sha256_hex(bytes) != p.sha256 {
        return Err(PortolanError::new("stale", "the file changed on disk since it was exported; reload before saving"));
    }
    if p.end < p.start || p.end > bytes.len() {
        return Err(PortolanError::new("bad-span", "span outside the file"));
    }
    if !p.fragment {
        serde_json::from_str::<serde_json::Value>(&p.replacement)
            .map_err(|e| PortolanError::new("invalid-json", format!("replacement is not valid JSON: {e}")))?;
    }
    let eol = if has_crlf(bytes) { "\r\n" } else { "\n" };
    let fixed = p.replacement.replace("\r\n", "\n").replace('\n', eol);
    let mut out = Vec::with_capacity(bytes.len() + fixed.len());
    out.extend_from_slice(&bytes[..p.start]);
    out.extend_from_slice(fixed.as_bytes());
    out.extend_from_slice(&bytes[p.end..]);
    serde_json::from_slice::<serde_json::Value>(strip_bom(&out))
        .map_err(|e| PortolanError::new("invalid-json", format!("the file would stop being valid JSON: {e}")))?;
    Ok(out)
}

/// Span that appends one element to a root JSON array, empty or not, so adding goes through the same preview and save path as editing.
pub fn append_span(bytes: &[u8], element: &serde_json::Value) -> Result<Patch> {
    let close = bytes.iter().rposition(|&b| b == b']').ok_or_else(|| PortolanError::new("bad-span", "the file is not a JSON array"))?;
    let last = bytes[..close].iter().rposition(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r'));
    let text = serde_json::to_string_pretty(element).unwrap().replace('\n', "\n  ");
    let (start, end, replacement) = match last {
        Some(q) if bytes[q] != b'[' => (q + 1, q + 1, format!(",\n  {text}")),
        Some(q) => (q + 1, close, format!("\n  {text}\n")),
        None => return Err(PortolanError::new("bad-span", "the file is not a JSON array")),
    };
    Ok(Patch { path: String::new(), sha256: sha256_hex(bytes), start, end, replacement, fragment: true })
}

pub fn line_diff(before: &str, after: &str) -> Diff {
    let a: Vec<&str> = before.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let b: Vec<&str> = after.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let mut s = 0;
    while s < a.len() && s < b.len() && a[s] == b[s] {
        s += 1;
    }
    let (mut ea, mut eb) = (a.len(), b.len());
    while ea > s && eb > s && a[ea - 1] == b[eb - 1] {
        ea -= 1;
        eb -= 1;
    }
    Diff { removed: a[s..ea].iter().map(|l| l.to_string()).collect(), added: b[s..eb].iter().map(|l| l.to_string()).collect(), line: s + 1 }
}

/// temp file + rename: a crash never leaves a half-written content file
pub fn write_atomic(file: &Path, bytes: &[u8]) -> Result<()> {
    let io = |e: std::io::Error| PortolanError::new("io", format!("{}: {e}", file.display()));
    let dir = file.parent().ok_or_else(|| PortolanError::new("io", "no parent folder"))?;
    std::fs::create_dir_all(dir).map_err(io)?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let tmp = dir.join(format!(".{stamp}.studio-tmp"));
    std::fs::write(&tmp, bytes).map_err(io)?;
    std::fs::rename(&tmp, file).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        io(e)
    })
}

pub fn text_without_bom(bytes: &[u8]) -> String {
    String::from_utf8_lossy(strip_bom(bytes)).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn patch(bytes: &[u8], start: usize, end: usize, replacement: &str) -> Patch {
        Patch { path: "a.json".into(), sha256: sha256_hex(bytes), start, end, replacement: replacement.into(), fragment: false }
    }

    #[test]
    fn replaces_only_the_span_and_keeps_every_other_byte() {
        let src = b"[\n  {\"id\":1},\n  {\"id\":2}\n]\n";
        let a = src.windows(8).position(|w| w == b"{\"id\":1}").unwrap();
        let out = apply_patch(src, &patch(src, a, a + 8, "{\"id\":9}")).unwrap();
        assert_eq!(out, b"[\n  {\"id\":9},\n  {\"id\":2}\n]\n");
    }

    #[test]
    fn rejects_when_the_file_changed_since_export() {
        let src = b"[1]";
        let mut p = patch(src, 1, 2, "2");
        p.sha256 = sha256_hex(b"[0]");
        assert_eq!(apply_patch(src, &p).unwrap_err().code, "stale");
    }

    #[test]
    fn rejects_a_span_outside_the_file_and_invalid_json() {
        let src = b"[1]";
        assert_eq!(apply_patch(src, &patch(src, 1, 99, "2")).unwrap_err().code, "bad-span");
        assert_eq!(apply_patch(src, &patch(src, 1, 2, "{nope")).unwrap_err().code, "invalid-json");
    }

    #[test]
    fn the_replacement_takes_the_file_line_endings_and_bom_survives() {
        let mut src = vec![0xef, 0xbb, 0xbf];
        src.extend_from_slice(b"[\r\n  {\"a\":1}\r\n]\r\n");
        let a = src.iter().position(|&b| b == b'{').unwrap();
        let out = apply_patch(&src, &patch(&src, a, a + 7, "{\n  \"a\": 2\n}")).unwrap();
        assert_eq!(&out[..3], &[0xef, 0xbb, 0xbf]);
        assert!(String::from_utf8_lossy(&out).contains("{\r\n  \"a\": 2\r\n}"));
        assert!(!String::from_utf8_lossy(&out).contains("\n\n"));
    }

    #[test]
    fn a_patch_that_breaks_the_whole_file_is_refused() {
        let src = b"[1,2]";
        let mut p = patch(src, 1, 2, "1,");
        p.fragment = true;
        assert_eq!(apply_patch(src, &p).unwrap_err().code, "invalid-json");
    }

    #[test]
    fn appends_to_an_empty_and_to_a_filled_array() {
        let e = json!({"a": 1});
        for (src, want) in [(&b"[]\n"[..], "[\n  {\n    \"a\": 1\n  }\n]\n"), (&b"[\n  {\"b\":2}\n]\n"[..], "[\n  {\"b\":2},\n  {\n    \"a\": 1\n  }\n]\n")] {
            let p = append_span(src, &e).unwrap();
            assert_eq!(String::from_utf8(apply_patch(src, &p).unwrap()).unwrap(), want);
        }
        assert_eq!(append_span(b"{}", &e).unwrap_err().code, "bad-span");
    }

    #[test]
    fn line_diff_reports_the_changed_lines_only() {
        let d = line_diff("a\nb\nc", "a\nB\nc");
        assert_eq!((d.removed, d.added, d.line), (vec!["b".to_string()], vec!["B".to_string()], 2));
        assert!(line_diff("a\r\nb", "a\nb").removed.is_empty());
    }

    #[test]
    fn paths_that_leave_the_root_are_refused() {
        let root = Path::new("repo");
        assert!(safe_path(root, "Content/Data/a.json").is_ok());
        assert_eq!(safe_path(root, "../secret").unwrap_err().code, "outside-root");
        assert_eq!(safe_path(root, "/etc/passwd").unwrap_err().code, "outside-root");
        assert_eq!(safe_path(root, "C:/Windows/x").unwrap_err().code, "outside-root");
    }

    #[test]
    fn write_atomic_replaces_the_file_and_leaves_no_temp() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("x.json");
        write_atomic(&f, b"1").unwrap();
        write_atomic(&f, b"22").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"22");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
