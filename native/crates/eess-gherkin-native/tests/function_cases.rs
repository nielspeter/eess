//! The eess-gherkin pure-function cases (`native/conformance/cases/functions/eess-gherkin/`, schema
//! `eess-function-cases/1`): every call a test made to `features({ roots, cwd })`, with what it read
//! of the disk (`reads`: each folder's listing, each entry's kind, each file's text) and what it
//! returned. The answer holds two closures over what was loaded; the recorder called each once
//! (`{ $called: [], returns }`, trace/setup.mjs `READ_THROUGH`), so what they hand out is data.
//! Each case is replayed on a folder staged from its reads alone, against `load::features`, and the
//! root, `features()` and `scenarios()` are compared (paths said of the staged folder are said of
//! the recorded one). A judged case that differs fails the test unless `known-differences.json`
//! names it with its cause. Recorded answers are never edited.
//!
//!   cargo test -p eess-gherkin-native --test function_cases -- --nocapture
//!   FUNCTION_CASES=<dir>, EESS_ROOT=<clone>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use eess_gherkin_native::load;
use serde_json::{Map, Value, json};

#[path = "../../../conformance/replay/known.rs"]
mod known;
#[path = "../../../conformance/replay/stage_root.rs"]
mod stage_root;

const PACKAGE: &str = "eess-gherkin";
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

/// Key order, and absent against `null` or `false`, are not differences (as the other dialects' runners).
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
        other => other.clone(),
    }
}

/// Every string in `v` with `from` written as `to`.
fn said_of(v: &Value, from: &str, to: &str) -> Value {
    match v {
        Value::String(s) => Value::String(s.replace(from, to)),
        Value::Array(a) => Value::Array(a.iter().map(|x| said_of(x, from, to)).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| (k.clone(), said_of(x, from, to)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn scenario_json(s: &load::Scenario) -> Value {
    json!({ "title": s.title, "keyword": s.keyword, "feature": s.feature, "file": s.file, "relPath": s.rel_path, "line": s.line, "tags": s.tags })
}
fn feature_json(f: &load::Feature) -> Value {
    json!({ "title": f.title, "file": f.file, "relPath": f.rel_path, "line": f.line, "tags": f.tags, "scenarios": f.scenarios.iter().map(scenario_json).collect::<Vec<_>>() })
}

/// The folder the call read, staged under `at` from its reads: listed folders, entries by kind, texts.
fn stage(reads: &[Value], cwd: &str, at: &Path) -> Result<(), String> {
    let inside = |p: &str| -> Result<PathBuf, String> {
        let rel = p
            .strip_prefix(cwd)
            .ok_or_else(|| format!("a read outside the folder: {p}"))?;
        Ok(at.join(rel.trim_start_matches('/')))
    };
    fs::create_dir_all(at).map_err(|e| e.to_string())?;
    for r in reads {
        let path = r["path"].as_str().ok_or("a read without a path")?;
        match r["op"].as_str() {
            Some("readdirSync") => fs::create_dir_all(inside(path)?).map_err(|e| e.to_string())?,
            Some("statSync") if r["stat"]["dir"] == true => {
                fs::create_dir_all(inside(path)?).map_err(|e| e.to_string())?
            }
            Some("statSync") => {
                let target = inside(path)?;
                if !target.exists() {
                    fs::write(&target, "").map_err(|e| e.to_string())?;
                }
            }
            Some("readFileSync") => {
                let text = r["text"].as_str().ok_or("a file read without its text")?;
                fs::write(inside(path)?, text).map_err(|e| e.to_string())?;
            }
            other => return Err(format!("a read this runner does not stage: {other:?}")),
        }
    }
    Ok(())
}

enum Verdict {
    Judged { native: Value, recorded: Value },
    Declined(String),
}

fn run(case: &Value, scratch: &Path) -> Verdict {
    if case["function"] != "features" {
        return Verdict::Declined("no Rust counterpart".into());
    }
    if case.get("tooLarge").is_some() || case.get("recorderError").is_some() {
        return Verdict::Declined(
            "the recording is incomplete (too large, or the recorder failed)".into(),
        );
    }
    if let Some(kinds) = case.get("inputNotData").or(case.get("outputNotData")) {
        return Verdict::Declined(format!("not data: {kinds}"));
    }
    if case.get("threw").is_some() || case.get("writes").is_some() {
        return Verdict::Declined("a call that threw or wrote".into());
    }
    let options = &case["input"][0];
    let Some(cwd) = options["cwd"].as_str() else {
        return Verdict::Declined("no cwd: the call read the process's own folder".into());
    };
    let Some(roots) = options["roots"].as_array().map(|r| {
        r.iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect::<Vec<_>>()
    }) else {
        return Verdict::Declined("roots is not a list".into());
    };
    let output = &case["output"];
    let (Some(features), Some(scenarios)) = (
        output["features"].get("returns"),
        output["scenarios"].get("returns"),
    ) else {
        return Verdict::Declined("the answer's closures were not called when recorded".into());
    };
    let recorded = json!({ "root": output["root"], "features": features, "scenarios": scenarios });
    let reads = case["reads"].as_array().cloned().unwrap_or_default();
    let at = scratch.join(case["key"].as_str().unwrap_or("case"));
    if let Err(why) = stage(&reads, cwd, &at) {
        return Verdict::Declined(format!("the reads do not stage: {why}"));
    }
    let staged = at.display().to_string();
    let native = match load::features(&roots, &staged, &eess_kernel::Invocation::of_process().cwd) {
        Ok(set) => json!({
            "root": set.root,
            "features": set.features.iter().map(feature_json).collect::<Vec<_>>(),
            "scenarios": set.scenarios().into_iter().map(scenario_json).collect::<Vec<_>>(),
        }),
        Err(e) => json!({ "threw": e.to_string() }),
    };
    let _ = fs::remove_dir_all(&at);
    Verdict::Judged {
        native: said_of(&native, &staged, cwd),
        recorded,
    }
}

#[test]
fn function_cases() {
    let started = Instant::now();
    let dir = cases_dir();
    let root = eess_root();
    let scratch =
        stage_root::temp_dir().join(format!("eess-gherkin-functions-{}", std::process::id()));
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
    let (mut judged, mut identical, mut declined) = (0usize, 0usize, 0usize);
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
            let (status, detail) = match run(case, &scratch) {
                Verdict::Declined(why) => {
                    known_used.saw(&key, Err(&why[..]), &|| Value::Null);
                    declined += 1;
                    ("declined", json!(why))
                }
                Verdict::Judged { native, recorded } => {
                    judged += 1;
                    let (a, b) = (canon(&native), canon(&recorded));
                    if a == b {
                        identical += 1;
                        known_used.saw(&key, Ok(false), &|| Value::Null);
                        ("identical", Value::Null)
                    } else {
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
    let _ = fs::remove_dir_all(&scratch);
    let seconds = started.elapsed().as_secs_f64();
    println!(
        "{PACKAGE} pure-function cases: {} cases; judged {judged}; identical {identical}; differing {} (unexplained {}); declined {declined}; {seconds:.2} s",
        rows.len(),
        judged - identical,
        unexplained.len()
    );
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
