//! The eess-crossvalidate pure-function cases (`native/conformance/cases/functions/eess-crossvalidate/`, schema
//! `eess-function-cases/1`): every call a test of the package's `pure function (dialect)` seam made
//! to one of its exported functions, as `{ function, input, output | threw }`, replayed against the
//! Rust function of the same contract. A case is judged, or declined with a reason (no Rust
//! counterpart, an input that is not data, module state, the disk). A judged case that differs fails
//! the test unless `known-differences.json` names it with its cause. Recorded answers are never edited.
//!
//!   cargo test -p eess-crossvalidate-native --test function_cases -- --nocapture
//!   FUNCTION_CASES=<dir>, EESS_ROOT=<clone>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON).

const PACKAGE: &str = "eess-crossvalidate";

/// The functions with a Rust counterpart, by eess-crossvalidate's JavaScript name.
const MAPPED: &[(&str, &str)] = &[
    ("itTitleOf", "it_title::it_title_of"),
    ("itOrTestTitleOf", "it_title::it_or_test_title_of"),
    ("citedItTitles", "it_title::cited_it_titles"),
    ("adrCitationStats", "md_ts::stats"),
    (
        "embeddedDiagramStats",
        "mermaid_bind::embedded_diagram_stats",
    ),
    (
        "embeddedDiagramsMatchCode",
        "mermaid_bind::embedded_diagrams_match_code",
    ),
    ("scenarioCitationStats", "md_gherkin::stats"),
    (
        "scenarioCitationsResolve",
        "md_gherkin::scenario_citations_resolve",
    ),
    ("tableErAgree", "mermaid_bind::table_er_agree"),
    ("tableErStats", "mermaid_bind::table_er_stats"),
];

/// Functions a test wrote that the native bindings stand in for, known by their exact text (a
/// function of any other text is not data and is declined): the `entity` reading of the
/// `# Entity: <name>` line, its whitespace removed, which `mermaid_bind::ErOptions` reads when
/// `entity` is absent (`entity_of`).
const KNOWN_FUNCTIONS: &[(&str, &str)] = &[(
    "(doc) => {\n\tconst m = /^# Entity: (.+)$/m.exec(doc.text);\n\treturn m?.[1] === undefined ? undefined : m[1].replace(/\\s+/g, \"\");\n}",
    "entityFromH1",
)];
fn known_function(v: &Value) -> Option<&'static str> {
    let source = v
        .get("$notData")
        .filter(|k| *k == "function")
        .and(v.get("source"))?
        .as_str()?;
    KNOWN_FUNCTIONS
        .iter()
        .find(|(text, _)| *text == source)
        .map(|(_, name)| *name)
}
/// Every function in the input is one of `KNOWN_FUNCTIONS`.
fn only_known_functions(v: &Value) -> bool {
    match v {
        Value::Array(a) => a.iter().all(only_known_functions),
        Value::Object(o) if o.get("$notData").is_some() => known_function(v).is_some(),
        Value::Object(o) => o.values().all(only_known_functions),
        _ => true,
    }
}

mod binding_support;
#[path = "../../eess-gherkin-native/tests/rule_support/mod.rs"]
#[expect(
    dead_code,
    reason = "this runner takes the staging and the comparison from rule_support, not its case loop"
)]
mod rule_support;

/// The bindings over inputs eess made (a corpus, a feature set, a project), judged by
/// `binding_support` as `rule_cases.rs` judges them: the tracer writes such an input as the call
/// that made it (`{ $made: { function, input, trees } }`, trace/setup.mjs), and the comparison is of
/// the value returned or the error thrown as recorded (the receipt with its evidence, the error with
/// its violations) and of stdout and stderr (absent: nothing written).
const BOUND: &[&str] = &[
    "tableErAgree",
    "tableErStats",
    "adrCitationStats",
    "embeddedDiagramStats",
    "embeddedDiagramsMatchCode",
    "scenarioCitationStats",
    "scenarioCitationsResolve",
];

/// The tracer's tagged JSON as the bindings' readers take it: a made input as its chain, a pattern
/// as `{ regex, flags }`, an absent value left out; the temporary folders a made input carried.
fn as_plan(v: &Value, trees: &mut Vec<Value>) -> Value {
    match v {
        Value::Array(a) => Value::Array(a.iter().map(|x| as_plan(x, trees)).collect()),
        Value::Object(o) => {
            if let Some(made) = o.get("$made") {
                trees.extend(made["trees"].as_array().into_iter().flatten().cloned());
                let args = made["input"]
                    .as_array()
                    .map(|a| a.iter().map(|x| as_plan(x, trees)).collect::<Vec<_>>())
                    .unwrap_or_default();
                return json!({ "chain": [{ "name": made["function"], "args": args }] });
            }
            if let Some(name) = known_function(v) {
                return json!({ "$known": name });
            }
            if let Some(source) = o.get("$regex") {
                return json!({ "regex": source, "flags": o["flags"] });
            }
            if o.contains_key("$undefined") {
                return Value::Null;
            }
            Value::Object(
                o.iter()
                    .filter(|(_, x)| !x.as_object().is_some_and(|m| m.contains_key("$undefined")))
                    .map(|(k, x)| (k.clone(), as_plan(x, trees)))
                    .collect(),
            )
        }
        other => other.clone(),
    }
}

/// A bound function's case: the native answer and the recorded one, both as `rule_support` compares them.
fn bound(case: &Value, name: &str) -> Verdict {
    let mut trees = Vec::new();
    let input: Vec<Value> = case["input"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| as_plan(x, &mut trees))
        .collect();
    let scratch = rule_support::stage_root::temp_dir()
        .join(format!("eess-function-cases-{}", std::process::id()));
    let (prefix, tmp) = if trees.is_empty() {
        (String::new(), Vec::new())
    } else {
        match rule_support::stage_trees(&trees, &scratch) {
            Ok(dirs) => (scratch.display().to_string(), dirs),
            Err(why) => {
                let _ = fs::remove_dir_all(&scratch);
                return Verdict::Declined(format!(
                    "the case's temporary folder could not be staged: {why}"
                ));
            }
        }
    };
    let ctx = rule_support::Ctx {
        eess: eess_root(),
        prefix,
        tmp,
    };
    let cwd = ctx.here(case["cwd"].as_str().unwrap_or("/"));
    let answer = if std::env::set_current_dir(&cwd).is_ok() {
        binding_support::judge_call(name, &input, &ctx)
    } else {
        Err("the case's working directory does not exist here".to_string())
    };
    let _ = std::env::set_current_dir("/");
    let _ = fs::remove_dir_all(&scratch);
    match answer {
        Err(why) => Verdict::Declined(why),
        Ok(native) => Verdict::Judged {
            native: json!({
                "answer": rule_support::canon(&ctx.back_value(&native.answer)),
                "stdout": ctx.back(&native.stdout),
                "stderr": ctx.back(&native.stderr),
            }),
            // (This runner read the case with the clone's token replaced: said again as recorded.)
            recorded: json!({
                "answer": rule_support::canon(&ctx.back_value(&match case.get("threw") {
                    Some(t) => json!({ "threw": t }),
                    None => json!({ "returned": case["output"] }),
                })),
                "stdout": ctx.back(case["stdout"].as_str().unwrap_or_default()),
                "stderr": ctx.back(case["stderr"].as_str().unwrap_or_default()),
            }),
        },
    }
}

fn call(name: &str, input: &[Value]) -> Result<Value, String> {
    use eess_crossvalidate_native::it_title;
    match name {
        "itTitleOf" => Ok(json!({ "value": it_title::it_title_of(&text_arg(input, 0)?) })),
        "itOrTestTitleOf" => {
            Ok(json!({ "value": it_title::it_or_test_title_of(&text_arg(input, 0)?) }))
        }
        "citedItTitles" => Ok(json!({ "value": it_title::cited_it_titles(&text_arg(input, 0)?) })),
        _ => Err("no Rust counterpart".into()),
    }
}

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Map, Value, json};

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
    // A bound binding handed only functions this runner knows by their text is judged.
    let known_only = BOUND.contains(&name)
        && case.get("outputNotData").is_none()
        && case["inputNotData"] == json!(["function"])
        && only_known_functions(&case["input"]);
    if let Some(kinds) = case
        .get("inputNotData")
        .or(case.get("outputNotData"))
        .filter(|_| !known_only)
    {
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
    if case
        .get("env")
        .and_then(|e| e.get("FORCE_COLOR").or(e.get("NO_COLOR")))
        .is_some()
    {
        return Verdict::Declined("the recording ran with colour set by its environment".into());
    }
    if BOUND.contains(&name) {
        // What such a binding reads is the eess clone's files and the folders its inputs carried.
        return bound(case, name);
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
    let mut known_used = rule_support::known::KnownUse::new(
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
