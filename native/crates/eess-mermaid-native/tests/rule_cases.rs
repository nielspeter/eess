//! The rules the eess-mermaid tests run (`native/conformance/cases/rules/eess-mermaid/`, schema
//! `eess-dialect-rule-cases/1`, recorded by `proto/conformance/record/dialect-rules-setup.mjs`),
//! replayed natively: `classes(diagram(…))…` and its terminal (`violations()`, `check()`), on
//! `rules::Rule` (the same reader the CLI gives a recorded rule file). Compared: the value returned
//! or the error thrown, stdout, stderr, and the receipt's evidence (`rule_support`, which the
//! gherkin crate holds). A case is judged, or declined with a reason.
//!
//!   cargo test -p eess-mermaid-native --test rule_cases -- --nocapture
//!   RULE_CASES=<dir>, EESS_ROOT=<clone>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON)
#[path = "../../eess-gherkin-native/tests/rule_support/answer.rs"]
mod rule_answer;
#[path = "../../eess-gherkin-native/tests/rule_support/mod.rs"]
mod rule_support;

use eess_kernel::Session;
use eess_kernel::report::{OutputFormat, RuleError, report_violations};
use eess_mermaid_native::rules::{Refused, Rule, load_diagram};
use rule_answer::{receipt_value, rule_error_value};
use rule_support::{Ctx, Native};
use serde_json::{Map, Value, json};

/// A recorded argument in the shape the CLI's plans have (`harness/eess-mermaid-native/recorder.mjs`):
/// an array is `{ array }`, an object literal `{ object }`, a made value `{ chain }`.
fn as_plan(v: &Value) -> Value {
    match v {
        Value::Array(a) => json!({ "array": a.iter().map(as_plan).collect::<Vec<_>>() }),
        Value::Object(o) if o.contains_key("regex") || o.contains_key("undefined") => v.clone(),
        Value::Object(o) if o.contains_key("chain") => json!({ "chain": o["chain"]
            .as_array()
            .into_iter()
            .flatten()
            .map(step)
            .collect::<Vec<_>>() }),
        Value::Object(o) => Value::Object(Map::from_iter([(
            "object".to_string(),
            Value::Object(o.iter().map(|(k, x)| (k.clone(), as_plan(x))).collect()),
        )])),
        other => other.clone(),
    }
}
fn step(s: &Value) -> Value {
    json!({ "name": s["name"], "args": s["args"].as_array().into_iter().flatten().map(as_plan).collect::<Vec<_>>() })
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
    if head["name"] != "classes" {
        return Err(format!("a rule that starts with `{}`", head["name"]));
    }
    let made = head["args"][0]["chain"]
        .as_array()
        .filter(|c| c.len() == 1 && c[0]["name"] == "diagram")
        .ok_or("classes() over something other than one diagram() call")?;
    let input = made[0]["args"][0]
        .as_str()
        .ok_or("diagram() was given something other than a string")?;
    let project = load_diagram(&ctx.here(input))
        .map_err(|errors| format!("the diagram does not parse natively: {}", errors.join("; ")))?;
    let (last, steps) = chain[1..].split_last().ok_or("no terminal")?;
    let terminal = last["name"].as_str().unwrap_or("");
    if last["args"].as_array().is_some_and(|a| !a.is_empty()) {
        return Err(format!("{terminal}() with options"));
    }
    // The chain as the CLI's plans write it: the head, then every step.
    let mut plan = vec![
        json!({ "name": "classes", "from": "@nielspeter/eess-mermaid", "args": [{ "chain": [{ "name": "diagram", "args": [input] }] }] }),
    ];
    plan.extend(steps.iter().map(step));
    let one = |arg: &Value| -> Result<usize, Refused> {
        match arg["chain"].as_array() {
            Some(c) if c.len() == 1 && c[0]["name"] == "diagram" => Ok(0),
            _ => Err(Refused(
                "classes() was given something other than diagram(…)".into(),
            )),
        }
    };
    let rule = Rule::from_chain(&plan, &one).map_err(|Refused(why)| why)?;
    let mut session = Session::new(eess_kernel::Invocation::of_process().cwd);
    let receipt = rule
        .violations(&project, &mut session)
        .map_err(|Refused(why)| why)?;
    let evidence = receipt.evidence.as_ref().map(|e| json!(e));
    // `applyFilters` hands back the receipt itself unless an `.excluding()` filtered it (a diagram
    // holds no exclusion comment the kernel reads: `Rule::violations` declines one that could).
    let excluding = steps.iter().any(|s| s["name"] == "excluding");
    let reason = rule.describe()["because"].as_str().map(str::to_string);
    let answer = match terminal {
        "violations" => json!({ "returned": receipt_value(&receipt) }),
        // `executeCheck`: the filtered findings reported, then thrown.
        "check" if receipt.is_empty() => json!({ "returned": { "$undefined": true } }),
        "check" => {
            let carried = (!excluding).then(|| receipt.evidence.clone()).flatten();
            let violations = receipt.violations.clone();
            match report_violations(
                &mut session,
                receipt,
                OutputFormat::Terminal,
                reason.as_deref(),
            ) {
                Err(e) => json!({ "threw": rule_error_value(&e) }),
                Ok(_) => {
                    json!({ "threw": rule_error_value(&RuleError { violations, reason, evidence: carried.map(Box::new) }) })
                }
            }
        }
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
    rule_support::run("eess-mermaid", "rules", "RULE_CASES", &judge);
}
