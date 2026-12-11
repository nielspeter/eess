//! The questions the kernel's own tests (`packages/core/tests`, seam `builder query`) ask a builder
//! without running it (`native/conformance/cases/queries/eess-core/`, schema `eess-query-cases/1`,
//! recorded by `proto/conformance/record/md-query-setup.mjs`): `.select()`, `.describeRule()`, a step
//! that throws, `collectViolations(rule)`, `generateBaseline(…)`.
//!
//! Every builder these tests ask is a `RuleBuilder` subclass the test itself writes (`ItemRules`,
//! `WidgetRules`): its elements (`getElements`) and its conditions (`satisfy({ evaluate })`) are
//! JavaScript the test wrote, which no engine but Node runs. So no case has a native counterpart, and
//! each is declined with that reason, by name; none is judged. A case whose builder a native dialect
//! makes would be judged here; there is none yet. Recorded answers are never edited.
//!
//!   cargo test -p eess-kernel-native --test query_cases -- --nocapture
//!   QUERY_CASES=<dir>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON)
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Value, json};

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The builder classes made where the recorder does not reach, anywhere in a value.
fn unrecorded(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Array(a) => a.iter().for_each(|x| unrecorded(x, out)),
        Value::Object(o) => {
            if o.get("name").and_then(Value::as_str) == Some("(built outside the recorder)")
                && let Some(class) = o.get("opaque").and_then(Value::as_str)
                && !out.iter().any(|c| c == class)
            {
                out.push(class.to_string());
            }
            o.values().for_each(|x| unrecorded(x, out));
        }
        _ => {}
    }
}

/// Why a case has no native answer.
fn declined(case: &Value) -> String {
    let mut classes: Vec<String> = case["unrecorded"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c.as_str().map(str::to_string))
        .collect();
    unrecorded(&case["plan"], &mut classes);
    if classes.is_empty() {
        return format!(
            "the query `{}` has no native counterpart",
            case["function"].as_str().unwrap_or("")
        );
    }
    format!(
        "a hand-written function: the builder is a RuleBuilder subclass the test writes ({}), its elements and conditions JavaScript",
        classes.join(", ")
    )
}

#[test]
fn query_cases() {
    let started = Instant::now();
    let dir = std::env::var("QUERY_CASES")
        .map(PathBuf::from)
        .unwrap_or_else(|_| here().join("../../conformance/cases/queries/eess-core"));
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
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    for file in &files {
        let stem = file.file_stem().unwrap().to_string_lossy().to_string();
        let doc: Value =
            serde_json::from_str(&fs::read_to_string(file).expect("case file")).expect("case json");
        for case in doc["cases"].as_array().into_iter().flatten() {
            let why = declined(case);
            *reasons.entry(why.clone()).or_default() += 1;
            rows.push(json!({ "function": case["function"], "key": case["key"], "file": stem, "status": "declined", "detail": why, "test": case["tests"][0] }));
        }
    }
    let seconds = started.elapsed().as_secs_f64();
    println!(
        "eess-core builder-query cases {}; judged 0; declined {}; {seconds:.2} s",
        rows.len(),
        rows.len()
    );
    println!("declined by reason: {reasons:#?}");
    if let Ok(out) = std::env::var("CONFORMANCE_REPORT") {
        fs::write(
            out,
            serde_json::to_string_pretty(&json!({ "seconds": seconds, "rows": rows })).unwrap(),
        )
        .expect("report");
    }
}
