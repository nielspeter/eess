//! The eess-mermaid pure-function cases (`native/conformance/cases/functions/eess-mermaid/`, schema
//! `eess-function-cases/1`): every call a test of the package's `pure function (dialect)` seam made
//! to one of its exported functions, as `{ function, input, output | threw }`, replayed against the
//! Rust function of the same contract. A case is judged, or declined with a reason (no Rust
//! counterpart, an input that is not data, module state, the disk). A judged case that differs fails
//! the test unless `known-differences.json` names it with its cause. Recorded answers are never edited.
//!
//! The same recorded calls also judge the seam's data answers (`plan::parse_answer`,
//! `plan::read_answer`), which the host's glue hands the package's callers.
//!
//!   cargo test -p eess-mermaid-native --test function_cases -- --nocapture
//!   FUNCTION_CASES=<dir>, EESS_ROOT=<clone>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON).

const PACKAGE: &str = "eess-mermaid";

/// The functions with a Rust counterpart, by eess-mermaid's JavaScript name.
const MAPPED: &[(&str, &str)] = &[
    ("diagramKind", "kind::diagram_kind"),
    ("diagramPreamble", "kind::diagram_preamble"),
    ("frontmatterYaml", "kind::frontmatter_yaml"),
    ("hasTrailingComment", "kind::has_trailing_comment"),
    ("parseClassDiagram", "model::parse_class, model::class_ast"),
    ("parseErDiagram", "model::parse_er, model::er_ast"),
    ("parseDirectives", "model::parse_directives"),
    ("validateReferences", "model::validate_references"),
    ("collectEntities", "model::collect_entities"),
    ("collectErRelationships", "model::collect_er_relationships"),
    ("findDirective", "model::find_directive"),
];

/// `MermaidParseError`, as the parsers throw it.
fn parse_error(errors: &[String]) -> Value {
    json!({ "threw": { "name": "MermaidParseError", "message": format!("eess-mermaid parse failed:\n{}", errors.join("\n")) } })
}

/// A syntax tree the test handed in: the recorded call that made it (`{ $made: { function, input } }`,
/// trace/setup.mjs), made again natively.
fn made_text<'a>(input: &'a [Value], function: &str) -> Result<&'a str, String> {
    let made = &input.first().ok_or("no argument")?["$made"];
    if made["function"] != function {
        return Err(format!("argument 0 is not a tree {function}() made"));
    }
    made["input"][0]
        .as_str()
        .ok_or_else(|| format!("{function}() was not given a string"))
}
fn class_tree(input: &[Value]) -> Result<model::Diagram, String> {
    model::parse_class(made_text(input, "parseClassDiagram")?)
        .map_err(|_| "the tree's parse throws natively, where eess made it".to_string())
}
fn er_tree(input: &[Value]) -> Result<model::ErDiagram, String> {
    model::parse_er(made_text(input, "parseErDiagram")?)
        .map_err(|_| "the tree's parse throws natively, where eess made it".to_string())
}

fn call(name: &str, input: &[Value]) -> Result<Value, String> {
    use eess_mermaid_native::kind;
    match name {
        "diagramKind" => Ok(json!({ "value": kind::diagram_kind(&text_arg(input, 0)?) })),
        "diagramPreamble" => Ok(json!({ "value": kind::diagram_preamble(&text_arg(input, 0)?) })),
        "frontmatterYaml" => Ok(json!({ "value": kind::frontmatter_yaml(&text_arg(input, 0)?) })),
        "hasTrailingComment" => {
            Ok(json!({ "value": kind::has_trailing_comment(&text_arg(input, 0)?) }))
        }
        "parseClassDiagram" => Ok(match model::parse_class(&text_arg(input, 0)?) {
            Ok(d) => json!({ "value": model::class_ast(&d) }),
            Err(errors) => parse_error(&errors),
        }),
        "parseErDiagram" => Ok(match model::parse_er(&text_arg(input, 0)?) {
            Ok(d) => json!({ "value": model::er_ast(&d) }),
            Err(errors) => parse_error(&errors),
        }),
        "parseDirectives" => Ok(json!({ "value": model::parse_directives(&class_tree(input)?) })),
        "validateReferences" => {
            Ok(json!({ "value": model::validate_references(&class_tree(input)?) }))
        }
        "collectEntities" => Ok(json!({ "value": model::collect_entities(&er_tree(input)?) })),
        "collectErRelationships" => {
            Ok(json!({ "value": model::collect_er_relationships(&er_tree(input)?) }))
        }
        "findDirective" => {
            Ok(json!({ "value": model::find_directive(&arg(input, 0), &text_arg(input, 1)?) }))
        }
        _ => Err("no Rust counterpart".into()),
    }
}

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use eess_mermaid_native::model;
use serde_json::{Map, Value, json};

#[path = "../../../conformance/replay/known.rs"]
mod known;

const TOKEN: &str = "<EESS>";

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
fn cases_dir() -> PathBuf {
    std::env::var("FUNCTION_CASES")
        .map(PathBuf::from)
        .unwrap_or_else(|_| here().join(format!("../../conformance/cases/functions/{PACKAGE}")))
}
fn eess_root() -> String {
    std::env::var("EESS_ROOT").unwrap_or_else(|_| {
        fs::canonicalize(here().join("../../../native/eess-stock"))
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    })
}

/// The recorder's tagged JSON as plain JSON (as the kernel runner reads it): `$undefined` dropped
/// from objects (null elsewhere), a Set as its array, an error as `{ name, message, ...its fields }`.
fn plain(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(plain).collect()),
        Value::Object(m) => {
            if m.contains_key("$undefined") || m.contains_key("$hole") {
                return Value::Null;
            }
            if let Some(items) = m.get("$array") {
                return plain(items);
            }
            if let Some(items) = m.get("$set") {
                return plain(items);
            }
            if let Some(name) = m.get("$error") {
                let mut out = Map::new();
                out.insert("name".into(), name.clone());
                out.insert(
                    "message".into(),
                    m.get("message").cloned().unwrap_or(Value::Null),
                );
                return Value::Object(out);
            }
            Value::Object(
                m.iter()
                    .filter(|(_, x)| !x.as_object().is_some_and(|o| o.contains_key("$undefined")))
                    .map(|(k, x)| (k.clone(), plain(x)))
                    .collect(),
            )
        }
        other => other.clone(),
    }
}

/// Key order, absent-or-null-or-false and `3` against `3.0` are not differences.
fn canon(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(canon).collect()),
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(_, x)| !x.is_null() && **x != Value::Bool(false))
                .map(|(k, x)| (k.clone(), canon(x)))
                .collect::<BTreeMap<_, _>>()
                .into_iter()
                .collect(),
        ),
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 9.0e15 => json!(f as i64),
            _ => v.clone(),
        },
        other => other.clone(),
    }
}

fn arg(input: &[Value], i: usize) -> Value {
    input.get(i).map(plain).unwrap_or(Value::Null)
}
fn text_arg(input: &[Value], i: usize) -> Result<String, String> {
    arg(input, i)
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("argument {i} is not a string"))
}

enum Verdict {
    Judged { native: Value, recorded: Value },
    Declined(String),
}

fn run(case: &Value) -> Verdict {
    let name = case["function"].as_str().unwrap_or_default();
    if case.get("tooLarge").is_some() || case.get("recorderError").is_some() {
        return Verdict::Declined(
            "the recording is incomplete (too large, or the recorder failed)".into(),
        );
    }
    if let Some(kinds) = case.get("inputNotData").or(case.get("outputNotData")) {
        let side = if case.get("inputNotData").is_some() {
            "input"
        } else {
            "output"
        };
        return Verdict::Declined(format!(
            "{side} not data: {}",
            kinds
                .as_array()
                .map(|k| k
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", "))
                .unwrap_or_default()
        ));
    }
    if !MAPPED.iter().any(|(n, _)| *n == name) {
        return Verdict::Declined("no Rust counterpart".into());
    }
    if case.get("stateful").is_some() {
        return Verdict::Declined("module state: the answer depends on earlier calls".into());
    }
    if case.get("writes").is_some() {
        return Verdict::Declined("writes files".into());
    }
    if case.get("reads").is_some() {
        return Verdict::Declined("reads the disk".into());
    }
    let input: Vec<Value> = case["input"].as_array().cloned().unwrap_or_default();
    let recorded = match case.get("threw") {
        Some(t) => json!({ "threw": { "name": plain(t)["name"], "message": plain(t)["message"] } }),
        None => json!({ "value": case.get("output").map(plain).unwrap_or(Value::Null) }),
    };
    match call(name, &input) {
        Ok(native) => Verdict::Judged { native, recorded },
        Err(why) => Verdict::Declined(why),
    }
}

#[test]
fn function_cases() {
    let started = Instant::now();
    let dir = cases_dir();
    let root = eess_root();
    let known: Map<String, Value> = fs::read_to_string(dir.join("known-differences.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["cases"].as_object().cloned())
        .unwrap_or_default();
    let mut known_used = known::KnownUse::new(
        "known-differences.json `cases`",
        known.keys().cloned(),
        &dir,
        &["cases"],
    );
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    files.retain(|p| {
        p.extension().is_some_and(|e| e == "json")
            && p.file_name()
                .is_some_and(|n| n != "known-differences.json" && n != "decided.json")
    });
    files.sort();
    assert!(!files.is_empty(), "no cases under {}", dir.display());
    let mut rows = Vec::new();
    let mut per: BTreeMap<String, [usize; 4]> = BTreeMap::new(); // judged, identical, differing, declined
    let mut unexplained = Vec::new();
    for file in &files {
        let doc: Value = serde_json::from_str(
            &fs::read_to_string(file)
                .expect("case file")
                .replace(TOKEN, &root),
        )
        .expect("case json");
        for case in doc["cases"].as_array().into_iter().flatten() {
            let name = case["function"].as_str().unwrap_or_default().to_string();
            let key = case["key"].as_str().unwrap_or_default().to_string();
            let tally = per.entry(name.clone()).or_default();
            let (status, detail) = match run(case) {
                Verdict::Declined(why) => {
                    known_used.saw(&key, Err(&why[..]), &|| Value::Null);
                    tally[3] += 1;
                    ("declined", json!(why))
                }
                Verdict::Judged { native, recorded } => {
                    tally[0] += 1;
                    let (a, b) = (canon(&native), canon(&recorded));
                    if a == b {
                        tally[1] += 1;
                        known_used.saw(&key, Ok(false), &|| Value::Null);
                        ("identical", Value::Null)
                    } else {
                        tally[2] += 1;
                        known_used.saw(&key, Ok(true), &|| a.clone());
                        if !known.contains_key(&key) && !known_used.is_decided(&key) {
                            unexplained.push(format!("{name} {key}"));
                        }
                        (
                            "different",
                            json!({ "native": a, "recorded": b, "known": known.get(&key) }),
                        )
                    }
                }
            };
            rows.push(json!({ "function": name, "key": key, "status": status, "detail": detail, "test": case["tests"][0] }));
        }
    }
    let seconds = started.elapsed().as_secs_f64();
    println!("{} pure-function cases", PACKAGE);
    println!(
        "{:<32} {:>6} {:>6} {:>9} {:>9} {:>9}  rust",
        "function", "cases", "judged", "identical", "differing", "declined"
    );
    for (name, [j, i, d, x]) in &per {
        let rust = MAPPED
            .iter()
            .find(|(n, _)| n == name)
            .map_or("none", |(_, r)| r);
        println!(
            "{name:<32} {:>6} {j:>6} {i:>9} {d:>9} {x:>9}  {rust}",
            j + x
        );
    }
    let total = |k: usize| per.values().map(|t| t[k]).sum::<usize>();
    println!(
        "cases {}; judged {}; identical {}; differing {} (unexplained {}); declined {}; {seconds:.2} s",
        rows.len(),
        total(0),
        total(1),
        total(2),
        unexplained.len(),
        total(3)
    );
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    for r in rows.iter().filter(|r| r["status"] == "declined") {
        *reasons
            .entry(
                r["detail"]
                    .as_str()
                    .unwrap_or_default()
                    .split(':')
                    .next()
                    .unwrap_or_default()
                    .to_string(),
            )
            .or_default() += 1;
    }
    println!("declined by reason: {reasons:?}");
    if let Ok(out) = std::env::var("CONFORMANCE_REPORT") {
        fs::write(
            out,
            serde_json::to_string_pretty(&json!({ "seconds": seconds, "rows": rows })).unwrap(),
        )
        .expect("report");
    }
    assert!(
        unexplained.is_empty(),
        "{} judged cases differ and are not in known-differences.json: {:?}",
        unexplained.len(),
        &unexplained[..unexplained.len().min(20)]
    );
    known_used.check(true);
}

/// The recorded value with langium's own members left out: `$cstNode` (where a node sits in the
/// text), which no native tree carries.
fn without_cst(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(without_cst).collect()),
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(k, _)| *k != "$cstNode")
                .map(|(k, x)| (k.clone(), without_cst(x)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// A data answer of the seam (`{"ok": true, "ast" | "value"}` or `{"ok": false, "errors"}`) in a
/// recorded case's shape: the value, or the parse error eess throws.
fn answered(a: Value) -> Value {
    if a["ok"] == true {
        json!({ "value": a.get("ast").or(a.get("value")).cloned().unwrap_or(Value::Null) })
    } else {
        let errors: Vec<String> = a["errors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| e.as_str().map(str::to_string))
            .collect();
        parse_error(&errors)
    }
}

/// What the seam answers for the same call (finding 4591: the parser's value and what the
/// package's readers return, as data, `eess_mermaid_native::plan`), in a recorded case's shape;
/// `None` for a function the seam does not answer as data.
fn seam(name: &str, input: &[Value]) -> Result<Option<Value>, String> {
    use eess_mermaid_native::plan::{parse_answer, read_answer};
    Ok(Some(match name {
        "parseClassDiagram" => answered(parse_answer("class", &text_arg(input, 0)?)),
        "parseErDiagram" => answered(parse_answer("er", &text_arg(input, 0)?)),
        "parseDirectives" => answered(read_answer(
            "directives",
            made_text(input, "parseClassDiagram")?,
        )),
        "validateReferences" => answered(read_answer(
            "references",
            made_text(input, "parseClassDiagram")?,
        )),
        "collectEntities" => answered(read_answer("entities", made_text(input, "parseErDiagram")?)),
        "collectErRelationships" => answered(read_answer(
            "erRelationships",
            made_text(input, "parseErDiagram")?,
        )),
        _ => return Ok(None),
    }))
}

/// `collectRelationships(project)` over the tree a recorded `parseClassDiagram` returned, by its
/// definition (`models/arch-class.ts`): each relationship's two ends by their text, its arrow and
/// its label.
fn relationships_of(ast: &Value) -> Value {
    Value::Array(
        ast["relationships"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| json!({ "source": r["lhs"]["$refText"], "target": r["rhs"]["$refText"], "arrow": r["arrow"], "label": r["label"] }))
            .collect(),
    )
}

/// The seam's data answers judged on the same recorded calls as the functions: the parser's value
/// (`{"op": "parse"}`) and each reader's (`{"op": "read"}`), which the host's glue hands the
/// package's callers in place of eess's own objects; and the relationships the seam reads of every
/// class diagram eess parsed, against `collectRelationships`' reading of eess's tree. A case
/// `known-differences.json` lists (by its key) differs by its listed cause and is counted
/// apart; a case `decided.json` pins (finding 6127; 6075: the parse error eess-mermaid names
/// otherwise than stock) must answer what `function_cases` pinned for it.
#[test]
fn the_seams_data_answers_are_the_recorded_values() {
    let dir = cases_dir();
    let root = eess_root();
    let known: Map<String, Value> = fs::read_to_string(dir.join("known-differences.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["cases"].as_object().cloned())
        .unwrap_or_default();
    let decided: Map<String, Value> = fs::read_to_string(dir.join("decided.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["cases"].as_object().cloned())
        .unwrap_or_default();
    let mut listed = 0usize;
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    files.retain(|p| {
        p.extension().is_some_and(|e| e == "json")
            && p.file_name()
                .is_some_and(|n| n != "known-differences.json" && n != "decided.json")
    });
    files.sort();
    let mut per: BTreeMap<String, [usize; 2]> = BTreeMap::new(); // judged, differing
    let mut differing = Vec::new();
    for file in &files {
        let doc: Value = serde_json::from_str(
            &fs::read_to_string(file)
                .expect("case file")
                .replace(TOKEN, &root),
        )
        .expect("case json");
        for case in doc["cases"].as_array().into_iter().flatten() {
            let Verdict::Judged { recorded, .. } = run(case) else {
                continue;
            };
            let name = case["function"].as_str().unwrap_or_default();
            let input: Vec<Value> = case["input"].as_array().cloned().unwrap_or_default();
            let Some(native) = seam(name, &input).expect("a judged case's input") else {
                continue;
            };
            let recorded = without_cst(&recorded);
            let is_known = known.contains_key(case["key"].as_str().unwrap_or_default());
            let pinned = decided.get(case["key"].as_str().unwrap_or_default());
            let mut judge = |what: String, native: &Value, recorded: &Value| {
                let tally = per.entry(what.clone()).or_default();
                tally[0] += 1;
                let as_decided = pinned.is_some_and(|p| canon(native) == p["answer"]);
                if canon(native) != canon(recorded) && (is_known || as_decided) {
                    listed += 1;
                } else if canon(native) != canon(recorded) {
                    tally[1] += 1;
                    differing.push(format!(
                        "{what} {}: native {native}, recorded {recorded}",
                        case["key"]
                    ));
                }
            };
            judge(name.to_string(), &native, &recorded);
            let text = text_arg(&input, 0).unwrap_or_default();
            let read = |what: &str| answered(eess_mermaid_native::plan::read_answer(what, &text));
            match (name, recorded.get("value")) {
                ("parseClassDiagram", Some(ast)) => judge(
                    "relationships".to_string(),
                    &read("relationships"),
                    &json!({ "value": relationships_of(ast) }),
                ),
                // A reader of a diagram that does not parse throws what the parse threw.
                ("parseClassDiagram", None) => judge(
                    "relationships of a diagram that does not parse".to_string(),
                    &read("relationships"),
                    &recorded,
                ),
                ("parseErDiagram", None) => judge(
                    "entities of a diagram that does not parse".to_string(),
                    &read("entities"),
                    &recorded,
                ),
                _ => {}
            }
        }
    }
    println!(
        "{PACKAGE} data answers of the seam: {per:?} (judged, differing); {listed} differing as known-differences.json lists or decided.json pins"
    );
    for what in [
        "parseClassDiagram",
        "parseErDiagram",
        "parseDirectives",
        "validateReferences",
        "collectEntities",
        "collectErRelationships",
        "relationships",
        "relationships of a diagram that does not parse",
        "entities of a diagram that does not parse",
    ] {
        assert!(per.contains_key(what), "no recorded case judged {what}");
    }
    assert!(
        differing.is_empty(),
        "{} differ: {:?}",
        differing.len(),
        &differing[..differing.len().min(5)]
    );
}
