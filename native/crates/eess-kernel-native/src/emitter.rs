//! `emitter-findings.ts`: what the emitter itself reports when a verdict arrives without evidence.
use crate::violation::{UNSUPPRESSABLE, Violation};
use crate::words::{Language, TYPESCRIPT, Words};

pub const EMITTER_NO_RECEIPT: &str = "emitter/no-receipt";
pub const EMITTER_PASS_WITHOUT_EVIDENCE: &str = "emitter/pass-without-evidence";
pub const EMITTER_EXPIRED_DECLARATION: &str = "emitter/expired-declaration";
pub const EMITTER_CONTRADICTORY_EVIDENCE: &str = "emitter/contradictory-evidence";
pub const EMITTER_SOURCE_EMPTY: &str = "emitter/source-empty";

pub const EMITTER_IDS: [&str; 5] = [
    EMITTER_NO_RECEIPT,
    EMITTER_PASS_WITHOUT_EVIDENCE,
    EMITTER_EXPIRED_DECLARATION,
    EMITTER_CONTRADICTORY_EVIDENCE,
    EMITTER_SOURCE_EMPTY,
];

/// `isEmitterFinding`
pub fn is_emitter_finding(violation: &Violation) -> bool {
    EMITTER_IDS.contains(&violation.rule_id.as_deref().unwrap_or(&violation.rule))
}

fn emitter_finding(rule_id: &str, message: String) -> Violation {
    Violation {
        rule: rule_id.to_string(),
        rule_id: Some(rule_id.to_string()),
        element: rule_id.to_string(),
        suggestion: Some(format!("{message} {UNSUPPRESSABLE}")),
        message,
        bypass_filters: true,
        // `emitterFinding`'s keys (`emitter-findings.ts`, finding 4357).
        keys: Some(vec![
            "rule",
            "ruleId",
            "element",
            "file",
            "line",
            "message",
            "suggestion",
            "bypassFilters",
        ]),
        ..Violation::default()
    }
}

/// `finding`, one of the emitters', said in the words of the rule's host: its fix is its message and what does not
/// suppress it, which each host has its own ways of (plan 0686, task 43), as each has its own names for what a verdict
/// over nothing is told to do (task 114).
pub fn said_in(words: &Words, finding: Violation) -> Violation {
    let message = match finding.rule_id.as_deref() {
        Some(EMITTER_PASS_WITHOUT_EVIDENCE) => pass_without_evidence(words),
        Some(EMITTER_SOURCE_EMPTY) => source_empty(words),
        _ => finding.message,
    };
    Violation {
        suggestion: Some(format!("{message} {}", words.unsuppressable())),
        message,
        ..finding
    }
}

fn source_empty(words: &Words) -> String {
    let (loaded, configuration) = match words.language() {
        Language::TypeScript => ("an unreadable config", "the tsconfig"),
        Language::Python => (words.configuration(), "its roots"),
    };
    format!(
        "this verdict reports success over a source that loaded zero units before any selection ran — an empty project, {loaded}, or a glob resolving to nothing. This outranks any declaration: declaring the emptiness cannot make an absent source into evidence. Fix the source configuration — the project, {configuration}, or the glob — not the declaration."
    )
}

fn pass_without_evidence(words: &Words) -> String {
    let declared = match words.language() {
        Language::TypeScript => "declare it on the receipt: collectResult(violations, { examined, declaredEmpty: true }), or .expectEmpty() on a builder".to_string(),
        Language::Python => format!(
            "declare it: {} where it is called, or .{}() on a rule",
            words.option("expectEmpty", words.yes()),
            words.step("expectEmpty")
        ),
    };
    format!(
        "this verdict reports success over zero examined units: the loop reached its assertion no times, so nothing was checked and the pass certifies nothing. Widen the selection, or — if the set is legitimately empty — {declared}. The declaration expires the day the subject appears, which is why it is not a mute button. Do not suppress this."
    )
}

pub fn source_empty_violation() -> Violation {
    emitter_finding(EMITTER_SOURCE_EMPTY, source_empty(&TYPESCRIPT))
}

pub fn no_receipt_violation() -> Violation {
    emitter_finding(EMITTER_NO_RECEIPT, "this verdict arrived with no evidence of what was examined, so eess cannot tell a clean run from a loop that never ran. Hand the emitter what the pipeline minted — a builder's violations(), or a preset's result — rather than an array assembled by hand. If you are writing the builder: return collectResult(violations, { examined }) instead of a plain array, where `examined` is how many units you actually looked at. If you are combining builders, use mergeCollectResults([...]).".to_string())
}

pub fn pass_without_evidence_violation() -> Violation {
    emitter_finding(
        EMITTER_PASS_WITHOUT_EVIDENCE,
        pass_without_evidence(&TYPESCRIPT),
    )
}

/// `checkAll([])` (eess-ts's `check-all.ts`): the empty run's pass-without-evidence finding, with the
/// remedy a `checkAll` caller can act on (no preset and no builder to declare it on at that door).
pub fn check_all_empty_violation() -> Violation {
    Violation {
        message: "checkAll() was called with no rules, so this run examined nothing and cannot report a pass. Pass the rules you meant to check. If the array is computed — a preset in `report: 'builders'` mode, say — the emptiness is upstream, and the preset is where it has to be declared or fixed; there is no declaration form at this door.".to_string(),
        suggestion: Some(format!(
            "Pass the rules you meant to check. If the array is computed and legitimately empty, declare that where it is built — skipping the checkAll() call instead removes the check rather than satisfying it. {UNSUPPRESSABLE}"
        )),
        ..emitter_finding(EMITTER_PASS_WITHOUT_EVIDENCE, String::new())
    }
}

pub fn expired_declaration_violation(examined: i64) -> Violation {
    emitter_finding(
        EMITTER_EXPIRED_DECLARATION,
        format!(
            "this verdict was declared empty but examined {examined} unit(s) — the declaration has expired. If the set legitimately grew past empty, remove the declaration; the violations above (if any) still stand."
        ),
    )
}

/// Which flag the evidence contradicts.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    NotRun,
    SourceEmpty,
}

pub fn contradictory_evidence_violation(examined: i64, violations: usize, flag: Flag) -> Violation {
    let (claim, why, remedy) = match flag {
        Flag::NotRun => (
            "is marked as never having run",
            "a rule that did not run can have neither",
            "Drop the notRun flag if the rule ran, or drop the evidence if it did not; notRun exists for a rule turned off, not for one whose result you want quiet.",
        ),
        Flag::SourceEmpty => (
            "is marked as having loaded no source at all",
            "a source that loaded nothing can yield neither",
            "Drop the sourceEmpty flag if the source loaded, or drop the evidence if it did not; sourceEmpty describes an instrument that read nothing, not a result you want quiet.",
        ),
    };
    emitter_finding(
        EMITTER_CONTRADICTORY_EVIDENCE,
        format!(
            "this verdict {claim}, but examined {examined} unit(s) and carries {violations} violation(s) — {why}. {remedy}"
        ),
    )
}
