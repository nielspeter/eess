//! `JSON.stringify(value, null, indent)` as JavaScript writes it: an object's array-index keys first
//! in ascending order, then the others in the order they were made; a number as `String(n)`. A
//! value JavaScript would hold differently (an integer past 2^53, a fraction it prints with an
//! exponent) is refused by name.
use serde_json::{Map, Value};

/// A string as `JSON.stringify` quotes it.
pub fn quote(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// A key JavaScript orders first: a canonical array index (`0`, `1`, … below 2^32 - 1).
fn array_index(key: &str) -> Option<u32> {
    if key.is_empty() || (key.len() > 1 && key.starts_with('0')) {
        return None;
    }
    key.parse::<u32>().ok().filter(|n| *n != u32::MAX)
}

/// An object's keys in the order JavaScript enumerates them.
pub fn keys(map: &Map<String, Value>) -> Vec<&String> {
    let mut indexed: Vec<(u32, &String)> = map
        .keys()
        .filter_map(|k| array_index(k).map(|n| (n, k)))
        .collect();
    indexed.sort_by_key(|(n, _)| *n);
    let mut out: Vec<&String> = indexed.into_iter().map(|(_, k)| k).collect();
    out.extend(map.keys().filter(|k| array_index(k).is_none()));
    out
}

fn number(n: &serde_json::Number) -> Result<String, String> {
    const SAFE: f64 = 9_007_199_254_740_992.0;
    // A whole number past i64 (a u64) is past 2^53 too: read as f64, it is refused below.
    if let Some(i) = n.as_i64() {
        if (i as f64).abs() <= SAFE {
            return Ok(i.to_string());
        }
    } else if let Some(f) = n.as_f64() {
        if f.is_finite() && f.fract() == 0.0 && f.abs() <= SAFE {
            // Every digit, no fraction; `-0` is written `0`, as `String(-0)` writes it.
            return Ok(if f == 0.0 {
                "0".to_string()
            } else {
                format!("{f:.0}")
            });
        }
        if f.is_finite() && f.fract() != 0.0 && f.abs() >= 1e-6 && f.abs() < 1e21 {
            // Shortest round-trip digits, positional: what both languages print in this range.
            return Ok(format!("{f}"));
        }
    }
    Err(format!(
        "the number {n} is one JavaScript holds or prints differently"
    ))
}

fn write(value: &Value, indent: &str, depth: usize, out: &mut String) -> Result<(), String> {
    let pad = |out: &mut String, depth: usize| {
        out.push('\n');
        for _ in 0..depth {
            out.push_str(indent);
        }
    };
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&number(n)?),
        Value::String(s) => quote(s, out),
        Value::Array(items) if items.is_empty() => out.push_str("[]"),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if !indent.is_empty() {
                    pad(out, depth + 1);
                }
                write(item, indent, depth + 1, out)?;
            }
            if !indent.is_empty() {
                pad(out, depth);
            }
            out.push(']');
        }
        Value::Object(map) if map.is_empty() => out.push_str("{}"),
        Value::Object(map) => {
            out.push('{');
            for (i, key) in keys(map).into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if !indent.is_empty() {
                    pad(out, depth + 1);
                }
                quote(key, out);
                out.push(':');
                if !indent.is_empty() {
                    out.push(' ');
                }
                write(&map[key], indent, depth + 1, out)?;
            }
            if !indent.is_empty() {
                pad(out, depth);
            }
            out.push('}');
        }
    }
    Ok(())
}

/// `JSON.stringify(value, null, indent)`; JavaScript keeps at most ten characters of the indent.
pub fn stringify(value: &Value, indent: &str) -> Result<String, String> {
    let indent: String = indent.chars().take(10).collect();
    let mut out = String::new();
    write(value, &indent, 0, &mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_keys_come_first_and_numbers_print_as_javascript_does() {
        let v: Value =
            serde_json::from_str(r#"{"b":1,"2":2.0,"a":[1.5,{}],"01":null,"1":"\u0001\n"}"#)
                .unwrap();
        assert_eq!(
            stringify(&v, "  ").unwrap(),
            "{\n  \"1\": \"\\u0001\\n\",\n  \"2\": 2,\n  \"b\": 1,\n  \"a\": [\n    1.5,\n    {}\n  ],\n  \"01\": null\n}"
        );
        let whole: Value = serde_json::from_str("[-0.0, 3.0, -9007199254740992.0]").unwrap();
        assert_eq!(stringify(&whole, "").unwrap(), "[0,3,-9007199254740992]");
        let big: Value = serde_json::from_str("[1e-7]").unwrap();
        assert!(stringify(&big, "").is_err());
        // Past i64 a whole number is a u64, past 2^53 too: refused, as every number JavaScript
        // would hold otherwise.
        let past: Value = serde_json::from_str("[18446744073709551615]").unwrap();
        assert!(stringify(&past, "").is_err());
        // `0` and `10` are array indices, ordered first; Node 24's `JSON.stringify` of
        // `JSON.parse` of the same text.
        let keys: Value = serde_json::from_str(r#"{"b":1,"10":2,"0":3,"x":4}"#).unwrap();
        assert_eq!(
            stringify(&keys, "").unwrap(),
            r#"{"0":3,"10":2,"b":1,"x":4}"#
        );
    }
}
