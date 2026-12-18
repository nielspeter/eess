//! eess-py's answers in its host's spelling (plan 0686, task 43, the part the reviews of tasks 97, 56 and 57
//! ask for): a finding, a refusal or a report that names one of eess-py's steps or values names it as the
//! Python builder does (`expect_missing(`, `do_not_reside_in(`), never as the plan writes it
//! (`expectMissing(`, `doNotResideIn(`); and the kernel's statement of what does not suppress an
//! unsuppressable finding names only what Python has. Only the dialect's own names are turned, each where
//! it is called, so a name the project's code quotes is left as it is written.
use crate::plan::STEPS;
use crate::targets::VALUES;
use eess_kernel::violation::UNSUPPRESSABLE;

/// The kernel's steps every builder shares, beside eess-py's own.
const SHARED: [&str; 10] = [
    "exceptHandlers",
    "andShould",
    "expectEmpty",
    "expectNonEmpty",
    "expectAllExcluded",
    "expectMissing",
    "notExist",
    "asSeverity",
    "doNotResideIn",
    "resideIn",
];

/// What an unsuppressable finding says of what does not suppress it, in Python.
pub const UNSUPPRESSABLE_IN_PYTHON: &str = "This finding cannot be suppressed: not by .warn(), not by .excluding(), and not by a `# eess-exclude` comment. Removing the rule from RULES removes it, which is not a suppression but a decision that never expires.";

/// `name` as Python spells it: `snake_case`.
fn snake(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// `text` with each of eess-py's step and value names that is called (`name(`) spelt as Python does, and
/// the kernel's statement of what does not suppress a finding in Python's terms.
#[must_use]
pub fn in_python(text: &str) -> String {
    let mut out = text.replace(UNSUPPRESSABLE, UNSUPPRESSABLE_IN_PYTHON);
    let names = STEPS
        .iter()
        .map(|step| step.name)
        .chain(VALUES.iter().map(|value| value.name))
        .chain(SHARED);
    for name in names.filter(|name| name.chars().any(|c| c.is_ascii_uppercase())) {
        let called = format!("{name}(");
        if !out.contains(&called) {
            continue;
        }
        let spelt = format!("{}(", snake(name));
        let mut turned = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find(&called) {
            // Only where the name starts a word: `isNotImport(` is not `notImport(`.
            let starts = rest[..at]
                .chars()
                .next_back()
                .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
            turned.push_str(&rest[..at]);
            turned.push_str(if starts { &spelt } else { &called });
            rest = &rest[at + called.len()..];
        }
        turned.push_str(rest);
        out = turned;
    }
    out
}

/// The findings `eess check` makes of what a Python rule file threw (the reviews of tasks 97, 56 and 57; bug
/// 0780), each about the file and none to suppress: `{"error": <words>}`, the file did not load or did not
/// give its rules; `{"config": {"subject", "message"}}`, a rule or the file's `RULES` refused by name;
/// `{"fault": {"subject", "message"}}`, the engine faulted on one rule, which is eess's to fix and leaves
/// the file's other rules judged. `total`: how many rule files the run names. `Err`: a throw that is none.
pub fn rule_file_findings(
    file: &str,
    thrown: &serde_json::Value,
    total: f64,
) -> Result<Vec<eess_kernel::Violation>, String> {
    let others = if total > 1.0 {
        " The other rule files in this run were still checked."
    } else {
        ""
    };
    let text = |value: &serde_json::Value, what: &str| {
        value
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("a thrown {what} that is not text: {value}"))
    };
    let base = file.trim_end_matches('/');
    let name = base.rsplit('/').next().unwrap_or(base);
    let finding = |element: &str, message: String, suggestion: &str| eess_kernel::Violation {
        rule: "eess: rule file".to_owned(),
        element: element.to_owned(),
        file: file.to_owned(),
        line: 1,
        message: in_python(&message),
        suggestion: Some(suggestion.to_owned()),
        bypass_filters: true,
        ..eess_kernel::Violation::default()
    };
    let ended = |message: &str| {
        let message = message.trim_end();
        if message.ends_with(['.', '!', '?']) {
            message.to_owned()
        } else {
            format!("{message}.")
        }
    };
    if let Some(error) = thrown.get("error") {
        let detail = text(error, "error")?;
        return Ok(vec![finding(
            name,
            format!(
                "This rule file could not be evaluated, so its rules enforced nothing in this run: {}{others}",
                ended(&detail)
            ),
            "Fix the error named above in this rule file: it is a fault of the rule file, not a finding about the code it checks.",
        )]);
    }
    for (key, says, fix) in [
        (
            "config",
            "is refused in this rule file, so it enforced nothing in this run",
            "Correct what the refusal names in this rule file: a rule eess cannot judge as written is refused, which no edit to the code it checks can clear.",
        ),
        (
            "fault",
            "was not judged: eess's engine faulted on it, so it enforced nothing in this run, and the file's other rules were judged",
            "This is a fault of eess's engine, not of the rule or the code it checks: report it with this message.",
        ),
    ] {
        if let Some(thrown) = thrown.get(key) {
            let subject = text(&thrown["subject"], "subject")?;
            let detail = text(&thrown["message"], "message")?;
            return Ok(vec![finding(
                &subject,
                format!("{subject} {says}: {}{others}", ended(&detail)),
                fix,
            )]);
        }
    }
    Err(format!(
        "a rule file's throw that is none eess check reads: {thrown}"
    ))
}

/// Every text of `value` (an answer of eess-py's) in Python's spelling.
pub fn answer_in_python(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::String(text) => {
            let turned = in_python(text);
            if turned != *text {
                *text = turned;
            }
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(answer_in_python),
        serde_json::Value::Object(members) => {
            for (key, member) in members.iter_mut() {
                // What names the project's own code and files is left as written.
                if !matches!(key.as_str(), "file" | "path" | "element" | "keys") {
                    answer_in_python(member);
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_called_is_spelt_as_python_does_and_nothing_else_is() {
        assert_eq!(
            in_python(
                "declare it with .expectMissing('psycopg'); resideIn('a/**') and isNotImport(x) and `notImport` stay"
            ),
            "declare it with .expect_missing('psycopg'); reside_in('a/**') and isNotImport(x) and `notImport` stay"
        );
        assert_eq!(
            in_python(&format!("cause. {UNSUPPRESSABLE}")),
            format!("cause. {UNSUPPRESSABLE_IN_PYTHON}")
        );
        let mut answer = serde_json::json!({ "file": "notImport(.py", "message": "modulesNamed('x')", "list": ["thirdParty()"] });
        answer_in_python(&mut answer);
        assert_eq!(
            answer,
            serde_json::json!({ "file": "notImport(.py", "message": "modules_named('x')", "list": ["third_party()"] })
        );
    }

    #[test]
    fn what_a_rule_file_threw_is_a_finding_of_the_file_in_python() {
        let one = |thrown: serde_json::Value, total: f64| {
            rule_file_findings("tools/eess/arch_rules.py", &thrown, total)
        };
        let error = one(serde_json::json!({ "error": "RULES holds no rule" }), 1.0).unwrap();
        assert_eq!(error.len(), 1);
        assert_eq!(error[0].rule, "eess: rule file");
        assert_eq!(error[0].element, "arch_rules.py");
        assert_eq!(error[0].file, "tools/eess/arch_rules.py");
        assert!(error[0].bypass_filters);
        assert_eq!(
            error[0].message,
            "This rule file could not be evaluated, so its rules enforced nothing in this run: RULES holds no rule."
        );
        // Of several files, the others are said to be checked; a sentence that ends is not ended twice.
        let error = one(serde_json::json!({ "error": "it raised!" }), 2.0).unwrap();
        assert!(
            error[0]
                .message
                .ends_with("it raised! The other rule files in this run were still checked."),
            "{}",
            error[0].message
        );
        let refused = one(
            serde_json::json!({ "config": { "subject": "db/one-driver", "message": "use expectMissing('x')" } }),
            1.0,
        )
        .unwrap();
        assert_eq!(refused[0].element, "db/one-driver");
        assert_eq!(
            refused[0].message,
            "db/one-driver is refused in this rule file, so it enforced nothing in this run: use expect_missing('x')."
        );
        assert!(
            refused[0]
                .suggestion
                .as_deref()
                .unwrap()
                .starts_with("Correct what the refusal names")
        );
        let fault = one(
            serde_json::json!({ "fault": { "subject": "db/one-driver", "message": "boom" } }),
            1.0,
        )
        .unwrap();
        assert!(
            fault[0].message.contains("eess's engine faulted on it"),
            "{}",
            fault[0].message
        );
        assert!(
            fault[0]
                .suggestion
                .as_deref()
                .unwrap()
                .starts_with("This is a fault of eess's engine")
        );
        // What is not text, and a throw that is none of the three, are no finding.
        assert!(one(serde_json::json!({ "error": 3 }), 1.0).is_err());
        assert!(
            one(
                serde_json::json!({ "config": { "subject": 3, "message": "m" } }),
                1.0
            )
            .is_err()
        );
        assert!(
            one(
                serde_json::json!({ "fault": { "subject": "s", "message": null } }),
                1.0
            )
            .is_err()
        );
        assert!(one(serde_json::json!({ "other": "x" }), 1.0).is_err());
        // A file named by a folder's path ending in `/` is named by its last part.
        let folder =
            rule_file_findings("tools/", &serde_json::json!({ "error": "e" }), 1.0).unwrap();
        assert_eq!(folder[0].element, "tools");
    }
}
