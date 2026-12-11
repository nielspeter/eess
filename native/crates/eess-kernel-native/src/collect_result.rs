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
    /// The receipt `value` holds, read where it lies (`serde_json::from_value` takes it whole, so a
    /// caller that keeps it copies it first: tens of megabytes for a rule of many findings,
    /// finding 6184).
    pub fn of_json(value: &serde_json::Value) -> Result<Self, serde_json::Error> {
        Self::deserialize(value)
    }
    /// A request's members, its `receipt` read straight into a receipt rather than into a `Value`
    /// (finding 6184: a receipt of 100,000 findings read into `Value`s, each an `IndexMap`, took
    /// most of a terminal's time and memory). Every other member is read as `serde_json` reads a
    /// request's, in order. `None` where `text` is not such a request, holds no receipt or two, its
    /// receipt is not one, or one of its findings bypasses the filters (which the terminal reads as
    /// the host wrote it): such a request is read as any is.
    pub fn in_request(text: &str) -> Option<(serde_json::Map<String, serde_json::Value>, Self)> {
        let read: WithReceipt = serde_json::from_str(text).ok()?;
        let receipt = read.receipt?;
        if receipt.violations.iter().any(|v| v.bypass_filters) {
            return None;
        }
        Some((read.members, receipt))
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

/// A request read by [`CollectResult::in_request`]: its members but `receipt`, and its receipt.
struct WithReceipt {
    members: serde_json::Map<String, serde_json::Value>,
    receipt: Option<CollectResult>,
}

impl<'de> Deserialize<'de> for WithReceipt {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Members;
        impl<'de> serde::de::Visitor<'de> for Members {
            type Value = WithReceipt;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a request")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut members: A,
            ) -> Result<WithReceipt, A::Error> {
                let mut read = WithReceipt {
                    members: serde_json::Map::new(),
                    receipt: None,
                };
                while let Some(key) = members.next_key::<String>()? {
                    if key == "receipt" {
                        if read.receipt.is_some() {
                            return Err(serde::de::Error::custom("a request with two receipts"));
                        }
                        read.receipt = Some(members.next_value()?);
                    } else {
                        // As `serde_json`'s own reading of an object: a key given twice keeps its
                        // place and takes its last value.
                        let value = members.next_value()?;
                        read.members.insert(key, value);
                    }
                }
                Ok(read)
            }
        }
        d.deserialize_map(Members)
    }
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

    /// A request's receipt read straight into one is the receipt read from its `Value`, and every
    /// other member is read as `serde_json` reads it, in order, a key given twice included
    /// (finding 6184); a request this does not read that way is left to be read as any is.
    #[test]
    fn a_receipt_read_in_its_request_is_the_receipt_read_from_its_value() {
        let text = r#"{"version":"eess-plan/1","op":"terminal","env":{"A":"1"},"op":"terminal",
            "receipt":{"violations":[{"rule":"r","element":"e","file":"","line":3,"message":"m",
            "ruleId":"x/y","extra":{"deep":[1,{"a":null}]}},{"rule":"r","element":"f","file":"a.ts",
            "line":0,"message":"n","severity":"warn"}],"evidence":{"examined":2,"undecided":1}},
            "rule":{"describe":"d"}}"#;
        let whole: serde_json::Value = serde_json::from_str(text).unwrap();
        let mut members = whole.as_object().unwrap().clone();
        let receipt = members.remove("receipt").unwrap();
        let (read, typed) = CollectResult::in_request(text).unwrap();
        assert_eq!(read, members);
        assert_eq!(
            read.keys().collect::<Vec<_>>(),
            ["version", "op", "env", "rule"]
        );
        assert_eq!(typed, CollectResult::of_json(&receipt).unwrap());
        for refused in [
            r#"{"op":"terminal"}"#,
            r#"[1]"#,
            r#"{"receipt":{"violations":[]},"receipt":{"violations":[]}}"#,
            r#"{"receipt":{"violations":[{"rule":"r","bypassFilters":true}]}}"#,
            r#"{"receipt":{"violations":[{"rule":"r","element":{"$member":{"held":0}}}]}}"#,
            r#"{"receipt":{"violations":[{"rule":"r","rule":"s"}]}}"#,
            r#"{"receipt":{"violations":[{"rule":"r","line":-1}]}}"#,
        ] {
            assert!(
                CollectResult::in_request(refused).is_none(),
                "read straight: {refused}"
            );
        }
    }
}
