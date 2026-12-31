//! `format-json.ts`: the one JSON document a run prints.
use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};
use serde_json::{Value, json};

use crate::js;
use crate::notes::{self, Note};
use crate::rows::Shown;
use crate::session::{EdgeCoverage, Suppression};
use crate::violation::{MemberWriter, Severity, Thrown, Violation};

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
        let mut said = json!({ "ruleId": c.rule_id, "file": c.file });
        if c.line > 0 {
            said["line"] = json!(c.line);
        }
        return Ok(said);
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

/// What a report writes beside its findings: the allowlists whose edges nothing tested, the findings a comment waived, and
/// what the verdict rests on ([`crate::notes`]).
#[derive(Clone, Copy, Default)]
pub struct Beside<'a> {
    pub untested: &'a [EdgeCoverage],
    pub suppressed: &'a [Suppression],
    pub notes: &'a [Note],
}

/// `formatViolationsJson(violations, reason, untested)`. `examined` is the receipt's count when the
/// violations came with one (`hasEvidence`), else `None`. A member the host holds is written by
/// `writer`; what writing it threw ends the report (finding 5759).
pub fn format_violations_json(
    violations: &[Violation],
    reason: Option<&str>,
    examined: Option<i64>,
    beside: Beside<'_>,
    writer: Option<&dyn MemberWriter>,
) -> Result<String, Thrown> {
    let shown: Vec<Shown<'_>> = violations.iter().map(Shown::Found).collect();
    format_shown_json(&shown, reason, examined, beside, writer)
}

/// [`format_violations_json`] of findings each read where it lies, the document written as it is
/// made, never a value of every finding first (finding 6184: a report of 100,000 findings made a
/// value of each, then copied them all into the document's).
pub fn format_shown_json(
    shown: &[Shown<'_>],
    reason: Option<&str>,
    examined: Option<i64>,
    beside: Beside<'_>,
    writer: Option<&dyn MemberWriter>,
) -> Result<String, Thrown> {
    // `commentSuppressed` comes before `violations` in the report, so `JSON.stringify` writes a
    // kept file (the caller's value, finding 5887) by its `toJSON('file')` before any finding's.
    let suppressed = beside.suppressed.iter();
    let suppressed = suppressed
        .map(|c| suppression_json(c, writer))
        .collect::<Result<Vec<_>, _>>()?;
    // A finding whose members the host wrote is its value, those members written there; any other
    // is written as it is read, as a row is from its columns, with no value made of it first (bug
    // 0710: a value of each finding was most of the report's time).
    let found = shown
        .iter()
        .map(|v| {
            v.found()
                .filter(|v| v.written.is_some())
                .map(|v| json_violation_with(v, writer))
                .transpose()
        })
        .collect::<Result<Vec<_>, _>>()?;
    let errors = shown
        .iter()
        .filter(|v| v.severity_or_error() == Severity::Error)
        .count();
    let document = Document {
        summary: json!({
            "total": shown.len(),
            "errors": errors,
            "warnings": shown.len() - errors,
            "reason": reason,
            "examined": examined,
        }),
        notes: notes::said(beside.notes)
            .into_iter()
            .map(|note| json!({ "text": note.whole(), "warns": note.warns }))
            .collect(),
        rules: notes::rules(beside.notes),
        untested: beside
            .untested
            .iter()
            .map(|c| json!({ "rule": c.rule, "subjects": c.subjects, "edges": c.edges }))
            .collect(),
        suppressed,
        violations: Findings {
            shown,
            found: &found,
        },
    };
    Ok(js::json_pretty_of(&document))
}

/// The report's document, written in its keys' order as `JSON.stringify` writes it.
struct Document<'a, 'v> {
    summary: Value,
    /// What the verdict rests on, where a run says any ([`crate::notes`]).
    notes: Vec<Value>,
    untested: Vec<Value>,
    suppressed: Vec<Value>,
    violations: Findings<'a, 'v>,
    /// How much each rule looked at, where a run says it.
    rules: Vec<Value>,
}

impl Serialize for Document<'_, '_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut map = s.serialize_map(None)?;
        map.serialize_entry("summary", &self.summary)?;
        if !self.notes.is_empty() {
            map.serialize_entry("notes", &self.notes)?;
        }
        map.serialize_entry("untestedAllowlists", &self.untested)?;
        map.serialize_entry("commentSuppressed", &self.suppressed)?;
        map.serialize_entry("violations", &self.violations)?;
        // Last: they are many, and a reader that cuts a long text keeps the findings.
        if !self.rules.is_empty() {
            map.serialize_entry("rules", &self.rules)?;
        }
        map.end()
    }
}

/// The findings, each its value ([`json_violation_with`]) or its row's members.
struct Findings<'a, 'v> {
    shown: &'a [Shown<'v>],
    found: &'a [Option<Value>],
}

impl Serialize for Findings<'_, '_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut seq = s.serialize_seq(Some(self.shown.len()))?;
        for (v, found) in self.shown.iter().zip(self.found) {
            match found {
                Some(value) => seq.serialize_element(value)?,
                None => seq.serialize_element(&Row(*v))?,
            }
        }
        seq.end()
    }
}

/// A row's object, or a finding's whose members the host did not write, as [`json_violation`]
/// writes a finding's: all fourteen report fields, absent ones `null`, the rule's stamps where the
/// row has none.
struct Row<'v>(Shown<'v>);

impl Serialize for Row<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let v = self.0;
        let [rule_id, because, suggestion, docs] = v.stamps();
        let located = !v.has_no_file();
        let mut map = s.serialize_map(Some(14))?;
        map.serialize_entry("rule", v.rule())?;
        map.serialize_entry("ruleId", &rule_id)?;
        map.serialize_entry("severity", v.severity_or_error().as_str())?;
        map.serialize_entry("element", v.element())?;
        map.serialize_entry("file", &located.then(|| v.file()))?;
        map.serialize_entry("line", &located.then(|| v.line()))?;
        let kind = if v.bypass_filters() {
            "configuration"
        } else {
            "violation"
        };
        map.serialize_entry("kind", kind)?;
        map.serialize_entry("message", v.message())?;
        map.serialize_entry("because", &because)?;
        map.serialize_entry("suggestion", &suggestion)?;
        map.serialize_entry("docs", &docs)?;
        map.serialize_entry("codeFrame", &v.code_frame())?;
        map.serialize_entry("measured", &v.measured().map(js::json_number))?;
        map.serialize_entry("relatedFiles", &v.related_files())?;
        map.end()
    }
}

#[cfg(test)]
mod tests {
    use super::{Row, json_violation};
    use crate::js;
    use crate::rows::Shown;
    use crate::violation::{Severity, Violation};

    /// Bug 0710: a finding whose members the host did not write is written as [`Row`] writes it,
    /// with no value made of it first; the text is [`json_violation`]'s, whole, for each shape of
    /// finding the report writes.
    #[test]
    fn a_plain_finding_is_written_as_its_value_is() {
        let plain = Violation {
            rule: "r".into(),
            element: "e".into(),
            file: "src/a.ts".into(),
            line: 3,
            message: "m \"quoted\" \u{1F600}".into(),
            ..Violation::default()
        };
        let findings = [
            plain.clone(),
            Violation {
                file: String::new(),
                line: 0,
                ..plain.clone()
            },
            Violation {
                rule_id: Some("x/y".into()),
                because: Some("b".into()),
                suggestion: Some("s".into()),
                docs: Some("d".into()),
                code_frame: Some("  1 | a\n> 2 | b".into()),
                severity: Some(Severity::Warn),
                related_files: Some(vec!["b.ts".into(), "c.ts".into()]),
                ..plain.clone()
            },
            Violation {
                measured: Some(2.5),
                ..plain.clone()
            },
            Violation {
                measured: Some(7.0),
                ..plain.clone()
            },
            Violation {
                measured: Some(f64::NAN),
                ..plain.clone()
            },
            Violation {
                bypass_filters: true,
                related_files: Some(Vec::new()),
                ..plain
            },
        ];
        for v in &findings {
            assert_eq!(
                js::json_pretty_of(&Row(Shown::Found(v))),
                js::json_pretty_of(&json_violation(v)),
                "{v:?}"
            );
        }
    }
}
