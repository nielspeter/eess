//! A rule file that calls a preset without `report: 'builders'` (finding 3703): eess-ts runs the
//! preset's rules while it imports the file, through `deliver` (`packages/ts/src/presets/shared.ts`).
//!
//! The plan recorder writes each such call, with its options, in the order the file made them, and
//! how many times the file spread what it returned (`presetsAtImport: [{ call, spread }]`), beside
//! `terminalsAtImport`, which names each of them too. [`load`] runs them in that order as the import
//! does: `validateOverrides`' lines, then `deliver` in the call's mode, over the rules this engine
//! judges and the configuration findings the expansion makes. Under an aggregating caller
//! (`eess-ts check`) the default mode throws the gated receipt and writes nothing (bug 0203);
//! under any other command it writes the report, then throws. A refused mode throws
//! `ArchConfigError` (bug 0508). The first throw ends the import: the default export never exists.
//! A call that does not throw returns its findings, which in the default mode are none, so a
//! spread of it adds no entry.
//!
//! Declined by a named reason: a call in the `'return'` or `'warn'` mode (it hands its findings
//! back, or writes them, while the file loads), a call whose result the file uses otherwise than
//! spreading it once into its default export or dropping it, and a plan whose two lists disagree.
use std::collections::HashMap;

use eess_kernel::Session;
use eess_kernel::report::ReportMode;
use serde_json::{Map, Value};

use crate::presets::{self, Delivery};
use crate::project::Project;
use crate::rule_file_findings::Thrown;

/// What importing the rule file did, as far as its preset calls decide it.
pub struct Load {
    /// What the calls wrote while the file loaded, and what judging their rules recorded (comment
    /// suppressions, edge coverage): appended to the run's session where the file is loaded.
    pub session: Session,
    /// What the import threw, when a call threw.
    pub threw: Option<Thrown>,
    /// The default export's entries without the results the calls spread into it (each empty).
    /// Empty when the import threw: the export was never made.
    pub entries: Vec<Value>,
}

/// The preset calls the plan says the file made at import; `None` for a plan that says none.
pub fn calls(plan: &Map<String, Value>) -> Option<&Vec<Value>> {
    plan.get("presetsAtImport")
        .and_then(Value::as_array)
        .filter(|calls| !calls.is_empty())
}

/// What `terminalsAtImport` names a preset's call by: `recommended() without report: 'builders'`.
fn terminal_name(call: &Value) -> String {
    format!(
        "{}() without report: 'builders'",
        call["chain"][0]["name"].as_str().unwrap_or_default()
    )
}

/// The plan's `terminalsAtImport` less the preset calls `presetsAtImport` names, in order: the
/// terminals at import this engine does not run. `Err` when a preset call is not named there.
pub fn other_terminals(plan: &Map<String, Value>) -> Result<Vec<Value>, String> {
    let mut terminals: Vec<Value> = plan
        .get("terminalsAtImport")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for record in calls(plan).into_iter().flatten() {
        let name = terminal_name(&record["call"]);
        let Some(at) = terminals.iter().position(|t| t.as_str() == Some(&name)) else {
            return Err(format!(
                "the plan names a preset call at import ({name}) that its terminalsAtImport does not"
            ));
        };
        terminals.remove(at);
    }
    Ok(terminals)
}

/// An entry of the default export that is a preset's call without `report: 'builders'`: what the
/// recorder yields for a spread of a call made at import.
fn runs_at_import(plan: &Value) -> bool {
    presets::call_of(plan).is_some() && plan["chain"][0]["args"][1]["report"] != "builders"
}

/// Run the plan's preset calls at import, in order, as eess-ts imports the file. `aggregating`:
/// `callerAggregates()`, true under `eess-ts check` (not `--fix`, `baseline`, `explain`, `doctor`).
/// `discovered`: the projects a preset discovered its rules in, loaded once each. `run`: what the
/// import runs in (its working directory, its environment). `Err`: a call this engine does not run
/// as eess-ts does, by why.
pub fn load(
    plan: &Map<String, Value>,
    aggregating: bool,
    discovered: &mut HashMap<String, crate::loading::Holding<Project>>,
    run: &eess_kernel::Invocation,
) -> Result<Load, String> {
    let records = calls(plan).map_or(&[][..], Vec::as_slice);
    let entries: Vec<Value> = plan
        .get("rules")
        .and_then(Value::as_array)
        .cloned()
        .ok_or("the plan has no rules")?;
    // The entries the calls' results were spread into are the calls spread once, in order.
    let spread: Vec<&Value> = records
        .iter()
        .filter(|r| r["spread"].as_u64() != Some(0))
        .map(|r| &r["call"])
        .collect();
    let in_export: Vec<&Value> = entries
        .iter()
        .map(|e| &e["plan"])
        .filter(|p| runs_at_import(p))
        .collect();
    if records
        .iter()
        .any(|r| r["spread"].as_u64().is_none_or(|n| n > 1))
        || spread != in_export
    {
        return Err("a preset called at import whose result the rule file uses otherwise than spreading it once into its default export, which is not ported".to_string());
    }
    let mut session = Session::for_invocation(run);
    for record in records {
        let call = presets::call_of(&record["call"])
            .ok_or("a call recorded at import that is not a preset's")??;
        let x = presets::expand_loading(&call, discovered, run)?;
        // `validateOverrides` writes while the preset runs, before `deliver` reads the mode.
        for line in &x.warnings {
            session.write_stderr(line);
        }
        let thrown = match x.delivery {
            Delivery::Builders => {
                return Err(format!(
                    "{}() recorded at import hands its builders back",
                    x.preset.name()
                ));
            }
            Delivery::Refused(message) => Thrown::ConfigError {
                subject: "report".to_string(),
                message,
                cause: None,
            },
            Delivery::Run(mode @ (ReportMode::Return | ReportMode::Warn)) => {
                return Err(format!(
                    "{}() with report: '{}' at import {} its findings while the rule file loads, which is not ported",
                    x.preset.name(),
                    if mode == ReportMode::Return {
                        "return"
                    } else {
                        "warn"
                    },
                    if mode == ReportMode::Return {
                        "hands back"
                    } else {
                        "writes"
                    },
                ));
            }
            Delivery::Run(ReportMode::Throw) => {
                let receipts = presets::run_built(
                    &x.built,
                    &|m| presets::load_project_with(call.project, m, run),
                    &mut session,
                )?;
                match presets::deliver(
                    &mut session,
                    &receipts,
                    ReportMode::Throw,
                    x.format,
                    x.reason.as_deref(),
                    aggregating,
                ) {
                    // The default mode returns only an empty list: it throws any finding.
                    Ok(_) => continue,
                    Err(error) => Thrown::RuleError {
                        message: error.message(),
                        violations: error.violations,
                    },
                }
            }
        };
        return Ok(Load {
            session,
            threw: Some(thrown),
            entries: Vec::new(),
        });
    }
    Ok(Load {
        session,
        threw: None,
        entries: entries
            .into_iter()
            .filter(|e| !runs_at_import(&e["plan"]))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn call(options: Value) -> Value {
        json!({ "chain": [{ "name": "recommended", "from": "@nielspeter/eess-ts/presets", "args": [
            { "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] }] },
            options,
        ] }] })
    }

    fn plan(value: Value) -> Map<String, Value> {
        value.as_object().cloned().expect("an object")
    }

    #[test]
    fn the_terminals_left_are_those_no_preset_call_names() {
        let p = plan(json!({
            "rules": [],
            "terminalsAtImport": ["recommended() without report: 'builders'", "check"],
            "presetsAtImport": [{ "call": call(json!({})), "spread": 0 }],
        }));
        assert_eq!(other_terminals(&p), Ok(vec![json!("check")]));
        let p = plan(json!({
            "rules": [],
            "terminalsAtImport": ["check"],
            "presetsAtImport": [{ "call": call(json!({})), "spread": 0 }],
        }));
        assert!(other_terminals(&p).is_err());
    }

    #[test]
    fn a_result_used_otherwise_than_spread_once_is_declined() {
        let entry = json!({ "id": "(no id)", "plan": call(json!({})) });
        for (rules, spread) in [
            (json!([entry]), 0),
            (json!([entry, entry]), 2),
            (json!([]), 1),
        ] {
            let p = plan(json!({
                "rules": rules,
                "presetsAtImport": [{ "call": call(json!({})), "spread": spread }],
            }));
            let declined = load(
                &p,
                true,
                &mut HashMap::new(),
                &eess_kernel::Invocation::of_process(),
            )
            .err();
            assert!(
                declined.is_some_and(|r| r.contains("otherwise than spreading it once")),
                "spread {spread}"
            );
        }
    }

    #[test]
    fn a_mode_that_hands_findings_back_or_writes_them_is_declined() {
        for mode in ["return", "warn"] {
            let p = plan(json!({
                "rules": [],
                "presetsAtImport": [{ "call": call(json!({ "report": mode })), "spread": 0 }],
            }));
            let declined = load(
                &p,
                true,
                &mut HashMap::new(),
                &eess_kernel::Invocation::of_process(),
            )
            .err();
            assert!(
                declined.is_some_and(|r| r.contains(&format!("report: '{mode}' at import"))),
                "{mode}"
            );
        }
    }

    #[test]
    fn an_unknown_mode_throws_before_any_rule_runs_and_the_export_is_never_made() {
        let p = plan(json!({
            "rules": [{ "id": "x", "plan": { "chain": [{ "name": "modules" }] } }],
            "presetsAtImport": [{ "call": call(json!({ "report": "thorw" })), "spread": 0 }],
        }));
        let loaded = load(
            &p,
            true,
            &mut HashMap::new(),
            &eess_kernel::Invocation::of_process(),
        )
        .expect("loaded");
        assert!(loaded.entries.is_empty());
        match loaded.threw {
            Some(Thrown::ConfigError {
                subject, message, ..
            }) => {
                assert_eq!(subject, "report");
                assert!(message.starts_with("report: 'thorw' is not a report mode"));
            }
            _ => panic!("an ArchConfigError"),
        }
    }
}
