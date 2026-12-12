//! eess-md's field reader (`resolveFieldValue`), replayed against its native counterpart; a mark
//! declared `undefined`, which a `collectTaskItems` case cannot hand the engine as JSON. A document is rebuilt from its
//! text by the native parse, as a corpus builds it: the recorded tree is eess's, not an input.
use eess_md_native::docs::{D, FieldSpec, RegionOf};
use eess_md_native::field_reading::{self, Depth, Reading, Refused};
use eess_md_native::fields::{Cut, Form, Grammar};
use serde_json::{Value, json};

static NULL: Value = Value::Null;

fn at(input: &[Value], i: usize) -> &Value {
    input.get(i).unwrap_or(&NULL)
}

fn config(message: String) -> Value {
    json!({ "threw": { "name": "ArchConfigError", "message": message } })
}

/// A recorded `MdDocument` as the native one: its path, whether frozen, and its text.
fn document(doc: &Value) -> Result<D, String> {
    let rel = doc["relPath"]
        .as_str()
        .ok_or("a document without relPath")?;
    let file = doc["file"].as_str().ok_or("a document without file")?;
    let root = file
        .strip_suffix(rel)
        .and_then(|r| r.strip_suffix('/'))
        .ok_or("a document whose file does not end in its relPath")?;
    let text = doc["text"].as_str().ok_or("a document without text")?;
    let (value, _, not_read) = eess_md_native::cmd::corpus::parse_once(text);
    Ok(D::new(
        root,
        rel,
        doc["frozen"] == true,
        text,
        value,
        not_read,
    ))
}

fn strings(v: &Value, what: &str) -> Result<Vec<String>, String> {
    match v {
        Value::Null => Ok(Vec::new()),
        Value::Array(items) => items
            .iter()
            .map(|x| {
                x.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("{what} holds a value that is not a string"))
            })
            .collect(),
        _ => Err(format!("{what} is not an array")),
    }
}

/// `resolveFieldValue(doc, options)`.
fn resolve_field_value(input: &[Value]) -> Result<Value, String> {
    let Value::Object(o) = at(input, 1) else {
        return Err("options that are not an object".into());
    };
    if let Some(k) = o
        .keys()
        .find(|k| !["label", "aliases", "forms", "region", "oneOf"].contains(&k.as_str()))
    {
        return Err(format!("the option `{k}`"));
    }
    let label = o
        .get("label")
        .and_then(Value::as_str)
        .ok_or("a label that is not a string")?;
    let aliases = strings(o.get("aliases").unwrap_or(&NULL), "aliases")?;
    let forms = strings(o.get("forms").unwrap_or(&NULL), "forms")?
        .iter()
        .map(|f| Form::of(f))
        .collect::<Result<Vec<_>, _>>()?;
    let (region, depth) = match o.get("region").unwrap_or(&NULL) {
        Value::Null => (RegionOf::Whole, Depth::Absent),
        Value::String(s) if s == "header" => (RegionOf::Header, Depth::Absent),
        Value::Object(r) => {
            if let Some(k) = r.keys().find(|k| *k != "section" && *k != "depth") {
                return Err(format!("the region option `{k}`"));
            }
            let section = r
                .get("section")
                .and_then(Value::as_str)
                .ok_or("a region section that is not text")?;
            let (depth, native) = match r.get("depth") {
                None | Some(Value::Null) => (Depth::Absent, None),
                Some(Value::Number(n)) => {
                    (Depth::Number(n.as_f64().unwrap_or(f64::NAN)), n.as_u64())
                }
                Some(Value::Object(m)) => match m.get("$number").and_then(Value::as_str) {
                    Some(w) => (Depth::Written(w), None),
                    None => (Depth::NotANumber, None),
                },
                Some(_) => (Depth::NotANumber, None),
            };
            (
                RegionOf::Section(
                    eess_md_native::corpus_rule::NameOf::Exact(section.to_string()),
                    native,
                ),
                depth,
            )
        }
        other => return Err(format!("a region eess-md refuses as malformed: {other}")),
    };
    let one_of = o.get("oneOf").is_some_and(|v| !v.is_null());
    if let Err(Refused::Config(m)) =
        field_reading::check_reader_options(label, &aliases, &forms, one_of, depth)
    {
        return Ok(config(m));
    }
    let d = document(at(input, 0))?;
    let g = Grammar::new();
    let spec = FieldSpec::general(label, &aliases, &forms, Cut::Clean, region);
    let undecided = |u: &field_reading::Undecided| json!({ "file": u.file, "line": u.line, "element": u.element, "message": u.message });
    Ok(
        json!({ "value": match field_reading::resolve_field_value(&spec, &g, &d) {
            Ok(Reading::Value { values, line, label, form, notes }) => json!({
                "kind": "value", "values": values, "line": line, "label": label, "form": form.name(),
                "notes": notes.iter().map(undecided).collect::<Vec<_>>(),
            }),
            Ok(Reading::Absent { message }) => json!({ "kind": "absent", "message": message }),
            Ok(Reading::Unreadable { causes }) => json!({
                "kind": "unreadable", "causes": causes.iter().map(undecided).collect::<Vec<_>>(),
            }),
            Err(Refused::Config(m)) => return Ok(config(m)),
            Err(Refused::ContractBroken) => return Err("the verdict broke its contract".into()),
        }}),
    )
}

/// A mark declared `undefined` is a key whose value JSON cannot hold: the recorder tags it, and the
/// native reader reads JSON. `None` for any other call.
pub fn undefined_mark(raw: &[Value]) -> Option<Result<Value, String>> {
    raw.get(1)
        .and_then(|r| r["marks"].as_object())
        .is_some_and(|m| m.values().any(|v| v.get("$undefined").is_some()))
        .then(|| Err("a mark declared `undefined`, which no JSON value holds".into()))
}

/// The answer of one of these functions; `None` when `name` is not one of them. `input` is the
/// recorded input as plain JSON.
pub fn call(name: &str, input: &[Value]) -> Option<Result<Value, String>> {
    Some(match name {
        "resolveFieldValue" => resolve_field_value(input),
        _ => return None,
    })
}
