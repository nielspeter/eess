//! A rule file as a test's mock of eess-ts's rule loader answered for it (`loader: "mocked"` in a
//! plan; `proto/conformance/record/ts-cli-tests.mjs` writes it from what `record/setup.mjs` saw):
//! the error the loader's call rejected with (`rejected`), or the entries it resolved to (`rules`,
//! each `{ id, mocked }`). An entry is what the test wrote (an object, `null`, a primitive) and what
//! the command got from it: every call of its `violations()` and `describeRule()`, returned or
//! thrown. Nothing is run: the command does with these what it does with what a rule file gave it.
//! (`describeRule()`, which only `explain` reads, is the command line's: `cli/mocked.rs`.)
use crate::rule_file_findings::Thrown;
use eess_kernel::{CollectResult, Evidence, Violation};
use serde_json::Value;

/// Whether a plan is one a mocked loader answered.
pub fn is_mocked(plan: &serde_json::Map<String, Value>) -> bool {
    plan.get("loader").and_then(Value::as_str) == Some("mocked")
}

/// What was thrown, as the recording says it (`thrownAsData`): an `Error` of a class the CLI tells
/// apart (`ArchRuleError`, `ArchConfigError`) or any other `Error`, or a value that is not one.
pub fn thrown(t: &Value) -> Result<Thrown, String> {
    if t["error"] != true {
        return Ok(Thrown::Value(
            t["text"]
                .as_str()
                .ok_or("a thrown value with no text")?
                .to_string(),
        ));
    }
    let message = t["message"]
        .as_str()
        .ok_or("an error with no message")?
        .to_string();
    match t["class"].as_str() {
        Some("ArchRuleError") => Ok(Thrown::RuleError {
            message,
            violations: serde_json::from_value(t["violations"].clone())
                .map_err(|e| format!("the ArchRuleError's violations: {e}"))?,
        }),
        Some("ArchConfigError") => Ok(Thrown::ConfigError {
            subject: t["subject"]
                .as_str()
                .ok_or("an ArchConfigError with no subject")?
                .to_string(),
            message,
            cause: match t.get("cause") {
                None => None,
                Some(c) => Some(
                    c["message"]
                        .as_str()
                        .ok_or("an ArchConfigError whose cause is not an Error")?
                        .to_string(),
                ),
            },
        }),
        Some("Error" | "TypeError" | "RangeError" | "SyntaxError" | "ReferenceError")
            if t["name"] == t["class"] =>
        {
            Ok(Thrown::Error { message })
        }
        other => Err(format!(
            "a thrown {} named {}",
            other.unwrap_or("value of no class"),
            t["name"]
        )),
    }
}

/// The evidence keys `collectResult` sets on its array.
const EVIDENCE: [&str; 6] = [
    "examined",
    "sourceEmpty",
    "declaredEmpty",
    "notRun",
    "deadGlob",
    "undecided",
];

/// What a `violations()` returned (`receiptAsData`): its entries, and the array's own fields. With
/// a numeric `examined` it is a receipt (`hasEvidence`); with no field at all, a bare array.
fn receipt(r: &Value) -> Result<CollectResult, String> {
    if let Some(what) = r.get("notArray") {
        return Err(format!("a violations() that returned a {what}"));
    }
    let violations: Vec<Violation> = serde_json::from_value(r["violations"].clone())
        .map_err(|e| format!("the violations it returned: {e}"))?;
    let fields = r["fields"]
        .as_object()
        .ok_or("a receipt with no fields recorded")?;
    if fields.is_empty() {
        return Ok(CollectResult::bare(violations));
    }
    if let Some(key) = fields.keys().find(|k| !EVIDENCE.contains(&k.as_str())) {
        return Err(format!(
            "a receipt with the field `{key}`, which collectResult does not set"
        ));
    }
    if !fields.get("examined").is_some_and(Value::is_i64) {
        return Err("a receipt whose `examined` is not a whole number".to_string());
    }
    let evidence: Evidence = serde_json::from_value(Value::Object(fields.clone()))
        .map_err(|e| format!("the receipt's evidence: {e}"))?;
    Ok(CollectResult::new(violations, evidence))
}

/// The one call of `key` the command made of an entry: `Err` when it made none or several.
pub fn the_call<'a>(entry: &'a Value, key: &str) -> Result<&'a Value, String> {
    match entry[key].as_array().map(Vec::as_slice) {
        Some([one]) => Ok(one),
        Some(calls) => Err(format!(
            "the command called the entry's {key}() {} times in the recording",
            calls.len()
        )),
        None => Err(format!("an entry with no record of its {key}()")),
    }
}

/// What `check` and `baseline` make of an entry: `builder.violations()`, returned or thrown.
pub enum Ran {
    Returned(CollectResult),
    Threw(Thrown),
}

/// `builder.violations()` of an entry, as the command got it.
pub fn violations(entry: &Value) -> Result<Ran, String> {
    if entry["kind"] != "object" {
        return Err(format!(
            "an entry that is {}, whose violations() eess-ts calls and V8 refuses with a message this program does not say",
            entry["kind"]
        ));
    }
    let call = the_call(entry, "violations")?;
    match call.get("threw") {
        Some(t) => thrown(t).map(Ran::Threw),
        None => receipt(&call["returned"]).map(Ran::Returned),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_receipt_with_evidence_and_a_bare_array_are_told_apart() {
        let with = serde_json::json!({ "violations": [], "fields": { "examined": 1 } });
        assert!(receipt(&with).unwrap().evidence.is_some());
        let bare = serde_json::json!({ "violations": [], "fields": {} });
        assert!(receipt(&bare).unwrap().evidence.is_none());
        let odd = serde_json::json!({ "violations": [], "fields": { "examined": 1, "extra": 2 } });
        assert!(receipt(&odd).is_err());
    }

    #[test]
    fn an_error_is_read_by_its_class() {
        let e = serde_json::json!({ "error": true, "class": "TypeError", "name": "TypeError", "message": "boom" });
        assert!(matches!(thrown(&e), Ok(Thrown::Error { .. })));
        let odd = serde_json::json!({ "error": true, "class": "MyError", "name": "MyError", "message": "boom" });
        assert!(thrown(&odd).is_err());
    }
}
