//! The findings eess-ts's command line makes about a rule file rather than about the code
//! (`packages/ts/src/cli/rule-file-findings.ts`): a rule file that could not be evaluated, one that
//! misconfigured a builder, and a location-less finding attributed to the file it came from.
use eess_kernel::Violation;

/// What a rule file threw, as `failureOrViolations` tells the cases apart.
pub enum Thrown {
    /// An `Error` that is neither of eess's own: its message.
    Error { message: String },
    /// `isArchRuleError(error)`: the findings it carries.
    RuleError {
        message: String,
        violations: Vec<Violation>,
    },
    /// `isArchConfigError(error)`: what it names as misconfigured, its message, and its cause's
    /// message when the cause is an `Error`.
    ConfigError {
        subject: String,
        message: String,
        cause: Option<String>,
    },
    /// Anything thrown that is not an `Error`, as `String(error)` writes it.
    Value(String),
}

impl Thrown {
    /// What a host hands of a throw (`thrownData`, finding 5988): `{"rule": {"message",
    /// "violations"}}` (`isArchRuleError`), `{"config": {"subject", "message", "cause"}}`
    /// (`isArchConfigError`, the cause's message or `null`), `{"error": <message>}` (any other
    /// `Error`) or `{"value": <String(error)>}`; a rule error's findings read by `violations`.
    pub fn from_host(
        given: &serde_json::Value,
        violations: impl FnOnce(&serde_json::Value) -> Result<Vec<Violation>, String>,
    ) -> Result<Self, String> {
        let text = |v: &serde_json::Value, what: &str| {
            v.as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("value-not-data: a thrown {what} that is not text"))
        };
        Ok(if let Some(rule) = given.get("rule") {
            Thrown::RuleError {
                message: text(&rule["message"], "message")?,
                violations: violations(&rule["violations"])?,
            }
        } else if let Some(config) = given.get("config") {
            Thrown::ConfigError {
                subject: text(&config["subject"], "subject")?,
                message: text(&config["message"], "message")?,
                cause: config["cause"].as_str().map(str::to_string),
            }
        } else if let Some(message) = given.get("error") {
            Thrown::Error {
                message: text(message, "message")?,
            }
        } else {
            Thrown::Value(text(&given["value"], "value")?)
        })
    }

    /// `error instanceof Error ? error.message : String(error)`.
    pub fn text(&self) -> &str {
        match self {
            Thrown::Error { message }
            | Thrown::RuleError { message, .. }
            | Thrown::ConfigError { message, .. } => message,
            Thrown::Value(text) => text,
        }
    }
}

const RULE_FILE: &str = "eess-ts: rule file";
const OTHERS: &str = " The other rule files in this run were still checked.";

/// JavaScript's white space and line terminators, which `trimEnd()` removes.
fn js_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

/// `path.basename(file)` (POSIX): the last segment, trailing slashes ignored.
fn basename(file: &str) -> &str {
    let trimmed = file.trim_end_matches('/');
    trimmed.rsplit('/').next().unwrap_or(trimmed)
}

fn others(rule_files: f64) -> &'static str {
    if rule_files > 1.0 { OTHERS } else { "" }
}

/// `attributeToRuleFile(violations, file)`: a finding with no file of its own is given the rule
/// file, at line 1.
pub fn attribute_to_rule_file(violations: Vec<Violation>, file: &str) -> Vec<Violation> {
    violations
        .into_iter()
        .map(|v| {
            if v.file.is_empty() {
                Violation {
                    file: file.to_string(),
                    line: 1,
                    ..v
                }
            } else {
                v
            }
        })
        .collect()
}

/// `ruleFileFailure(file, error, ruleFiles)`: the configuration finding for a rule file that could
/// not be evaluated.
pub fn rule_file_failure(file: &str, error: &Thrown, rule_files: f64) -> Violation {
    let raw = error.text().trim_end_matches(js_space);
    let detail = if raw.ends_with(['.', '!', '?']) {
        raw.to_string()
    } else {
        format!("{raw}.")
    };
    Violation {
        rule: RULE_FILE.to_string(),
        element: basename(file).to_string(),
        file: file.to_string(),
        line: 1,
        message: format!(
            "This rule file could not be evaluated, so its rules enforced nothing in this run: {detail}{}",
            others(rule_files)
        ),
        suggestion: Some("Fix the error named above in this rule file. If it names a builder method — for example a crossProject() with the wrong number of .side(...) calls — the rule is misconfigured rather than violated, so the fix is in the rule file and not in the code it checks.".to_string()),
        bypass_filters: true,
        ..Violation::default()
    }
}

/// `ruleFileTruncated(file, ruleFiles)`: a rule file whose loading threw a terminal's error stopped
/// there, so the rules it declares after that point never ran.
pub fn rule_file_truncated(file: &str, rule_files: f64) -> Violation {
    Violation {
        rule: RULE_FILE.to_string(),
        element: basename(file).to_string(),
        file: file.to_string(),
        line: 1,
        message: format!(
            "This rule file stopped evaluating at the finding above, so any rule declared after that point never ran and its violations are not in this report. Rules that had already run are reported normally.{}",
            others(rule_files)
        ),
        suggestion: Some("Fix the finding above, then re-run to see the rest of this file. To make the file always evaluate in full: if its rules come from a preset, pass `report: 'builders'` — e.g. `recommended(p, { report: 'builders' })` — which returns the builders instead of running them at module scope. A spread like `export default [...recommended(p)]` does NOT avoid this on its own, because the spread evaluates before the array exists. Otherwise move the rules into `export default [rule1, rule2]` and drop the terminal calls, so every rule is built before any of them runs.".to_string()),
        bypass_filters: true,
        ..Violation::default()
    }
}

/// `baselineNotApplied(file, { baseline, changed })`: a rule file that reported findings itself
/// while it loaded (a terminal run at import), so the filters a `check` run names (the baseline's
/// file, `--changed`) never reached what it printed.
pub fn baseline_not_applied(file: &str, baseline: Option<&str>, changed: bool) -> Violation {
    let mut names: Vec<String> = Vec::new();
    if let Some(baseline) = baseline {
        names.push(format!("the baseline `{}`", basename(baseline)));
    }
    if changed {
        names.push("`--changed` (diff-aware mode)".to_string());
    }
    let were = if names.len() > 1 { "were" } else { "was" };
    Violation {
        rule: "eess-ts: reporting".to_string(),
        element: basename(file).to_string(),
        file: file.to_string(),
        line: 1,
        message: format!(
            "This rule file reported findings itself, so {} {were} NOT applied to them — anything it printed reached you unfiltered, and findings you have already accepted or excluded can appear as failures. The findings the CLI collected were filtered normally, which is why the counts in this run disagree.",
            names.join(" and ")
        ),
        because: Some("A CLI-side filter can only act on findings the CLI collects. A rule file that calls its own terminal at module scope prints them first, so the run you are reading is not the run the filter describes.".to_string()),
        suggestion: Some("Move this file's rules into `export default [rule1, rule2]` and drop the terminal calls — an array export hands every rule to the CLI, which then owns reporting and applies every filter to all of it. If the rules come from a preset, pass `report: 'builders'` instead — e.g. `recommended(p, { report: 'builders' })` — which returns the builders rather than running them. `eess-ts init` scaffolds both forms correctly.".to_string()),
        bypass_filters: true,
        ..Violation::default()
    }
}

/// A refusal that says its own remedy, on a line of its own that starts `Fix: ` (a project with a
/// source file that cannot be read, bug 0910): the message without that line, and the remedy. The rule
/// file is not at fault then, and an edit to it would not clear the finding.
fn own_remedy(message: &str) -> Option<(String, &str)> {
    let (before, rest) = message.split_once("\nFix: ")?;
    let (remedy, after) = rest.split_once('\n').unwrap_or((rest, ""));
    Some((format!("{before}\n{after}").trim_end().to_string(), remedy))
}

/// `ruleFileMisconfigured(file, error, ruleFiles)`: a builder the rule file misconfigured, named.
fn rule_file_misconfigured(
    file: &str,
    subject: &str,
    message: &str,
    cause: Option<&str>,
    rule_files: f64,
) -> Violation {
    let detail = match cause {
        Some(cause) if !message.contains(cause) => format!("{message} ({cause})"),
        _ => message.to_string(),
    };
    let (message, suggestion) = match own_remedy(&detail) {
        Some((said, remedy)) => (
            format!("{subject} could not be judged, so it enforced nothing in this run: {said}"),
            remedy.to_string(),
        ),
        None => (
            format!(
                "{subject} is misconfigured in this rule file, so its rules enforced nothing in this run: {detail}"
            ),
            format!(
                "Fix the call to {subject} in this rule file. This is a fault in how the rule was configured, not a finding about the code under test — editing the code cannot clear it."
            ),
        ),
    };
    Violation {
        rule: RULE_FILE.to_string(),
        element: subject.to_string(),
        file: file.to_string(),
        line: 1,
        message: format!("{message}{}", others(rule_files)),
        suggestion: Some(suggestion),
        bypass_filters: true,
        ..Violation::default()
    }
}

/// `failureOrViolations(file, error, ruleFiles)`: a rule error's own findings, else one
/// configuration finding naming the file (or the misconfigured builder).
pub fn failure_or_violations(file: &str, error: &Thrown, rule_files: f64) -> Vec<Violation> {
    match error {
        Thrown::RuleError { violations, .. } => violations.clone(),
        Thrown::ConfigError {
            subject,
            message,
            cause,
        } => vec![rule_file_misconfigured(
            file,
            subject,
            message,
            cause.as_deref(),
            rule_files,
        )],
        other => vec![rule_file_failure(file, other, rule_files)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_ending_in_punctuation_is_not_given_another_stop() {
        let error = Thrown::Error {
            message: "got 1 side. \n".to_string(),
        };
        let v = rule_file_failure("rules/a.rules.ts", &error, 2.0);
        assert!(
            v.message
                .ends_with(": got 1 side. The other rule files in this run were still checked.")
        );
        assert_eq!(v.element, "a.rules.ts");
        assert_eq!(v.line, 1);
    }

    #[test]
    fn a_config_error_names_its_subject_and_a_new_cause() {
        let error = Thrown::ConfigError {
            subject: "requireGraphQL".to_string(),
            message: "graphql failed to load".to_string(),
            cause: Some("boom".to_string()),
        };
        let v = failure_or_violations("r.ts", &error, 1.0);
        assert_eq!(v[0].element, "requireGraphQL");
        assert!(v[0].message.ends_with(": graphql failed to load (boom)"));
    }

    /// Bug 0910: a refusal that says what to do is reported with that as its `Fix:`, not with an edit
    /// to the rule file, which is not at fault.
    #[test]
    fn a_refusal_that_says_its_own_remedy_is_reported_with_it() {
        let error = Thrown::ConfigError {
            subject: "no-eval".to_string(),
            message: "declined: /p/a.ts cannot be read\nFix: let it be read.\nNo other engine."
                .to_string(),
            cause: None,
        };
        let v = &failure_or_violations("r.ts", &error, 2.0)[0];
        assert_eq!(
            v.message,
            "no-eval could not be judged, so it enforced nothing in this run: declined: /p/a.ts cannot be read\nNo other engine. The other rule files in this run were still checked."
        );
        assert_eq!(v.suggestion.as_deref(), Some("let it be read."));
        assert!(v.bypass_filters);
    }

    #[test]
    fn only_a_finding_with_no_file_is_attributed() {
        let none = Violation::default();
        let some = Violation {
            file: "/src/a.ts".to_string(),
            line: 42,
            ..Violation::default()
        };
        let out = attribute_to_rule_file(vec![none, some], "rules/arch.rules.ts");
        assert_eq!(
            (out[0].file.as_str(), out[0].line),
            ("rules/arch.rules.ts", 1)
        );
        assert_eq!((out[1].file.as_str(), out[1].line), ("/src/a.ts", 42));
    }
}
