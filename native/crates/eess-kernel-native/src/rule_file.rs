//! The findings a command makes about a rule file rather than about the code it checks
//! (`packages/ts/src/cli/rule-file-findings.ts`): one that could not be evaluated, one that
//! misconfigured a builder, one that stopped at what it found while it loaded, one that printed
//! findings no filter reached, one that contributed no rules, and a finding with no file of its own
//! attributed to the rule file it came from.
//!
//! One owner for every host (plan 0686, task 101): the sentences are chosen by the language the rule
//! file is written in ([`Language`]), so what eess-ts's users read is what eess-ts said, byte for byte,
//! and a Python author is told what to write in Python. The rule a finding is filed under is the
//! command's (`eess-ts: rule file`, `eess: rule file`).
use crate::paths;
use crate::violation::Violation;
use crate::words::Language;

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
    /// The engine faulted on one rule (`subject`), which is eess's to fix and leaves the file's
    /// other rules judged: a host that tells it apart from the rule file's own fault hands it so
    /// (eess's Python command).
    Fault { subject: String, message: String },
    /// Anything thrown that is not an `Error`, as `String(error)` writes it.
    Value(String),
}

impl Thrown {
    /// What a host hands of a throw (`thrownData`, finding 5988): `{"rule": {"message",
    /// "violations"}}` (`isArchRuleError`), `{"config": {"subject", "message", "cause"}}`
    /// (`isArchConfigError`, the cause's message or `null`), `{"fault": {"subject", "message"}}`,
    /// `{"error": <message>}` (any other `Error`) or `{"value": <String(error)>}`; a rule error's
    /// findings read by `violations`.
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
        } else if let Some(fault) = given.get("fault") {
            Thrown::Fault {
                subject: text(&fault["subject"], "subject")?,
                message: text(&fault["message"], "message")?,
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
            | Thrown::ConfigError { message, .. }
            | Thrown::Fault { message, .. } => message,
            Thrown::Value(text) => text,
        }
    }
}

/// The line of its rule file a host says a throw is about (`{"line": <n>}` beside what was thrown),
/// where it says one a finding can hold; else the file's first.
pub fn line_of(given: &serde_json::Value) -> u32 {
    let line = given.get("line").and_then(serde_json::Value::as_u64);
    line.and_then(|line| u32::try_from(line).ok()).unwrap_or(1)
}

/// Where a throw was met: the rule file, the line of it the finding opens at, and how many rule
/// files the run names.
#[derive(Clone, Copy, Debug)]
pub struct Met<'a> {
    pub file: &'a str,
    pub line: u32,
    pub rule_files: f64,
}

impl<'a> Met<'a> {
    /// A throw about the rule file as a whole: at its first line.
    pub fn at_first_line(file: &'a str, rule_files: f64) -> Self {
        Met {
            file,
            line: 1,
            rule_files,
        }
    }
}

/// Who says a rule file's findings: the command they are filed under, and the language its rule
/// files are written in, whose words say what to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command<'a> {
    pub tool: &'a str,
    pub language: Language,
}

/// The filters a `check` run names (`--baseline <file>`, `--changed`), which a rule file that
/// printed its own findings while it loaded escaped.
#[derive(Clone, Copy, Debug, Default)]
pub struct Filters<'a> {
    pub baseline: Option<&'a str>,
    pub changed: bool,
}

const OTHERS: &str = " The other rule files in this run were still checked.";

/// What a finding about a rule file itself is filed under, after the command's name.
const RULE_FILE: &str = ": rule file";
/// What the finding of a rule file that stopped says first ([`Command::truncated`]).
const STOPPED: &str = "This rule file stopped ";

/// Whether `v` is about a rule file itself, which did not give the run every rule it holds: which they are is not known.
pub(crate) fn is_of_a_rule_file(v: &Violation) -> bool {
    v.bypass_filters && v.rule_id.is_none() && v.rule.ends_with(RULE_FILE)
}

/// Whether `v` says that a rule file stopped at the finding above it ([`Command::truncated`]).
pub(crate) fn says_it_stopped(v: &Violation) -> bool {
    is_of_a_rule_file(v) && v.message.starts_with(STOPPED)
}

/// JavaScript's white space and line terminators, which `trimEnd()` removes.
fn js_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

fn others(rule_files: f64) -> &'static str {
    if rule_files > 1.0 { OTHERS } else { "" }
}

/// `text` as a sentence that ends: with a stop, where it has no end of its own.
fn ended(text: &str) -> String {
    if text.ends_with(['.', '!', '?']) {
        text.to_string()
    } else {
        format!("{text}.")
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

/// The reason a rule is refused by where its project holds a file nobody could read, as a refusal names it.
const SOURCE_FILE_NOT_READ: &str = " (source-file-not-read): ";

/// Of the rules of a run refused because their project holds a file nobody could read, the first says which
/// file, where and what to do, and each one after it names the first: with a rule for each of them, a run of
/// fifty said fifty times what one mend clears (bug 1163). Each stays a finding of its own, so the counts are
/// the rules'.
pub fn said_once(found: &mut [(String, crate::cli::RuleFile)]) {
    let mut said: Vec<(String, Option<String>, String)> = Vec::new();
    let refused = found.iter_mut().filter_map(|(_, file)| match file {
        crate::cli::RuleFile::Loaded(builders) => Some(builders),
        crate::cli::RuleFile::Failed(_) => None,
    });
    for finding in refused.flatten().filter_map(|b| b.as_mut().err()).flatten() {
        let Some((rule, why)) = finding.message.split_once(SOURCE_FILE_NOT_READ) else {
            continue;
        };
        let Some((subject, _)) = rule.split_once(" could not be judged, ") else {
            continue;
        };
        let first = said
            .iter()
            .find(|(reason, remedy, _)| reason == why && *remedy == finding.suggestion);
        match first {
            None => said.push((
                why.to_string(),
                finding.suggestion.clone(),
                subject.to_string(),
            )),
            Some((_, _, first)) => {
                finding.message = format!(
                    "{subject} could not be judged either, so it enforced nothing in this run, for the reason said above of {first}."
                );
                finding.suggestion = Some(format!("do what is said above of {first}."));
            }
        }
    }
}

/// `attributeToRuleFile(violations, file)`: a finding with no file of its own is given the rule
/// file, at line 1.
pub fn attribute_to_rule_file(violations: Vec<Violation>, file: &str) -> Vec<Violation> {
    violations
        .into_iter()
        .map(|mut v| {
            if v.file.is_empty() {
                v.file = file.to_string();
                v.line = 1;
            }
            v
        })
        .collect()
}

impl Command<'_> {
    /// A finding about the rule file itself, which no filter suppresses.
    fn finding(&self, met: &Met, element: &str, message: String, suggestion: String) -> Violation {
        Violation {
            rule: format!("{}{RULE_FILE}", self.tool),
            element: element.to_string(),
            file: met.file.to_string(),
            line: met.line,
            message,
            suggestion: Some(suggestion),
            bypass_filters: true,
            ..Violation::default()
        }
    }

    /// `ruleFileContributedNoRules`
    pub fn contributed_no_rules(&self, file: &str) -> Violation {
        let suggestion = match self.language {
            Language::TypeScript => {
                "Check what this file's default export actually contains. The usual cause is a preset spread without `report: 'builders'` — `export default [...recommended(p)]` spreads the preset's RESULT, which on a codebase with no violations is an empty array. Use `recommended(p, { report: 'builders' })`. If the file is deliberately empty, delete it rather than leaving a rule file that enforces nothing."
            }
            Language::Python => {
                "Check what this file's `RULES` holds once the file has run. The usual cause is a list built from a call that gave none, or one filtered down to nothing: hold the rules themselves, `RULES = [rule1, rule2]`. If the file is deliberately empty, delete it rather than leaving a rule file that enforces nothing."
            }
        };
        Violation {
            because: Some("A gate that checks nothing cannot fail, and a passing build is only evidence if something was actually examined.".to_string()),
            ..self.finding(
                &Met::at_first_line(file, 1.0),
                paths::basename(file),
                "This rule file loaded without error but contributed no rules, so it enforced nothing in this run. A green result here would mean \"every rule passed\" when what happened is \"there were no rules\".".to_string(),
                suggestion.to_string(),
            )
        }
    }

    /// `ruleFileFailure(file, error, ruleFiles)`: the configuration finding for a rule file that could
    /// not be evaluated.
    pub fn failure(&self, met: &Met, error: &Thrown) -> Violation {
        // Each language's own white space ends what its error says.
        let raw = match self.language {
            Language::TypeScript => error.text().trim_end_matches(js_space),
            Language::Python => error.text().trim_end(),
        };
        let detail = ended(raw);
        let suggestion = match self.language {
            Language::TypeScript => {
                "Fix the error named above in this rule file. If it names a builder method — for example a crossProject() with the wrong number of .side(...) calls — the rule is misconfigured rather than violated, so the fix is in the rule file and not in the code it checks."
            }
            Language::Python => {
                "Fix the error named above in this rule file: it is a fault of the rule file, not a finding about the code it checks."
            }
        };
        self.finding(
            met,
            paths::basename(met.file),
            format!(
                "This rule file could not be evaluated, so its rules enforced nothing in this run: {detail}{}",
                others(met.rule_files)
            ),
            suggestion.to_string(),
        )
    }

    /// `ruleFileTruncated(file, ruleFiles)`: a rule file whose loading threw a terminal's error stopped
    /// there, so the rules it declares after that point never ran.
    pub fn truncated(&self, met: &Met) -> Violation {
        let others = others(met.rule_files);
        let (message, suggestion) = match self.language {
            Language::TypeScript => (
                format!(
                    "{STOPPED}evaluating at the finding above, so any rule declared after that point never ran and its violations are not in this report. Rules that had already run are reported normally.{}",
                    others
                ),
                "Fix the finding above, then re-run to see the rest of this file. To make the file always evaluate in full: if its rules come from a preset, pass `report: 'builders'` — e.g. `recommended(p, { report: 'builders' })` — which returns the builders instead of running them at module scope. A spread like `export default [...recommended(p)]` does NOT avoid this on its own, because the spread evaluates before the array exists. Otherwise move the rules into `export default [rule1, rule2]` and drop the terminal calls, so every rule is built before any of them runs.",
            ),
            Language::Python => (
                format!(
                    "{STOPPED}at what is found above: nothing after that call ran, and no rule in its RULES was judged, so what they find is not in this report.{others}"
                ),
                "Clear what is found above, then run again to see the rest of this file. To have its rules judged whatever else is found: hold each in `RULES = [rule1, rule2]` and leave out its `.check()`, for `eess check` judges what RULES holds. A preset is judged where it is called, so call it in a test of its own, or in another rule file.",
            ),
        };
        self.finding(
            met,
            paths::basename(met.file),
            message,
            suggestion.to_string(),
        )
    }

    /// `baselineNotApplied(file, { baseline, changed })`: a rule file that reported findings itself
    /// while it loaded (a terminal run at import), so the filters a `check` run names (the baseline's
    /// file, `--changed`) never reached what it printed.
    pub fn baseline_not_applied(
        &self,
        file: &str,
        baseline: Option<&str>,
        changed: bool,
    ) -> Violation {
        let mut names: Vec<String> = Vec::new();
        if let Some(baseline) = baseline {
            names.push(format!("the baseline `{}`", paths::basename(baseline)));
        }
        if changed {
            names.push("`--changed` (diff-aware mode)".to_string());
        }
        let were = if names.len() > 1 { "were" } else { "was" };
        let suggestion = match self.language {
            Language::TypeScript => {
                "Move this file's rules into `export default [rule1, rule2]` and drop the terminal calls — an array export hands every rule to the CLI, which then owns reporting and applies every filter to all of it. If the rules come from a preset, pass `report: 'builders'` instead — e.g. `recommended(p, { report: 'builders' })` — which returns the builders rather than running them. `eess-ts init` scaffolds both forms correctly."
            }
            Language::Python => {
                "Hold this file's rules in `RULES = [rule1, rule2]` and leave out each `.check()`: the command then judges every rule, owns the report and applies every filter to all of it. A preset is judged where it is called, so call it in a test of its own, or in another rule file."
            }
        };
        Violation {
            rule: format!("{}: reporting", self.tool),
            because: Some("A CLI-side filter can only act on findings the CLI collects. A rule file that calls its own terminal at module scope prints them first, so the run you are reading is not the run the filter describes.".to_string()),
            ..self.finding(
                &Met::at_first_line(file, 1.0),
                paths::basename(file),
                format!(
                    "This rule file reported findings itself, so {} {were} NOT applied to them — anything it printed reached you unfiltered, and findings you have already accepted or excluded can appear as failures. The findings the CLI collected were filtered normally, which is why the counts in this run disagree.",
                    names.join(" and ")
                ),
                suggestion.to_string(),
            )
        }
    }

    /// `ruleFileMisconfigured(file, error, ruleFiles)`: a builder the rule file misconfigured, named.
    fn misconfigured(
        &self,
        met: &Met,
        subject: &str,
        message: &str,
        cause: Option<&str>,
    ) -> Violation {
        let detail = match cause {
            Some(cause) if !message.contains(cause) => format!("{message} ({cause})"),
            _ => message.to_string(),
        };
        let others = others(met.rule_files);
        let (message, suggestion) = match self.language {
            Language::TypeScript => match own_remedy(&detail) {
                Some((said, remedy)) => (
                    format!(
                        "{subject} could not be judged, so it enforced nothing in this run: {said}{others}"
                    ),
                    remedy.to_string(),
                ),
                None => (
                    format!(
                        "{subject} is misconfigured in this rule file, so its rules enforced nothing in this run: {detail}{others}"
                    ),
                    format!(
                        "Fix the call to {subject} in this rule file. This is a fault in how the rule was configured, not a finding about the code under test — editing the code cannot clear it."
                    ),
                ),
            },
            Language::Python => (
                format!(
                    "{subject} is refused in this rule file, so it enforced nothing in this run: {}{others}",
                    ended(detail.trim_end())
                ),
                "Correct what the refusal names in this rule file: a rule eess cannot judge as written is refused, which no edit to the code it checks can clear.".to_string(),
            ),
        };
        self.finding(met, subject, message, suggestion)
    }

    /// The engine faulted on the rule `subject`: no fault of the rule file or of the code it checks.
    fn faulted(&self, met: &Met, subject: &str, message: &str) -> Violation {
        self.finding(
            met,
            subject,
            format!(
                "{subject} was not judged: eess's engine faulted on it, so it enforced nothing in this run, and the file's other rules were judged: {}{}",
                ended(message.trim_end()),
                others(met.rule_files)
            ),
            "This is a fault of eess's engine, not of the rule or the code it checks: report it with this message.".to_string(),
        )
    }

    /// What a `check` makes of a rule file whose load threw: [`Command::failure_or_violations`],
    /// and for a rule error, that the file stopped there ([`Command::truncated`]) and, where the run
    /// filters and the file wrote findings a filter would have read (`leaked`), that the filters
    /// missed them ([`Command::baseline_not_applied`]).
    pub fn load_threw(
        &self,
        met: &Met,
        error: &Thrown,
        leaked: bool,
        filters: &Filters,
    ) -> Vec<Violation> {
        let mut out = self.failure_or_violations(met, error);
        if let Thrown::RuleError { violations, .. } = error {
            out.push(self.truncated(met));
            let printed_unfiltered = violations.iter().any(|v| !v.bypass_filters);
            let filtering = filters.baseline.is_some() || filters.changed;
            if filtering && printed_unfiltered && leaked {
                out.push(self.baseline_not_applied(met.file, filters.baseline, filters.changed));
            }
        }
        out
    }

    /// `failureOrViolations(file, error, ruleFiles)`: a rule error's own findings, else one
    /// configuration finding naming the file (or the misconfigured builder). The one place where the
    /// language decides more than words, because the hosts hand over different things: a Python
    /// rule error's findings are what a preset or a rule's `.check()` found as the file loaded, so
    /// one with no file of its own is the rule file's and is attributed here; eess-ts's command
    /// attributes its own where it gathers them (not aligned on purpose: plan 0686, task 101).
    pub fn failure_or_violations(&self, met: &Met, error: &Thrown) -> Vec<Violation> {
        match error {
            Thrown::RuleError { violations, .. } => match self.language {
                Language::TypeScript => violations.clone(),
                Language::Python => attribute_to_rule_file(violations.clone(), met.file),
            },
            Thrown::ConfigError {
                subject,
                message,
                cause,
            } => vec![self.misconfigured(met, subject, message, cause.as_deref())],
            Thrown::Fault { subject, message } => vec![self.faulted(met, subject, message)],
            other => vec![self.failure(met, other)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EESS_TS: Command<'static> = Command {
        tool: "eess-ts",
        language: Language::TypeScript,
    };
    const EESS: Command<'static> = Command {
        tool: "eess",
        language: Language::Python,
    };

    fn first(file: &str, rule_files: f64) -> Met<'_> {
        Met::at_first_line(file, rule_files)
    }

    #[test]
    fn a_message_ending_in_punctuation_is_not_given_another_stop() {
        let error = Thrown::Error {
            message: "got 1 side. \n".to_string(),
        };
        let v = EESS_TS.failure(&first("rules/a.rules.ts", 2.0), &error);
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
        let v = EESS_TS.failure_or_violations(&first("r.ts", 1.0), &error);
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
        let v = &EESS_TS.failure_or_violations(&first("r.ts", 2.0), &error)[0];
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

    /// `ruleFileContributedNoRules`: located at the file, line 1, and not baselinable.
    #[test]
    fn a_rule_file_that_contributed_no_rules_is_located_at_it_and_bypasses_filters() {
        let v = EESS_TS.contributed_no_rules("arch/rules.ts");
        assert_eq!(v.rule, "eess-ts: rule file");
        assert_eq!(v.element, "rules.ts");
        assert_eq!((v.file.as_str(), v.line), ("arch/rules.ts", 1));
        assert!(
            v.message
                .starts_with("This rule file loaded without error but contributed no rules")
        );
        assert!(
            v.because
                .as_deref()
                .is_some_and(|b| b.starts_with("A gate that checks nothing"))
        );
        assert!(
            v.suggestion
                .as_deref()
                .is_some_and(|s| s.starts_with("Check what this file's default export"))
        );
        assert!(v.bypass_filters);
    }

    /// What a host hands of a throw, read as each kind; what is not text, and a throw that is none
    /// of the kinds, are no finding.
    fn read(given: serde_json::Value) -> Result<Thrown, String> {
        Thrown::from_host(&given, |list| {
            let files = list.as_array().ok_or("no list")?;
            Ok(files
                .iter()
                .map(|file| Violation {
                    file: file.as_str().unwrap_or_default().to_owned(),
                    line: 5,
                    ..Violation::default()
                })
                .collect())
        })
    }

    #[test]
    fn a_throw_is_read_as_its_kind_or_refused() {
        use serde_json::json;
        for (given, text) in [
            (
                json!({ "rule": { "message": "found", "violations": [] } }),
                "found",
            ),
            (
                json!({ "config": { "subject": "s", "message": "refused", "cause": null } }),
                "refused",
            ),
            (
                json!({ "fault": { "subject": "s", "message": "boom" } }),
                "boom",
            ),
            (json!({ "error": "raised" }), "raised"),
            (json!({ "value": "42" }), "42"),
        ] {
            assert_eq!(
                read(given).map(|thrown| thrown.text().to_owned()),
                Ok(text.to_owned())
            );
        }
        for given in [
            json!({ "rule": { "violations": [] } }),
            json!({ "error": 3 }),
            json!({ "config": { "subject": 3, "message": "m" } }),
            json!({ "fault": { "subject": "s", "message": null } }),
            json!({ "other": "x" }),
        ] {
            assert!(
                read(given.clone()).is_err_and(|why| why.starts_with("value-not-data: ")),
                "{given}"
            );
        }
        // What a rule error's findings cannot be read as is the reader's to say.
        let unread = read(json!({ "rule": { "message": "m" } }));
        assert_eq!(unread.err().as_deref(), Some("no list"));
        // Where a host says the line a throw is about, a finding opens the file there; else at its first.
        assert_eq!(line_of(&json!({ "error": "e" })), 1);
        assert_eq!(line_of(&json!({ "error": "e", "line": 7 })), 7);
        assert_eq!(line_of(&json!({ "error": "e", "line": 1_u64 << 40 })), 1);
        assert_eq!(line_of(&json!({ "error": "e", "line": "7" })), 1);
    }

    /// Each finding a command makes of a rule file is the same finding whichever host wrote the
    /// file (its place, that no filter suppresses it, the command it is filed under), and says what
    /// to do in that host's words: TypeScript's name an `export default`, Python's a `RULES`.
    #[test]
    fn each_finding_is_said_in_the_words_of_the_host() {
        let both = |made: &dyn Fn(&Command) -> Violation, ts: [&str; 2], py: [&str; 2]| {
            for (said, [message, fix], other) in [(EESS_TS, ts, py), (EESS, py, ts)] {
                let v = made(&said);
                let suggestion = v.suggestion.as_deref().unwrap_or_default();
                assert!(
                    v.rule.starts_with(&format!("{}: ", said.tool)),
                    "{}",
                    v.rule
                );
                assert_eq!((v.file.as_str(), v.bypass_filters), ("rules/arch", true));
                assert!(v.message.contains(message), "{}", v.message);
                assert!(suggestion.contains(fix), "{suggestion}");
                // A word of the other host's alone is in neither.
                assert!(
                    other[1] == fix || !suggestion.contains(other[1]),
                    "{suggestion}"
                );
            }
        };
        let met = Met {
            file: "rules/arch",
            line: 9,
            rule_files: 2.0,
        };
        let raised = Thrown::Error {
            message: "it raised\u{85}".to_string(),
        };
        both(
            &|said| said.failure(&met, &raised),
            // U+0085 is white space to Python and none to JavaScript.
            [
                "nothing in this run: it raised\u{85}. The other",
                "crossProject()",
            ],
            [
                "nothing in this run: it raised. The other",
                "it is a fault of the rule file",
            ],
        );
        both(
            &|said| said.truncated(&met),
            [
                "stopped evaluating at the finding above",
                "export default [rule1, rule2]",
            ],
            ["stopped at what is found above", "RULES = [rule1, rule2]"],
        );
        both(
            &|said| said.contributed_no_rules("rules/arch"),
            ["contributed no rules", "report: 'builders'"],
            ["contributed no rules", "`RULES` holds"],
        );
        both(
            &|said| said.baseline_not_applied("rules/arch", Some("old/base.json"), true),
            [
                "so the baseline `base.json` and `--changed` (diff-aware mode) were NOT applied",
                "eess-ts init",
            ],
            [
                "so the baseline `base.json` and `--changed` (diff-aware mode) were NOT applied",
                "RULES = [rule1, rule2]",
            ],
        );
        let refused = Thrown::ConfigError {
            subject: "db/one-driver".to_string(),
            message: "use expectMissing('x')".to_string(),
            cause: None,
        };
        both(
            &|said| said.failure_or_violations(&met, &refused).remove(0),
            [
                "db/one-driver is misconfigured in this rule file, so its rules enforced nothing in this run: use expectMissing('x') The other",
                "Fix the call to db/one-driver",
            ],
            [
                "db/one-driver is refused in this rule file, so it enforced nothing in this run: use expectMissing('x'). The other",
                "Correct what the refusal names",
            ],
        );
        let fault = Thrown::Fault {
            subject: "db/one-driver".to_string(),
            message: "boom".to_string(),
        };
        let engine = [
            "db/one-driver was not judged: eess's engine faulted on it, so it enforced nothing in this run, and the file's other rules were judged: boom. The other",
            "This is a fault of eess's engine",
        ];
        both(
            &|said| said.failure_or_violations(&met, &fault).remove(0),
            engine,
            engine,
        );
        // A finding about the file opens it at the line the throw is about; one about the run at its first.
        assert_eq!(EESS.failure(&met, &raised).line, 9);
        assert_eq!(EESS.truncated(&met).line, 9);
        assert_eq!(EESS.contributed_no_rules("rules/arch").line, 1);
        assert_eq!(
            EESS.baseline_not_applied("rules/arch", None, true).rule,
            "eess: reporting"
        );
        assert!(
            EESS_TS
                .baseline_not_applied("rules/arch", Some("b.json"), false)
                .message
                .contains("so the baseline `b.json` was NOT applied")
        );
    }

    /// A load that threw a rule error: its findings, then that the file stopped there, then, where
    /// the run filters and the file printed a finding a filter would have read, that the filters
    /// missed it. Python's finding with no file of its own is the rule file's.
    #[test]
    fn a_load_that_threw_a_rule_error_says_the_file_stopped_and_what_escaped() {
        let found = |bypass: bool| Thrown::RuleError {
            message: "m".to_string(),
            violations: vec![Violation {
                bypass_filters: bypass,
                ..Violation::default()
            }],
        };
        let met = first("rules/arch", 1.0);
        let rules =
            |said: &Command, error: &Thrown, leaked: bool, filters: &Filters| -> Vec<String> {
                let out = said.load_threw(&met, error, leaked, filters);
                out.into_iter()
                    .map(|v| format!("{}@{}", v.rule, v.file))
                    .collect()
            };
        let none = Filters::default();
        let changed = Filters {
            baseline: None,
            changed: true,
        };
        let based = Filters {
            baseline: Some("b.json"),
            changed: false,
        };
        assert_eq!(
            rules(&EESS_TS, &found(false), true, &none),
            ["@", "eess-ts: rule file@rules/arch"]
        );
        assert_eq!(
            rules(&EESS, &found(false), true, &none),
            ["@rules/arch", "eess: rule file@rules/arch"]
        );
        for filters in [&changed, &based] {
            assert_eq!(
                rules(&EESS_TS, &found(false), true, filters),
                [
                    "@",
                    "eess-ts: rule file@rules/arch",
                    "eess-ts: reporting@rules/arch"
                ]
            );
            assert_eq!(rules(&EESS, &found(false), true, filters).len(), 3);
            // Nothing a filter would have read was printed, or nothing was printed at all.
            assert_eq!(rules(&EESS_TS, &found(true), true, filters).len(), 2);
            assert_eq!(rules(&EESS_TS, &found(false), false, filters).len(), 2);
        }
        // Any other throw is the one finding.
        let raised = Thrown::Value("42".to_string());
        assert_eq!(
            rules(&EESS_TS, &raised, true, &changed),
            ["eess-ts: rule file@rules/arch"]
        );
    }

    /// Bug 1163: of the rules refused for one unread file, the first says it, each later one names the first.
    #[test]
    fn a_reason_all_rules_of_a_run_are_refused_by_is_said_once() {
        use crate::cli::RuleFile;
        let refused = |rule: &str, why: &str| {
            let error = Thrown::ConfigError {
                subject: rule.to_string(),
                message: format!(
                    "eess-native declined rule \"{rule}\" (source-file-not-read): {why}\nFix: mend it."
                ),
                cause: None,
            };
            Err(EESS_TS.failure_or_violations(&first("r.ts", 1.0), &error))
        };
        let mut found = vec![
            (
                "r.ts".to_string(),
                RuleFile::Loaded(vec![refused("a", "x"), refused("b", "x")]),
            ),
            (
                "s.ts".to_string(),
                RuleFile::Loaded(vec![refused("c", "y"), refused("d", "x")]),
            ),
        ];
        said_once(&mut found);
        let said: Vec<(String, Option<String>)> = found
            .iter()
            .flat_map(|(_, file)| match file {
                RuleFile::Loaded(builders) => builders.as_slice(),
                RuleFile::Failed(_) => &[],
            })
            .filter_map(|b| b.as_ref().err())
            .flatten()
            .map(|v| (v.message.clone(), v.suggestion.clone()))
            .collect();
        assert_eq!(said.len(), 4);
        for (whole, reason) in [(&said[0], "x"), (&said[2], "y")] {
            assert!(
                whole
                    .0
                    .ends_with(&format!("(source-file-not-read): {reason}")),
                "{whole:?}"
            );
            assert_eq!(whole.1.as_deref(), Some("mend it."));
        }
        for (again, rule) in [(&said[1], "b"), (&said[3], "d")] {
            assert_eq!(
                again.0,
                format!(
                    "{rule} could not be judged either, so it enforced nothing in this run, for the reason said above of a."
                )
            );
            assert_eq!(again.1.as_deref(), Some("do what is said above of a."));
        }
    }
}
