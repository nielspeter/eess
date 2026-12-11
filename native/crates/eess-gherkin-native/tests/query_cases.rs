//! The questions the eess-gherkin tests ask without running a rule, replayed natively
//! (`native/conformance/cases/queries/eess-gherkin/`, schema `eess-query-cases/1`, recorded by
//! `proto/conformance/record/md-query-setup.mjs`): `scenarios(set)…select({ label, identify })` (the
//! scenarios every predicate admits, `ScenarioRule::selected`) and a feature set's `features()`
//! (`load::features`). Elements are compared as data, every field eess-gherkin's `GherkinScenario` and
//! `GherkinFeature` hold; `identify` is the test's own function handed back (`{ $echo }`). A case
//! is judged, or declined with a reason; a judged case that differs fails the test unless
//! `known-differences.json` names it. Recorded answers are never edited.
//!
//!   cargo test -p eess-gherkin-native --test query_cases -- --nocapture
//!   QUERY_CASES=<dir>, EESS_ROOT=<clone>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON)
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use eess_gherkin_native::builder::{ScenarioRule, Step};
use eess_gherkin_native::load::{self, Feature, FeatureSet, Scenario};
use serde_json::{Map, Value, json};

#[path = "../../../conformance/replay/known.rs"]
mod known;

const TOKEN: &str = "<EESS>";

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn scenario_json(s: &Scenario) -> Value {
    json!({
        "title": s.title, "keyword": s.keyword, "feature": s.feature, "file": s.file,
        "relPath": s.rel_path, "line": s.line, "tags": s.tags,
    })
}

fn feature_json(f: &Feature) -> Value {
    json!({
        "title": f.title, "file": f.file, "relPath": f.rel_path, "line": f.line, "tags": f.tags,
        "scenarios": f.scenarios.iter().map(scenario_json).collect::<Vec<_>>(),
    })
}

/// `features({ cwd, roots })` as the plan writes it, loaded natively.
fn feature_set(step: &Value, eess: &str) -> Result<FeatureSet, String> {
    if step["name"] != "features" {
        return Err(format!("a feature set made by `{}`", step["name"]));
    }
    let o = step["args"][0]
        .as_object()
        .ok_or("features() without options")?;
    if let Some(k) = o.keys().find(|k| !["cwd", "roots"].contains(&k.as_str())) {
        return Err(format!("the features() option `{k}`"));
    }
    let cwd = o
        .get("cwd")
        .and_then(Value::as_str)
        .ok_or("features() without cwd")?
        .replace(TOKEN, eess);
    let roots: Vec<String> = o
        .get("roots")
        .and_then(Value::as_array)
        .ok_or("features() without roots")?
        .iter()
        .map(|r| {
            r.as_str()
                .map(str::to_string)
                .ok_or("a root that is not text")
        })
        .collect::<Result<_, _>>()?;
    load::features(&roots, &cwd, &eess_kernel::Invocation::of_process().cwd)
        .map_err(|e| format!("the feature set does not load: {e}"))
}

/// The native answer as `{ output }`, or why the case is declined.
fn answer(case: &Value, eess: &str) -> Result<Value, String> {
    let chain = case["plan"]["chain"]
        .as_array()
        .filter(|c| !c.is_empty())
        .ok_or("the receiver's making was not recorded")?;
    match case["function"].as_str().unwrap_or("") {
        "features" => {
            let [step] = chain.as_slice() else {
                return Err("features() on something other than a features() set".into());
            };
            let set = feature_set(step, eess)?;
            Ok(Value::Array(
                set.features.iter().map(feature_json).collect(),
            ))
        }
        "select" => {
            if chain[0]["name"] != "scenarios" {
                return Err(format!("select() over `{}`", chain[0]["name"]));
            }
            let set_steps = chain[0]["args"][0]["chain"]
                .as_array()
                .filter(|c| c.len() == 1)
                .ok_or("scenarios() over a set that is not one features() call")?;
            let set = feature_set(&set_steps[0], eess)?;
            let mut rule = ScenarioRule::default();
            for step in &chain[1..] {
                let arg = || step["args"][0].as_str().map(str::to_string);
                rule.steps.push(match step["name"].as_str().unwrap_or("") {
                    "that" => continue,
                    "should" => Step::Should,
                    "haveTag" => Step::HaveTag(arg().ok_or("haveTag() without text")?),
                    "resideInFeatureFile" => Step::reside_in_feature_file(
                        arg().ok_or("resideInFeatureFile() without text")?,
                    )?,
                    "haveUniqueTitles" => Step::HaveUniqueTitles,
                    other => return Err(format!("the step `{other}()` is not read natively")),
                });
            }
            let label = case["args"][0]["data"]["label"].clone();
            let mut out = Map::new();
            out.insert(
                "elements".into(),
                Value::Array(
                    rule.selected(&set)
                        .map_err(|_| "a hand-written predicate, with no host".to_string())?
                        .into_iter()
                        .map(scenario_json)
                        .collect(),
                ),
            );
            out.insert("label".into(), label);
            out.insert("identify".into(), json!({ "$echo": "function" }));
            if set.features.is_empty() {
                out.insert("sourceEmpty".into(), json!(true));
            }
            Ok(Value::Object(out))
        }
        other => Err(format!("the query `{other}` has no native counterpart")),
    }
}

fn tokenized(v: &Value, eess: &str) -> Value {
    match v {
        Value::String(s) => Value::String(s.replace(eess, TOKEN)),
        Value::Array(a) => Value::Array(a.iter().map(|x| tokenized(x, eess)).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| (k.clone(), tokenized(x, eess)))
                .collect(),
        ),
        other => other.clone(),
    }
}

#[test]
fn query_cases() {
    let started = Instant::now();
    let dir = std::env::var("QUERY_CASES")
        .map(PathBuf::from)
        .unwrap_or_else(|_| here().join("../../conformance/cases/queries/eess-gherkin"));
    let eess = std::env::var("EESS_ROOT").unwrap_or_else(|_| {
        fs::canonicalize(here().join("../../../native/eess-stock"))
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    });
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
        let stem = file.file_stem().unwrap().to_string_lossy().to_string();
        let doc: Value =
            serde_json::from_str(&fs::read_to_string(file).expect("case file")).expect("case json");
        for case in doc["cases"].as_array().into_iter().flatten() {
            let name = case["function"].as_str().unwrap_or_default().to_string();
            let key = case["key"].as_str().unwrap_or_default().to_string();
            let id = format!("{stem}#{key}");
            let tally = per.entry(name.clone()).or_default();
            let recorded = match case.get("threw") {
                Some(t) => json!({ "threw": t }),
                None => json!({ "output": case["output"] }),
            };
            let (status, detail) = match answer(case, &eess) {
                Err(why) => {
                    tally[3] += 1;
                    ("declined", json!(why))
                }
                Ok(native) => {
                    tally[0] += 1;
                    let native = json!({ "output": tokenized(&native, &eess) });
                    if native == recorded {
                        tally[1] += 1;
                        ("identical", Value::Null)
                    } else {
                        tally[2] += 1;
                        if !known.contains_key(&id) && !known_used.is_decided(&id) {
                            unexplained.push(id.clone());
                        }
                        (
                            "different",
                            json!({ "native": native, "recorded": recorded, "known": known.get(&id) }),
                        )
                    }
                }
            };
            known_used.saw(
                &id,
                match status {
                    "identical" => Ok(false),
                    "different" => Ok(true),
                    _ => Err(detail.as_str().unwrap_or(status)),
                },
                &|| detail["native"].clone(),
            );
            rows.push(json!({ "function": name, "key": key, "file": stem, "status": status, "detail": detail, "test": case["tests"][0] }));
        }
    }
    let seconds = started.elapsed().as_secs_f64();
    println!("eess-gherkin builder-query cases");
    println!(
        "{:<16} {:>6} {:>6} {:>9} {:>9} {:>9}",
        "query", "cases", "judged", "identical", "differing", "declined"
    );
    for (name, [j, i, d, x]) in &per {
        println!("{name:<16} {:>6} {j:>6} {i:>9} {d:>9} {x:>9}", j + x);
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
        println!("{} {}#{} {}", r["status"], r["file"], r["key"], r["detail"]);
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
