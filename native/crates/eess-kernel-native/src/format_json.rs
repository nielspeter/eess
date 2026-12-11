//! `format-json.ts`: the one JSON document a run prints.
use serde_json::{Value, json};

use crate::js;
use crate::session::{EdgeCoverage, Suppression};
use crate::violation::{MemberWriter, Thrown, Violation};

/// One violation with all fourteen report fields, absent ones `null`.
pub fn json_violation(v: &Violation) -> Value {
    let text = |t: &Option<String>| t.clone().map_or(Value::Null, Value::String);
    let mut out = json!({
        "rule": v.rule,
        "ruleId": text(&v.rule_id),
        "severity": v.severity_or_error().as_str(),
        "element": v.element,
        "file": if v.has_no_file() { Value::Null } else { Value::String(v.file.clone()) },
        "line": if v.has_no_file() { Value::Null } else { Value::from(v.line) },
        "kind": if v.bypass_filters { "configuration" } else { "violation" },
        "message": v.message,
        "because": text(&v.because),
        "suggestion": text(&v.suggestion),
        "docs": text(&v.docs),
        "codeFrame": text(&v.code_frame),
        "measured": v.measured.map_or(Value::Null, js::json_number),
        "relatedFiles": v.related_files.clone().map_or(Value::Null, |f| json!(f)),
    });
    // Each member as `JSON.stringify` writes the host's object (finding 5735): one it leaves out
    // (`undefined`) is not written. One the host holds is written by [`json_violation_with`].
    if let (Some(written), Value::Object(o)) = (&v.written, &mut out) {
        for (key, member) in &written.members {
            if (*key == "line" && v.has_no_file()) || member.held.is_some() {
                continue;
            }
            match &member.json {
                Ok(Some(value)) => {
                    o.insert((*key).to_string(), value.clone());
                }
                Ok(None) => {
                    o.shift_remove(*key);
                }
                Err(_) => {}
            }
        }
    }
    out
}

/// [`json_violation`], each member the host holds written by `writer` as `JSON.stringify` reaches
/// it (`toJSON(key)`, in the report's order of keys, finding 5758), or what that threw.
pub fn json_violation_with(
    v: &Violation,
    writer: Option<&dyn MemberWriter>,
) -> Result<Value, Thrown> {
    let mut out = json_violation(v);
    let Value::Object(o) = &mut out else {
        return Ok(out);
    };
    for key in ["element", "file", "line", "message"] {
        if matches!(key, "file" | "line") && v.has_no_file() {
            continue;
        }
        let held = v
            .written
            .as_ref()
            .and_then(|w| w.member(key))
            .is_some_and(|m| m.held.is_some());
        match v.member_json(key, writer).filter(|_| held) {
            Some(Ok(Some(value))) => {
                o.insert(key.to_string(), value);
            }
            Some(Ok(None)) => {
                o.shift_remove(key);
            }
            Some(Err(thrown)) => return Err(thrown),
            None => {}
        }
    }
    Ok(out)
}

/// `{ ruleId, file }` of one of the run's comment suppressions: a `file` the host keeps written by
/// `writer` (`toJSON('file')`, left out where it writes none), as stock's report writes the caller's
/// value (finding 5887).
fn suppression_json(c: &Suppression, writer: Option<&dyn MemberWriter>) -> Result<Value, Thrown> {
    let Some(kept) = crate::session::kept_file_place(&c.file) else {
        return Ok(json!({ "ruleId": c.rule_id, "file": c.file }));
    };
    let written = writer
        .ok_or_else(crate::violation::unheld)?
        .kept_json(kept, "file")?;
    let mut o = serde_json::Map::new();
    o.insert("ruleId".into(), json!(c.rule_id));
    if let Some(file) = written {
        o.insert("file".into(), file);
    }
    Ok(Value::Object(o))
}

/// `formatViolationsJson(violations, reason, untested)`. `examined` is the receipt's count when the
/// violations came with one (`hasEvidence`), else `None`. A member the host holds is written by
/// `writer`; what writing it threw ends the report (finding 5759).
pub fn format_violations_json(
    violations: &[Violation],
    reason: Option<&str>,
    examined: Option<i64>,
    untested: &[EdgeCoverage],
    suppressed: &[Suppression],
    writer: Option<&dyn MemberWriter>,
) -> Result<String, Thrown> {
    // `commentSuppressed` comes before `violations` in the report, so `JSON.stringify` writes a
    // kept file (the caller's value, finding 5887) by its `toJSON('file')` before any finding's.
    let suppressed = suppressed
        .iter()
        .map(|c| suppression_json(c, writer))
        .collect::<Result<Vec<_>, _>>()?;
    let written = violations
        .iter()
        .map(|v| json_violation_with(v, writer))
        .collect::<Result<Vec<_>, _>>()?;
    let errors = violations.iter().filter(|v| v.is_error()).count();
    let output = json!({
        "summary": {
            "total": violations.len(),
            "errors": errors,
            "warnings": violations.len() - errors,
            "reason": reason,
            "examined": examined,
        },
        "untestedAllowlists": untested.iter().map(|c| json!({ "rule": c.rule, "subjects": c.subjects, "edges": c.edges })).collect::<Vec<_>>(),
        "commentSuppressed": suppressed,
        "violations": written,
    });
    Ok(js::json_pretty(&output))
}
