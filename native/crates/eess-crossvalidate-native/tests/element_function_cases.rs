//! The eess-crossvalidate element-function cases (`native/conformance/cases/element-functions/eess-crossvalidate/`,
//! schema `eess-element-function-cases/1`, recorded by `record/ts-query-setup.mjs`): every call a test
//! of the package's `element function` seam made to one of its bindings over inputs eess made (a
//! project, a corpus, a feature set), with eess-crossvalidate's answer, replayed on this crate's
//! bindings (`binding_support`, shared with `rule_cases.rs`). A case is judged, or declined by its
//! reason (a function the test wrote, a binding with no native counterpart).
//!
//! These cases hold what that recorder writes: the value returned, encoded with a receipt as its bare
//! array (the evidence beside it is not written), or the error's class and message; no stdout or
//! stderr. The native answer is compared in that encoding. (The same tests' rule executions, with
//! the evidence, the error's violations and both streams, are `rule_cases.rs`'s cases.) A judged case
//! that differs fails the test unless `known-differences.json` names it.
//!
//!   cargo test -p eess-crossvalidate-native --test element_function_cases -- --nocapture
//!   ELEMENT_CASES=<dir>, EESS_ROOT=<clone>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON)
mod binding_support;
#[path = "../../eess-gherkin-native/tests/rule_support/mod.rs"]
mod rule_support;

use rule_support::{Ctx, Native};
use serde_json::{Value, json};

/// The native answer in the element-function recorder's encoding: a receipt as its bare array, an
/// error as its class and message.
fn as_recorded(answer: &Value) -> Value {
    if let Some(r) = answer.get("returned") {
        return json!({ "returned": r.get("$array").unwrap_or(r) });
    }
    let t = &answer["threw"];
    json!({ "threw": { "$error": t["$error"], "message": t["message"] } })
}

fn judge(case: &Value, ctx: &Ctx) -> Result<Native, String> {
    let function = case["function"].as_str().unwrap_or("");
    if case.get("plan").is_some() {
        return Err(format!(
            "`{function}`, a method of an input eess made: no native counterpart"
        ));
    }
    let args: Vec<Value> = case["args"].as_array().cloned().unwrap_or_default();
    let mut native = binding_support::judge_call(function, &args, ctx)?;
    native.answer = as_recorded(&native.answer);
    Ok(native)
}

#[test]
fn element_function_cases() {
    rule_support::run(
        "eess-crossvalidate",
        "element-functions",
        "ELEMENT_CASES",
        &judge,
    );
}
