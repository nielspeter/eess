//! `eess_kernel::json_parse` against Node's `JSON.parse` over the pool `json_parse_pool/record.mjs`
//! recorded (findings 5292, 5322, 5341): for each text, its value or the `SyntaxError`'s message,
//! word for word, a message that quotes half of a surrogate pair by its UTF-16 code units.
use eess_kernel::json_parse::{JsString, JsonError, JsonValue, json_parse};
use serde_json::Value;

/// `JSON.stringify` of a string: half of a surrogate pair alone as `\udXXX`.
fn quoted(s: &JsString) -> String {
    let units: Vec<u16> = match s {
        JsString::Text(t) => t.encode_utf16().collect(),
        JsString::Units(u) => u.clone(),
    };
    let mut out = String::from('"');
    for c in char::decode_utf16(units) {
        match c {
            Ok('"') => out.push_str("\\\""),
            Ok('\\') => out.push_str("\\\\"),
            Ok('\u{8}') => out.push_str("\\b"),
            Ok('\u{c}') => out.push_str("\\f"),
            Ok('\n') => out.push_str("\\n"),
            Ok('\r') => out.push_str("\\r"),
            Ok('\t') => out.push_str("\\t"),
            Ok(c) if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            Ok(c) => out.push(c),
            Err(lone) => out.push_str(&format!("\\u{:04x}", lone.unpaired_surrogate())),
        }
    }
    out.push('"');
    out
}

/// The value as `record.mjs`'s `canon` writes it: a number as `String()` writes it (`-0` named), a
/// string as `JSON.stringify` writes it, an object's keys sorted by code unit.
fn canon(v: &JsonValue) -> String {
    match v {
        JsonValue::Null => "null".into(),
        JsonValue::Bool(b) => b.to_string(),
        JsonValue::Number(n) if *n == 0.0 && n.is_sign_negative() => "-0".into(),
        JsonValue::Number(n) => eess_kernel::js::number(*n),
        JsonValue::String(s) => quoted(s),
        JsonValue::Array(items) => {
            format!(
                "[{}]",
                items.iter().map(canon).collect::<Vec<_>>().join(",")
            )
        }
        JsonValue::Object(members) => {
            let mut keyed: Vec<(Vec<u16>, String)> = members
                .iter()
                .map(|(k, v)| {
                    let units = match k {
                        JsString::Text(t) => t.encode_utf16().collect(),
                        JsString::Units(u) => u.clone(),
                    };
                    (units, format!("{}:{}", quoted(k), canon(v)))
                })
                .collect();
            keyed.sort();
            let members: Vec<String> = keyed.into_iter().map(|(_, m)| m).collect();
            format!("{{{}}}", members.join(","))
        }
    }
}

#[test]
fn json_parse_answers_as_node_does() {
    let pool: Value = serde_json::from_str(include_str!("json_parse_pool/answers.json")).unwrap();
    let cases = pool["cases"].as_array().unwrap();
    let (mut same, mut wrong) = (0, Vec::new());
    for case in cases {
        let text = case["text"].as_str().unwrap();
        let units: Option<Vec<u16>> = case.get("units").map(|u| {
            u.as_array()
                .unwrap()
                .iter()
                .map(|n| u16::try_from(n.as_u64().unwrap()).unwrap())
                .collect()
        });
        let identical = match (json_parse(text), &case["value"], &units) {
            (Ok(v), Value::String(node), _) => canon(&v) == *node,
            (Err(JsonError::Syntax(JsString::Units(m))), _, Some(node)) => m == *node,
            (Err(JsonError::Syntax(JsString::Text(m))), _, None) => {
                case["message"].as_str() == Some(m.as_str())
            }
            _ => false,
        };
        if identical {
            same += 1;
        } else {
            wrong.push(format!(
                "{text:?}: node {case}, native {:?}",
                json_parse(text)
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} differ:\n{}",
        wrong.len(),
        cases.len(),
        wrong.join("\n")
    );
    // Every answer of Node's, none declined (finding 5341).
    assert_eq!(same, cases.len());
    assert_eq!(cases.len(), 2413);
}
