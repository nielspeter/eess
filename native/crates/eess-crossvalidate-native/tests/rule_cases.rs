//! The rules the eess-crossvalidate tests run (`native/conformance/cases/rules/eess-crossvalidate/`,
//! schema `eess-dialect-rule-cases/1`, recorded by `proto/conformance/record/dialect-rules-setup.mjs`),
//! replayed natively: a binding the test calls over inputs eess made (`adrCitationsResolve(corpus(…),
//! project(…), options)`, `diagramMatchesCode(diagram(…), project(…), options)`,
//! `embeddedDiagramsMatchCode(…)`, `scenarioTestsResolve(project(…), features(…))`, and the stats
//! beside them), on this crate's bindings (`binding_support`). Compared: the value returned or the
//! error thrown, stdout, stderr (`rule_support`, which the gherkin crate holds).
//!
//!   cargo test -p eess-crossvalidate-native --test rule_cases -- --nocapture
//!   RULE_CASES=<dir>, EESS_ROOT=<clone>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON)
mod binding_support;
#[path = "../../eess-gherkin-native/tests/rule_support/mod.rs"]
mod rule_support;

use rule_support::{Ctx, Native};
use serde_json::{Value, json};

fn judge(case: &Value, ctx: &Ctx) -> Result<Native, String> {
    if case["kind"] != "call" {
        return Err(format!(
            "a rule's `{}()` terminal: no rule builder of this package is read natively",
            case["function"].as_str().unwrap_or("")
        ));
    }
    let args: Vec<Value> = case["plan"]["chain"][0]["args"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    binding_support::judge_call(case["function"].as_str().unwrap_or(""), &args, ctx)
}

#[test]
fn rule_cases() {
    rule_support::run("eess-crossvalidate", "rules", "RULE_CASES", &judge);
    // The same calls at the host's door, after: `run` moves the process's working directory.
    rule_support::run("eess-crossvalidate", "rules", "RULE_CASES", &judge_at_door);
}

/// The same calls asked at the door the host's package calls (`call::answer`, finding 5954), and
/// finished as the host finishes them: a preset's receipt handed to `finishPreset` with the
/// caller's options, a value returned as it is. What the door refuses, or answers with a throw, is
/// declined by name here (the binding path above judges it).
fn judge_at_door(case: &Value, ctx: &Ctx) -> Result<Native, String> {
    use eess_crossvalidate_native::cases::preset;
    use eess_kernel::collect_result::{CollectResult, Evidence};
    if case["kind"] != "call" {
        return Err("a rule's terminal: no rule builder of this package is read natively".into());
    }
    let function = case["function"].as_str().unwrap_or("");
    let given = case["plan"]["chain"][0]["args"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if let Some(path) = given
        .iter()
        .find_map(|a| binding_support::uncarried_tmp(a, ctx))
    {
        return Err(format!(
            "the input names a temporary folder the recording does not carry: {path}"
        ));
    }
    // Every text of the arguments said here: the clone's token, a staged folder moved.
    fn here(v: &Value, ctx: &Ctx) -> Value {
        match v {
            Value::String(t) => Value::String(ctx.here(t)),
            Value::Array(a) => a.iter().map(|x| here(x, ctx)).collect(),
            Value::Object(o) => {
                Value::Object(o.iter().map(|(k, x)| (k.clone(), here(x, ctx))).collect())
            }
            other => other.clone(),
        }
    }
    let args: Vec<Value> = given.iter().map(|a| here(a, ctx)).collect();
    let from = eess_kernel::Invocation::of_process().cwd;
    // The run's projects, kept across its cases as the recording's global cache kept them (as
    // `binding_support`'s, finding 4175): a host's handle keeps them the same way.
    static PROJECTS: std::sync::Mutex<Option<eess_crossvalidate_native::ts::Projects>> =
        std::sync::Mutex::new(None);
    let mut projects = PROJECTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let answer = eess_crossvalidate_native::call::answer(
        function,
        &args,
        &from,
        projects.get_or_insert_with(Default::default),
        None,
        Default::default(),
    );
    if let Some(value) = answer.get("returned") {
        return Ok(Native {
            answer: json!({ "returned": value }),
            stdout: String::new(),
            stderr: String::new(),
            stdout_writes: Vec::new(),
            stderr_writes: Vec::new(),
            evidence: None,
        });
    }
    let Some(r) = answer.get("receipt") else {
        return Err(format!("the door answered {answer}"));
    };
    let violations = r["violations"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| {
            let mut object = v.clone();
            let keys = object.as_object_mut().and_then(|o| o.remove("keys"));
            eess_kernel::violation::from_host(&object, keys.as_ref())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let fields: serde_json::Map<String, Value> = [
        "examined",
        "sourceEmpty",
        "declaredEmpty",
        "deadGlob",
        "undecided",
    ]
    .iter()
    .filter(|k| !r[**k].is_null())
    .map(|k| ((*k).to_string(), r[*k].clone()))
    .collect();
    let evidence: Evidence =
        serde_json::from_value(Value::Object(fields)).map_err(|e| e.to_string())?;
    let receipt = CollectResult::new(violations, evidence);
    // The caller's options: the last argument that is not an input eess made.
    let options = args
        .iter()
        .rev()
        .find(|a| a.is_object() && a.get("chain").is_none())
        .cloned()
        .unwrap_or_else(|| json!({}));
    // The reason the host's binding gives `finishPreset` when the caller gave none (`BECAUSE` of
    // the package's `md-ts.ts` and `mermaid-ts.ts`).
    let mut finished = preset(&options);
    if finished.reason.is_none() {
        finished.reason = match function {
            "adrCitationsResolve" => Some("an ADR that cites a test must cite one that exists"),
            "diagramMatchesCode" => {
                Some("the diagram and the code must agree on which classes exist")
            }
            _ => None,
        }
        .map(str::to_string);
    }
    binding_support::preset_call(
        &finished,
        eess_kernel::source_roots::SourceText::default(),
        &|p, io| eess_crossvalidate_native::preset::finish_preset(receipt.clone(), p, io),
    )
}
