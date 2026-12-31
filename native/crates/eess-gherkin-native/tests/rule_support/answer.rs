//! How a rule-case judge writes a native answer as the recorder writes eess's
//! (`proto/conformance/record/dialect-rules-setup.mjs`): the receipt a terminal returns and the error
//! it throws. Apart from `mod.rs` so that a runner whose judge answers no case (the kernel's) does not
//! compile them unused; the gherkin and mermaid runners and crossvalidate's `binding_support` include
//! it by path.
use eess_kernel::collect_result::{CollectResult, Evidence};
use eess_kernel::report::RuleError;
use serde_json::{Value, json};

/// The evidence as a recorded receipt has it: how much its rule looked at (plan 1285) is what no oracle said. The dialect's own
/// tests hold what it says.
fn as_recorded(evidence: &Evidence) -> Value {
    json!(Evidence {
        looked: None,
        ..evidence.clone()
    })
}

/// A receipt as the recorder writes the array a terminal returns: `{ $array, props }`.
pub fn receipt_value(r: &CollectResult) -> Value {
    let mut out = json!({ "$array": r.violations });
    if let Some(e) = &r.evidence {
        out["props"] = as_recorded(e);
    }
    out
}

/// The error a terminal throws, as the recorder writes it: its own `name`, and the `violations` it
/// carries: the receipt itself (its evidence on it) when the error carries the whole receipt
/// (`RuleError::evidence`), a bare array otherwise.
pub fn rule_error_value(e: &RuleError) -> Value {
    let violations = match &e.evidence {
        Some(evidence) => json!({ "$array": e.violations, "props": as_recorded(evidence) }),
        None => json!(e.violations),
    };
    json!({ "$error": "ArchRuleError", "message": e.message(), "props": { "name": "ArchRuleError", "violations": violations } })
}
