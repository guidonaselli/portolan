//! Quick edit of scalar fields inside one record's JSON text, without reformatting the rest.
use serde_json::Value;

pub struct Quick {
    pub key: String,
    /// the value as the JSON text has it (strings keep their quotes)
    pub raw: String,
}

/// byte range of the value of `"key": <value>` at every place the key appears, as (value_start, value_end)
fn occurrences(text: &str, key: &str) -> Vec<(usize, usize)> {
    let needle = format!("\"{key}\"");
    let b = text.as_bytes();
    let mut found = vec![];
    let mut from = 0;
    while let Some(p) = text[from..].find(&needle) {
        let mut i = from + p + needle.len();
        from = i;
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() || b[i] != b':' {
            continue;
        }
        i += 1;
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let start = i;
        if i < b.len() && b[i] == b'"' {
            i += 1;
            while i < b.len() && b[i] != b'"' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i += 1;
        } else {
            while i < b.len() && !matches!(b[i], b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n') {
                i += 1;
            }
        }
        found.push((start, i.min(b.len())));
    }
    found
}

/// top-level scalar fields that appear once in the element, so a text edit cannot touch a nested homonym
pub fn quick_fields(text: &str) -> Vec<Quick> {
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(text) else { return vec![] };
    map.iter()
        .filter(|(_, v)| matches!(v, Value::Null | Value::String(_) | Value::Number(_) | Value::Bool(_)))
        .filter_map(|(k, _)| {
            let o = occurrences(text, k);
            (o.len() == 1).then(|| Quick { key: k.clone(), raw: text[o[0].0..o[0].1].to_string() })
        })
        .collect()
}

pub fn set_scalar(text: &str, key: &str, input: &str) -> String {
    let literal = matches!(input, "true" | "false" | "null") || serde_json::from_str::<Value>(input).is_ok_and(|v| v.is_number());
    let raw = if literal { input.to_string() } else { Value::String(input.to_string()).to_string() };
    match occurrences(text, key).as_slice() {
        [(s, e)] => format!("{}{}{}", &text[..*s], raw, &text[*e..]),
        _ => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = "{\n  \"id\": 3,\n  \"name\": \"a, \\\"b\\\"\",\n  \"nested\": { \"id\": 7 },\n  \"list\": [1]\n}";

    #[test]
    fn only_scalars_that_appear_once_are_offered() {
        let keys: Vec<String> = quick_fields(T).into_iter().map(|q| q.key).collect();
        assert_eq!(keys, vec!["name"]); // `id` also appears inside `nested`
    }

    #[test]
    fn setting_a_value_touches_nothing_else() {
        let out = set_scalar(T, "name", "x \"y\"");
        assert_eq!(out, T.replace("\"a, \\\"b\\\"\"", "\"x \\\"y\\\"\""));
        let num = set_scalar("{\"n\": 1, \"s\": \"a\"}", "n", "42");
        assert_eq!(num, "{\"n\": 42, \"s\": \"a\"}");
        assert_eq!(set_scalar("{\"s\": \"a\"}", "s", "42"), "{\"s\": 42}"); // a number typed in a text field becomes a number
        assert_eq!(set_scalar(T, "id", "9"), T); // ambiguous key: unchanged
    }

    #[test]
    fn invalid_json_offers_nothing() {
        assert!(quick_fields("{nope").is_empty());
    }
}
