//! eess-ts's presets, expanded natively and compared with eess-ts's own expansion
//! (`native/conformance/cases/presets/eess-ts/`, schema `eess-preset-expansions/1`, recorded by
//! `record/presets-setup.mjs`): every call of a preset eess-ts's tests made, with the rules and
//! configuration findings eess-ts built from its options, in order, and what the preset delivered.
//!
//! Two comparisons per case. `<preset>`: `presets::expand` against what eess-ts handed `deliver`,
//! rule for rule (each rule's whole chain, its metadata and severity included) and finding for
//! finding. `<preset>.delivered`: the expansion run (each rule judged by this engine over its
//! project, each finding as built) and delivered as the options say, against what the preset gave
//! back: the count of builders, the receipt, or the error it threw. A judged case that differs fails
//! the test unless `known-differences.json` names it.
//!
//!   cargo test -p eess-ts-native --test preset_cases -- --nocapture
//!   PRESET_CASES=<dir>, EESS_ROOT=<clone>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON).
#![expect(
    clippy::panic,
    reason = "an integration test: seam_support's staging stops the test on a file it cannot write"
)]

#[expect(dead_code, reason = "shared with the other seam runners")]
mod seam_support;
#[path = "../../../conformance/replay/stage_root.rs"]
mod stage_root;

use std::time::Instant;

use eess_ts_native::presets::{self, Built, Delivery};
use eess_ts_native::reader;
use seam_support::{Outcome, STAGED, TOKEN, Tally};
use serde_json::{Value, json};

/// The paths a case's project gives: `project(tsconfig)` or `workspace([tsconfigs])`.
fn configs_of(key: &Value) -> Result<(Vec<String>, bool), String> {
    let step = &key["chain"][0];
    let workspace = step["name"] == "workspace";
    let paths: Vec<String> = match &step["args"][0] {
        Value::String(s) => vec![s.clone()],
        Value::Array(list) => list
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        _ => return Err("a project with no tsconfig path".to_string()),
    };
    Ok((paths, workspace))
}

/// A receipt as the preset recorder writes one.
fn receipt_value(r: &eess_kernel::CollectResult) -> Value {
    let mut out = json!({
        "violations": r.violations,
        "examined": r.evidence.as_ref().map(|e| e.examined),
    });
    if let (Some(e), Some(map)) = (&r.evidence, out.as_object_mut()) {
        if e.source_empty {
            map.insert("sourceEmpty".to_string(), json!(true));
        }
        if e.declared_empty {
            map.insert("declaredEmpty".to_string(), json!(true));
        }
    }
    out
}

struct Prepared {
    plan: Value,
    /// Held so the staged copy lives until the comparison is made.
    _staged: Option<seam_support::Staged>,
    /// What a native path starts with that the recorded one does not.
    prefix: String,
    home: String,
}

fn prepare(
    case: &Value,
    projects: &Value,
    eess: &str,
    scratch: &std::path::Path,
) -> Result<Prepared, String> {
    let refs = case["projects"].as_array().cloned().unwrap_or_default();
    let carried: Vec<&Value> = refs.iter().filter(|p| p["kind"] == "files").collect();
    let call = json!({ "chain": [{ "name": case["preset"], "from": "@nielspeter/eess-ts/presets", "args": case["args"] }] });
    if carried.is_empty() {
        return Ok(Prepared {
            plan: seam_support::replace_in(&call, TOKEN, eess),
            _staged: None,
            prefix: String::new(),
            home: eess.to_string(),
        });
    }
    if carried.len() != refs.len() {
        return Err("a project on disk and a project carried by the case".to_string());
    }
    let key = case["key"].as_str().unwrap_or_default();
    let staged = seam_support::stage_carried(&carried, projects, scratch.join(key))
        .map_err(|e| format!("the case's project could not be staged: {e}"))?;
    let plan = seam_support::stage_plan(
        &seam_support::replace_in(&call, TOKEN, STAGED),
        &staged.prefix,
        &staged.roots,
    );
    let prefix = staged.prefix.clone();
    Ok(Prepared {
        plan,
        _staged: Some(staged),
        prefix,
        home: STAGED.to_string(),
    })
}

/// A native value as the recorder would have written it: the staging prefix gone, the clone `<EESS>`.
fn as_recorded(value: &Value, p: &Prepared) -> Value {
    let unstaged = if p.prefix.is_empty() {
        value.clone()
    } else {
        seam_support::replace_in(value, &p.prefix, "")
    };
    seam_support::replace_in(&unstaged, &p.home, TOKEN)
}

fn judge(
    case: &Value,
    projects: &Value,
    eess: &str,
    scratch: &std::path::Path,
) -> (Outcome, Outcome) {
    let both = |reason: String| (Outcome::declined(reason.clone()), Outcome::declined(reason));
    if let Some(what) = case["notData"].as_array() {
        let what: Vec<&str> = what.iter().filter_map(Value::as_str).collect();
        return both(format!("input not data: {}", what.join(", ")));
    }
    if case.get("builtNotData").is_some() || case["built"].is_null() {
        return both("eess-ts's expansion was not recorded as data".to_string());
    }
    let prepared = match prepare(case, projects, eess, scratch) {
        Ok(p) => p,
        Err(e) => return both(e),
    };
    let call = match presets::call_of(&prepared.plan) {
        Some(Ok(call)) => call,
        Some(Err(e)) => return both(e),
        None => return both("not a preset's call".to_string()),
    };
    let loaded = if presets::needs_project(&call) {
        let loaded = configs_of(call.project).and_then(|(paths, workspace)| {
            seam_support::load(&paths, workspace, &reader::Matchers::none())
        });
        match loaded {
            Ok(p) => Some(p),
            Err(e) => return both(format!("the project could not be loaded: {e}")),
        }
    } else {
        None
    };
    let expansion = match presets::expand(&call, loaded.as_ref()) {
        Ok(x) => x,
        Err(e) => return both(e),
    };
    let native: Vec<Value> = expansion.built.iter().map(Built::as_case).collect();
    let expanded = Outcome::compare(
        &case["built"],
        &as_recorded(&Value::Array(native), &prepared),
    );

    // What the preset gave back, and what it wrote to stderr meanwhile: `validateOverrides`' lines,
    // then, for a mode that emits, the report.
    let recorded = json!({ "delivered": case["delivered"], "stderr": case["stderr"] });
    let warned: String = expansion
        .warnings
        .iter()
        .map(|w| format!("{w}\n"))
        .collect();
    let ran = match &expansion.delivery {
        Delivery::Builders => Outcome::compare(
            &recorded,
            &json!({ "delivered": { "builders": expansion.built.len() }, "stderr": warned }),
        ),
        Delivery::Refused(message) => Outcome::compare(
            &recorded,
            &json!({ "delivered": { "threw": { "name": "ArchConfigError", "message": message } }, "stderr": warned }),
        ),
        Delivery::Run(mode) => match configs_of(call.project).and_then(|(paths, workspace)| {
            presets::run_built(
                &expansion.built,
                &|m| seam_support::load(&paths, workspace, m),
                &mut eess_kernel::Session::for_invocation(&eess_kernel::Invocation::of_process()),
            )
        }) {
            Err(reason) => Outcome::declined(reason),
            Ok(receipts) => {
                let cwd = case["cwd"]
                    .as_str()
                    .unwrap_or_default()
                    .replace(TOKEN, &prepared.home);
                let mut session = eess_kernel::Session::new(format!("{}{cwd}", prepared.prefix));
                // Whether a caller aggregated the report when eess-ts ran the preset (`eess-ts check`,
                // or a test standing in for it), as recorded; a case recorded without it is declined.
                let Some(aggregating) = case["aggregating"].as_bool() else {
                    return (
                        expanded,
                        Outcome::declined(
                            "whether a caller aggregated the report was not recorded",
                        ),
                    );
                };
                let answer = presets::deliver(
                    &mut session,
                    &receipts,
                    *mode,
                    expansion.format,
                    expansion.reason.as_deref(),
                    aggregating,
                );
                let delivered = match answer {
                    Ok(r) => json!({ "returned": receipt_value(&r) }),
                    Err(e) => {
                        json!({ "threw": { "name": "ArchRuleError", "message": e.message(), "violations": e.violations } })
                    }
                };
                let native = json!({ "delivered": delivered, "stderr": format!("{warned}{}", session.stderr) });
                Outcome::compare(&recorded, &as_recorded(&native, &prepared))
            }
        },
    };
    drop(prepared);
    (expanded, ran)
}

#[test]
fn preset_cases() {
    let dir = seam_support::cases_dir("PRESET_CASES", "../../conformance/cases/presets/eess-ts");
    let eess = seam_support::eess_root();
    let scratch =
        stage_root::temp_dir().join(format!("eess-ts-preset-cases-{}", std::process::id()));
    let started = Instant::now();
    let mut tally = Tally::new("eess-ts preset_cases", seam_support::known(&dir), &dir);
    for file in seam_support::case_files(&dir) {
        let text = std::fs::read_to_string(&file).expect("a case file reads");
        let doc: Value = serde_json::from_str(&text).expect("a case file is JSON");
        for case in doc["cases"].as_array().into_iter().flatten() {
            let preset = case["preset"].as_str().unwrap_or_default();
            let key = case["key"].as_str().unwrap_or_default();
            let (expanded, delivered) = judge(case, &doc["projects"], &eess, &scratch);
            let test =
                json!({ "file": case["tests"][0]["file"], "test": case["tests"][0]["test"] });
            tally.add(preset, key, &test, expanded);
            tally.add(&format!("{preset}.delivered"), key, &test, delivered);
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    tally.finish(started.elapsed().as_secs_f64());
}
