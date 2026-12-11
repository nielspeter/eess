//! The gate's receipt, on the kernel's (`collect-result.ts`, `emitter-findings.ts`):
//! `mergeCollectResults` and the evidence gate `finishPreset(receipt, { report: 'return' })` runs,
//! over the members of the gate's receipt. A member here is its count of findings and its evidence;
//! what comes out is the sum of what was examined and the emitter's own findings.
use crate::num::{i64_of, usize_of};
use eess_kernel::Violation;
use eess_kernel::collect_result::{CollectResult, Evidence, merge_collect_results};
use eess_kernel::emitter::is_emitter_finding;
use eess_kernel::report::with_evidence_gate;

#[derive(Clone, Debug)]
pub struct Part {
    pub findings: usize,
    pub examined: usize,
    /// `declaredEmpty`: zero examined under a rule that asserts absence (`notExist()`).
    pub declared_empty: bool,
}

pub struct Verdict {
    pub examined: usize,
    /// `(ruleId, message)` of each `emitter/…` finding.
    pub emitter: Vec<(String, String)>,
}

pub fn finish(parts: &[Part]) -> Verdict {
    let members: Vec<CollectResult> = parts
        .iter()
        .map(|p| {
            CollectResult::new(
                vec![
                    Violation {
                        rule: "r".into(),
                        message: "m".into(),
                        ..Violation::default()
                    };
                    p.findings
                ],
                Evidence {
                    examined: i64_of(p.examined),
                    declared_empty: p.declared_empty,
                    ..Evidence::default()
                },
            )
        })
        .collect();
    let gated = with_evidence_gate(merge_collect_results(&members));
    Verdict {
        examined: gated
            .evidence
            .as_ref()
            .map_or(0, |e| usize_of(e.examined.max(0))),
        emitter: gated
            .violations
            .iter()
            .filter(|v| is_emitter_finding(v))
            .map(|v| (v.rule_id.clone().unwrap_or_default(), v.message.clone()))
            .collect(),
    }
}
