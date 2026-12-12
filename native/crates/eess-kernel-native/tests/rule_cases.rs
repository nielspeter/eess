//! The rules the eess kernel's own tests run (`native/conformance/cases/rules/eess-core/`, schema
//! `eess-dialect-rule-cases/1`, recorded by `proto/conformance/record/dialect-rules-setup.mjs` with
//! `RULES_PKG=core`). Every one is built on a class the test wrote (`class WidgetRules extends
//! RuleBuilder`, its elements and predicates functions of the test) or over selections and
//! conditions the test wrote as functions: no engine but Node runs those, so each is declined by
//! that reason (`rule_support::not_data`), which the scoreboard counts as by design. A case of a
//! kernel builder over data alone would be judged here; the kernel has no native rule builder of
//! its own, so such a case is declined by name until one is ported.
//!
//!   cargo test -p eess-kernel-native --test rule_cases -- --nocapture
//!   RULE_CASES=<dir>, EESS_ROOT=<clone>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON)
#[path = "../../eess-gherkin-native/tests/rule_support/mod.rs"]
mod rule_support;

use rule_support::{Ctx, Native};
use serde_json::Value;

fn judge(case: &Value, _: &Ctx) -> Result<Native, String> {
    let builder = case["builder"]
        .as_str()
        .unwrap_or("a builder the recording does not name");
    Err(format!(
        "a rule of the kernel's own builder `{builder}` over data: no native counterpart yet"
    ))
}

#[test]
fn rule_cases() {
    rule_support::run("eess-core", "rules", "RULE_CASES", &judge);
}
