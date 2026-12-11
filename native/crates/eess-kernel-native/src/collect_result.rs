//! `collect-result.ts` and `source-empty.ts`: the receipt (ADR-014). A verdict is its violations
//! and the evidence of what was examined; without evidence, an empty list proves nothing.
use serde::{Deserialize, Serialize};

use crate::emitter::{
    Flag, contradictory_evidence_violation, no_receipt_violation, pass_without_evidence_violation,
    source_empty_violation,
};
use crate::violation::Violation;

/// `Evidence`. A flag JavaScript leaves `undefined` is `false`; `undecided` absent is `0`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Evidence {
    pub examined: i64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub source_empty: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub declared_empty: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub not_run: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dead_glob: Option<String>,
    #[serde(skip_serializing_if = "is_zero")]
    pub undecided: i64,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

impl Evidence {
    pub fn examined(examined: i64) -> Self {
        Self {
            examined,
            ..Self::default()
        }
    }
}

/// `CollectResult`: violations with their evidence. `evidence: None` is a plain array, the thing
/// `hasEvidence` refuses.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CollectResult {
    pub violations: Vec<Violation>,
    #[serde(default)]
    pub evidence: Option<Evidence>,
}

impl CollectResult {
    /// `collectResult(violations, evidence)`
    pub fn new(violations: Vec<Violation>, evidence: Evidence) -> Self {
        Self {
            violations,
            evidence: Some(evidence),
        }
    }
    /// A hand-assembled array: no receipt.
    pub fn bare(violations: Vec<Violation>) -> Self {
        Self {
            violations,
            evidence: None,
        }
    }
    /// The receipt as `JSON.stringify` gives the array-with-evidence: the violations, and the
    /// evidence's fields beside them (a flag that is `undefined` is absent).
    pub fn flat_json(&self) -> serde_json::Value {
        let mut out = serde_json::json!({ "violations": self.violations });
        if let (Some(evidence), Some(map)) = (&self.evidence, out.as_object_mut())
            && let serde_json::Value::Object(fields) = serde_json::json!(evidence)
        {
            map.extend(fields);
        }
        out
    }
    pub fn len(&self) -> usize {
        self.violations.len()
    }
    pub fn is_empty(&self) -> bool {
        self.violations.is_empty()
    }
}

/// `mergeCollectResults`: one receipt for several builders, refusing the ways a merged pass can lie.
pub fn merge_collect_results(parts: &[CollectResult]) -> CollectResult {
    let mut violations: Vec<Violation> = parts
        .iter()
        .flat_map(|p| p.violations.iter().cloned())
        .collect();
    let Some(evidence) = parts
        .iter()
        .map(|p| p.evidence.as_ref())
        .collect::<Option<Vec<&Evidence>>>()
    else {
        violations.push(no_receipt_violation());
        return CollectResult::new(violations, Evidence::examined(0));
    };
    let summed: i64 = evidence.iter().map(|e| e.examined).sum();
    if let Some(at) = (0..parts.len())
        .find(|&i| evidence[i].not_run && (evidence[i].examined > 0 || !parts[i].is_empty()))
    {
        violations.push(contradictory_evidence_violation(
            evidence[at].examined,
            parts[at].len(),
            Flag::NotRun,
        ));
        return CollectResult::new(violations, Evidence::examined(summed));
    }
    if evidence.iter().any(|e| e.source_empty && e.examined == 0) {
        violations.push(source_empty_violation());
        return CollectResult::new(
            violations,
            Evidence {
                examined: summed,
                source_empty: summed == 0,
                ..Evidence::default()
            },
        );
    }
    let dead = (0..parts.len())
        .filter(|&i| {
            evidence[i].examined == 0
                && parts[i].is_empty()
                && !evidence[i].not_run
                && !evidence[i].declared_empty
                && !evidence[i].source_empty
        })
        .count();
    if dead > 0 && parts.len() > 1 {
        violations.push(pass_without_evidence_violation());
        return CollectResult::new(violations, Evidence::examined(summed));
    }
    let any_source_empty = evidence.iter().any(|e| e.source_empty);
    let declared_empty = !any_source_empty
        && summed == 0
        && evidence.iter().any(|e| !e.not_run)
        && evidence.iter().all(|e| e.not_run || e.declared_empty);
    CollectResult::new(
        violations,
        Evidence {
            examined: summed,
            source_empty: any_source_empty,
            declared_empty,
            ..Evidence::default()
        },
    )
}

/// `withSourceEmpty`: a source that loaded nothing outranks whatever the rule over it concluded.
pub fn with_source_empty(loaded_nothing: bool, receipt: CollectResult) -> CollectResult {
    if !loaded_nothing {
        return receipt;
    }
    let evidence = receipt.evidence.clone().unwrap_or_default();
    if receipt.evidence.is_some() && evidence.examined == 0 {
        return CollectResult::new(
            receipt.violations,
            Evidence {
                examined: 0,
                source_empty: true,
                declared_empty: evidence.declared_empty,
                not_run: evidence.not_run,
                dead_glob: None,
                undecided: evidence.undecided,
            },
        );
    }
    merge_collect_results(&[
        CollectResult::new(
            Vec::new(),
            Evidence {
                source_empty: true,
                ..Evidence::default()
            },
        ),
        receipt,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A receipt handed to a host: its findings, and its evidence's fields beside them; a bare
    /// list has no evidence to write.
    #[test]
    fn a_receipt_is_written_flat() {
        let receipt = CollectResult::new(
            Vec::new(),
            Evidence {
                examined: 2,
                source_empty: true,
                ..Evidence::default()
            },
        );
        assert_eq!(
            receipt.flat_json(),
            serde_json::json!({ "violations": [], "examined": 2, "sourceEmpty": true })
        );
        assert_eq!(
            CollectResult::bare(Vec::new()).flat_json(),
            serde_json::json!({ "violations": [] })
        );
    }
}
