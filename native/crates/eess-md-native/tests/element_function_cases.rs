//! The eess-md element functions (`native/conformance/cases/element-functions/eess-md/`, schema
//! `eess-element-function-cases/1`, recorded by `proto/conformance/record/md-query-setup.mjs`): each
//! call a test of the `element function` seam made to a dialect function over a parsed document, with
//! the source text the document was parsed from, the other inputs, and eess-md's answer. Each function
//! is mapped to its native counterpart (below), which parses the source itself; a function with none,
//! or an input that is not data, is declined by name. A judged case that differs fails the test unless
//! `known-differences.json` names it with its cause. Recorded answers are never edited.
//!
//!   cargo test -p eess-md-native --test element_function_cases -- --nocapture
//!   ELEMENT_FUNCTION_CASES=<dir>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON)
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Map, Value, json};

#[path = "../../../conformance/replay/known.rs"]
mod known;

/// The functions with a native counterpart, by eess-md's name.
const MAPPED: &[(&str, &str)] = &[(
    "collectTaskItems",
    "queries::collect_task_items (tasks::collect over parse::tree of the source)",
)];

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The native answer, or why a case is declined.
fn call(name: &str, case: &Value) -> Result<Value, String> {
    if let Some(nd) = case.get("notData") {
        return Err(format!(
            "input not data: {}",
            nd.as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let args = case["args"].as_array().cloned().unwrap_or_default();
    match name {
        "collectTaskItems" => {
            let options = args.get(1).and_then(Value::as_object).ok_or("no options")?;
            let source = options
                .get("source")
                .and_then(Value::as_str)
                .ok_or("options without the source text")?;
            if options.keys().any(|k| k != "source" && k != "marks") {
                return Err("an option collectTaskItems' native counterpart does not read".into());
            }
            // The marks as the function reads them: the object's own keys (a `$class` tag names an
            // object whose prototype is not Object's; what it inherits is not read).
            let mut marks = Vec::new();
            if let Some(m) = options.get("marks").and_then(Value::as_object) {
                for (k, v) in m.iter().filter(|(k, _)| k.as_str() != "$class") {
                    let state = v.as_str().ok_or("a mark whose state is not text")?;
                    marks.push((k.clone(), state.to_string()));
                }
            }
            Ok(eess_md_native::queries::collect_task_items(source, &marks))
        }
        _ => Err("no native counterpart".into()),
    }
}

#[test]
fn element_function_cases() {
    let started = Instant::now();
    let dir = std::env::var("ELEMENT_FUNCTION_CASES")
        .map(PathBuf::from)
        .unwrap_or_else(|_| here().join("../../conformance/cases/element-functions/eess-md"));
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
    // judged, identical, differing, declined
    let mut per: BTreeMap<String, [usize; 4]> = BTreeMap::new();
    let mut unexplained = Vec::new();
    for file in &files {
        let doc: Value =
            serde_json::from_str(&fs::read_to_string(file).expect("case file")).expect("case json");
        for case in doc["cases"].as_array().into_iter().flatten() {
            let name = case["function"].as_str().unwrap_or_default().to_string();
            let key = case["key"].as_str().unwrap_or_default().to_string();
            let tally = per.entry(name.clone()).or_default();
            let recorded = match case.get("threw") {
                Some(t) => json!({ "threw": t }),
                None => json!({ "output": case["output"] }),
            };
            let (status, detail) = match call(&name, case) {
                Err(why) => {
                    tally[3] += 1;
                    ("declined", json!(why))
                }
                Ok(native) => {
                    tally[0] += 1;
                    let native = json!({ "output": native });
                    if native == recorded {
                        tally[1] += 1;
                        ("identical", Value::Null)
                    } else {
                        tally[2] += 1;
                        if !known.contains_key(&key) && !known_used.is_decided(&key) {
                            unexplained.push(format!("{name} {key}"));
                        }
                        (
                            "different",
                            json!({ "native": native, "recorded": recorded, "known": known.get(&key) }),
                        )
                    }
                }
            };
            known_used.saw(
                &key,
                match status {
                    "identical" => Ok(false),
                    "different" => Ok(true),
                    _ => Err(detail.as_str().unwrap_or(status)),
                },
                &|| detail["native"].clone(),
            );
            rows.push(json!({ "function": name, "key": key, "status": status, "detail": detail, "test": case["tests"][0] }));
        }
    }
    let seconds = started.elapsed().as_secs_f64();
    println!("eess-md element-function cases");
    println!(
        "{:<24} {:>6} {:>6} {:>9} {:>9} {:>9}  native",
        "function", "cases", "judged", "identical", "differing", "declined"
    );
    for (name, [j, i, d, x]) in &per {
        let native = MAPPED
            .iter()
            .find(|(n, _)| n == name)
            .map_or("none", |(_, r)| r);
        println!(
            "{name:<24} {:>6} {j:>6} {i:>9} {d:>9} {x:>9}  {native}",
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
    for r in rows.iter().filter(|r| r["status"] != "identical") {
        println!("{} {} {}", r["status"], r["key"], r["detail"]);
    }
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
        unexplained
    );
    known_used.check(true);
}
