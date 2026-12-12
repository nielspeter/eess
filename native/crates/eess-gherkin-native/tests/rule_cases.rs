//! The rules the eess-gherkin tests run (`native/conformance/cases/rules/eess-gherkin/`, schema
//! `eess-dialect-rule-cases/1`, recorded by `proto/conformance/record/dialect-rules-setup.mjs`),
//! replayed natively: `scenarios(features({ cwd, roots }))…` and its terminal (`violations()`,
//! `check()`), on `builder::ScenarioRule`. Compared: the value returned or the error thrown, stdout,
//! stderr, and the receipt's evidence (`rule_support`). A case is judged, or declined with a reason.
//!
//!   cargo test -p eess-gherkin-native --test rule_cases -- --nocapture
//!   RULE_CASES=<dir>, EESS_ROOT=<clone>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON)
#[path = "rule_support/answer.rs"]
mod rule_answer;
mod rule_support;

use eess_gherkin_native::load;
use eess_gherkin_native::plan;
use eess_kernel::Session;
use eess_kernel::report::OutputFormat;
use rule_answer::{receipt_value, rule_error_value};
use rule_support::{Ctx, Native};
use serde_json::{Value, json};

/// A recorded value with the recorder's `undefined` (`{ "undefined": true }`) written as the plan's
/// absent value, `null`.
fn defined(v: &Value) -> Value {
    match v {
        Value::Object(o) if o.contains_key("undefined") => Value::Null,
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), defined(x))).collect()),
        Value::Array(a) => Value::Array(a.iter().map(defined).collect()),
        other => other.clone(),
    }
}

fn judge(case: &Value, ctx: &Ctx) -> Result<Native, String> {
    if case["kind"] != "terminal" {
        return Err(format!(
            "a call of `{}`, not a rule's terminal",
            case["function"]
        ));
    }
    let chain = case["plan"]["chain"]
        .as_array()
        .filter(|c| c.len() >= 2)
        .ok_or("the rule's making was not recorded")?;
    let head = &chain[0];
    if head["name"] != "scenarios" {
        return Err(format!("a rule that starts with `{}`", head["name"]));
    }
    let set_chain = head["args"][0]["chain"]
        .as_array()
        .filter(|c| c.len() == 1 && c[0]["name"] == "features")
        .ok_or("scenarios() over a set that is not one features() call")?;
    let options = set_chain[0]["args"][0]
        .as_object()
        .ok_or("features() without options")?;
    if let Some(k) = options
        .keys()
        .find(|k| !["cwd", "roots"].contains(&k.as_str()))
    {
        return Err(format!("the features() option `{k}`"));
    }
    let cwd = options
        .get("cwd")
        .and_then(Value::as_str)
        .map(|c| ctx.here(c))
        .ok_or("features() without cwd")?;
    let roots: Vec<String> = options
        .get("roots")
        .and_then(Value::as_array)
        .ok_or("features() without roots")?
        .iter()
        .map(|r| {
            r.as_str()
                .map(|s| ctx.here(s))
                .ok_or("a root that is not text")
        })
        .collect::<Result<_, _>>()?;
    let set = load::features(&roots, &cwd, &eess_kernel::Invocation::of_process().cwd)
        .map_err(|e| format!("the feature set does not load: {e}"))?;
    let (last, steps) = chain[1..].split_last().ok_or("no terminal")?;
    let steps: Vec<Value> = steps.iter().map(defined).collect();
    let rule = plan::read_steps(&steps)?;
    let terminal = last["name"].as_str().unwrap_or("");
    if last["args"].as_array().is_some_and(|a| !a.is_empty()) {
        return Err(format!("{terminal}() with options"));
    }
    let mut session = Session::new(eess_kernel::Invocation::of_process().cwd);
    let receipt = rule.violations(
        &set,
        &mut Session::new(eess_kernel::Invocation::of_process().cwd),
    );
    let evidence = receipt.evidence.as_ref().map(|e| json!(e));
    let answer = match terminal {
        "violations" => json!({ "returned": receipt_value(&rule.violations(&set, &mut session)) }),
        "check" => match rule.check(&set, OutputFormat::Terminal, &mut session) {
            Ok(()) => json!({ "returned": { "$undefined": true } }),
            Err(e) => json!({ "threw": rule_error_value(&e) }),
        },
        other => return Err(format!("the terminal `{other}()` is not replayed")),
    };
    Ok(Native {
        answer,
        stdout_writes: session.stdout_writes().to_vec(),
        stderr_writes: session.stderr_writes().to_vec(),
        stdout: session.stdout,
        stderr: session.stderr,
        evidence,
    })
}

#[test]
fn rule_cases() {
    rule_support::run("eess-gherkin", "rules", "RULE_CASES", &judge);
}
