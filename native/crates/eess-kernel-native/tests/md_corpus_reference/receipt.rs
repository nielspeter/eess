//! The kernel's receipt (`packages/core/src/collect-result.ts`, `emitter-findings.ts`):
//! `mergeCollectResults` and the evidence gate `finishPreset(receipt, { report: 'return' })` runs,
//! over the members of the gate's receipt. A member here is its count of findings and its evidence;
//! what comes out is the sum of what was examined and the emitter's own findings.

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
    pub emitter: Vec<(&'static str, String)>,
}

const PASS_WITHOUT_EVIDENCE: &str = "this verdict reports success over zero examined units: the loop reached its assertion no times, so nothing was checked and the pass certifies nothing. Widen the selection, or — if the set is legitimately empty — declare it on the receipt: collectResult(violations, { examined, declaredEmpty: true }), or .expectEmpty() on a builder. The declaration expires the day the subject appears, which is why it is not a mute button. Do not suppress this.";

/// No member of this gate's receipt is `notRun` or `sourceEmpty` (the gate rewraps or the corpus
/// holds documents), so the merge's first two branches cannot be taken.
pub fn finish(parts: &[Part]) -> Verdict {
    let examined: usize = parts.iter().map(|p| p.examined).sum();
    let findings: usize = parts.iter().map(|p| p.findings).sum();
    let dead = parts
        .iter()
        .filter(|p| p.examined == 0 && p.findings == 0 && !p.declared_empty)
        .count();
    if dead > 0 && parts.len() > 1 {
        // The merge's own finding; the gate then finds the receipt holds a finding and adds none.
        return Verdict {
            examined,
            emitter: vec![(
                "emitter/pass-without-evidence",
                PASS_WITHOUT_EVIDENCE.to_string(),
            )],
        };
    }
    let declared_empty = examined == 0 && parts.iter().all(|p| p.declared_empty);
    // `withEvidenceGate`
    if declared_empty && examined > 0 {
        unreachable!();
    }
    if findings > 0 || examined > 0 || declared_empty {
        return Verdict {
            examined,
            emitter: Vec::new(),
        };
    }
    Verdict {
        examined,
        emitter: vec![(
            "emitter/pass-without-evidence",
            PASS_WITHOUT_EVIDENCE.to_string(),
        )],
    }
}
