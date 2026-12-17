//! Interface text: Spanish is the source language, English is looked up by the Spanish sentence.
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Es,
    En,
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set(l: Lang) {
    LANG.store(l as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    if LANG.load(Ordering::Relaxed) == 1 { Lang::En } else { Lang::Es }
}

pub fn code(l: Lang) -> &'static str {
    if l == Lang::En { "en" } else { "es" }
}

pub fn from_code(s: &str) -> Option<Lang> {
    match s {
        "es" => Some(Lang::Es),
        "en" => Some(Lang::En),
        _ => None,
    }
}

/// Windows UI language, used the first time (before the user picks one)
pub fn system() -> Lang {
    let v = std::env::var("LANG").or_else(|_| std::env::var("LC_ALL")).unwrap_or_default().to_lowercase();
    if v.starts_with("es") { return Lang::Es; }
    #[cfg(windows)]
    {
        let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() } & 0xff;
        return if id == 0x0a { Lang::Es } else { Lang::En };
    }
    #[allow(unreachable_code)]
    Lang::En
}

fn table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| super::strings::EN.iter().copied().collect())
}

/// `es` is the Spanish text in the source; the English one comes from the table
pub fn tr(es: &'static str) -> &'static str {
    if lang() == Lang::En { table().get(es).copied().unwrap_or(es) } else { es }
}

/// `tr` for a template whose `{}` are filled in order
pub fn tf(es: &'static str, args: &[&dyn Display]) -> String {
    let mut out = String::new();
    let mut it = args.iter();
    let mut rest = tr(es);
    while let Some(i) = rest.find("{}") {
        out.push_str(&rest[..i]);
        if let Some(a) = it.next() {
            out.push_str(&a.to_string());
        }
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

/// `tf` choosing the singular template when the count is exactly 1
pub fn tn(n: usize, one: &'static str, many: &'static str) -> String {
    tf(if n == 1 { one } else { many }, &[&n])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_translated_text_has_an_english_version_and_the_same_holes() {
        let mut seen = std::collections::HashSet::new();
        for (es, en) in super::super::strings::EN {
            assert!(seen.insert(*es), "duplicate: {es}");
            assert!(!en.is_empty(), "empty: {es}");
            assert_eq!(es.matches("{}").count(), en.matches("{}").count(), "holes differ: {es}");
        }
    }

    /// every `tr("…")` / `tf("…")` / `tr("…")` literal in the UI and the core must be in the table
    #[test]
    fn every_literal_passed_to_t_is_in_the_table() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut missing = vec![];
        let mut stack = vec![src];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("strings.rs") && !p.ends_with("i18n.rs") {
                    let text = std::fs::read_to_string(&p).unwrap();
                    for call in ["tr(\"", "tf(\""] {
                        let mut from = 0;
                        while let Some(i) = text[from..].find(call) {
                            let start = from + i + call.len();
                            let boundary = text[..from + i].chars().last().is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
                            let end = start + text[start..].find('"').unwrap();
                            let lit = &text[start..end];
                            if boundary && !super::super::strings::EN.iter().any(|(es, _)| *es == lit) {
                                missing.push(format!("{}: {lit}", p.display()));
                            }
                            from = end;
                        }
                    }
                }
            }
        }
        assert!(missing.is_empty(), "missing English text:\n{}", missing.join("\n"));
    }

    #[test]
    fn holes_are_filled_in_order() {
        set(Lang::Es);
        assert_eq!(tf("{} de {}", &[&3, &9]), "3 de 9");
    }
}
