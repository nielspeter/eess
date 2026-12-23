//! The words of eess-py's own findings (plan 0686, task 43): a cause's, said in two parts, why the rule cannot judge and what to
//! do about it, so that its `Fix:` begins with what to do; and the findings `eess check` makes of what a Python rule file threw
//! (task 57; bug 0780). What an answer of eess-py's says is said in its host's words where it is built
//! (`eess_kernel::words`), so nothing here turns a text after it was said.
use eess_kernel::undecided::Undecided;
use eess_kernel::words::Words;

/// What parts a cause's words: `<why it is not known>; <what to do>`, each reason written so where it is known, by whichever
/// module knows it.
const PARTS: &str = "; ";

/// `said`, a cause's words, as why and what to do; `None` where they say nothing to do. A `; ` in a name the words quote (a path,
/// a line of a `.pth` file, between backticks) parts nothing.
pub(crate) fn parted(said: &str) -> (&str, Option<&str>) {
    let mut places = said.match_indices(PARTS).map(|(at, _)| at);
    let outside = |at: &usize| said[..*at].matches('`').count().is_multiple_of(2);
    match places.find(outside) {
        Some(at) => (&said[..at], Some(&said[at + PARTS.len()..])),
        None => (said, None),
    }
}

/// `said` with another thing to do, beside what it says to do where it says any.
pub(crate) fn or_else(said: &str, other: &str) -> String {
    let parts = parted(said).1.map_or(PARTS, |_| ", or ");
    format!("{said}{parts}{other}")
}

/// `said` of a name the rule asks for that may be nobody's: beside what it says to do, that `declared` may declare it so.
pub(crate) fn or_declared(said: &str, declared: &str) -> String {
    let correct = parted(said).1.map_or("correct the name, or ", |_| "");
    or_else(said, &format!("{correct}declare it with .{declared}"))
}

/// The option that makes `folder` one that modules are imported from: the one that adds a folder to those the project's own
/// configuration gives. `project(root=…)` is no such option: it is the folder that is judged.
pub(crate) fn scripts_in(folder: &str, words: &Words) -> String {
    words.with_list("project", "scriptDirs", &[folder])
}

/// To give `folder` as one modules are imported from, where it is one: else it would make a name the project's that is not.
pub(crate) fn on_its_path(folder: &str, words: &Words) -> String {
    let add = scripts_in(folder, words);
    format!("if the program runs with `{folder}` on its path, add {add}")
}

/// One of two things to do, or, where a `folder` of the project's would hold what is missing, to give that.
pub(crate) fn or_its_folder(
    [one, other]: [&str; 2],
    folder: Option<&str>,
    words: &Words,
) -> String {
    match folder {
        Some(folder) => format!("{one}, {other}, or, {}", on_its_path(folder, words)),
        None => format!("{one}, or {other}"),
    }
}

/// Names as a sentence lists them, each between backticks: `` `a`, `b` and `c` ``.
pub(crate) fn listed(names: &[&str]) -> String {
    let each: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match each.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}

/// Names of which one is meant, as a sentence lists them, each between backticks: `` `a`, `b` or `c` ``.
pub(crate) fn or_listed(names: &[&str]) -> String {
    let each: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match each.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        _ => each.concat(),
    }
}

/// What is read or called, as a finding writes it: as `written`, but a dotted name (`parts`) written over several lines on
/// one, for a report names an element beside its place.
pub(crate) fn on_one_line(written: &str, parts: &[String]) -> String {
    if parts.is_empty() || !written.contains(['\n', '\r']) {
        return written.to_owned();
    }
    parts.join(".")
}

/// The cause `said` at `line` of `file` (0 of none: the rule itself), of `element`: of eess-py's own words alone. A sentence that
/// an author wrote (what a predicate of theirs raises, `CannotJudge("a; b")`) never goes through here, which would part it at
/// its own `; `: it is an [`Undecided`] with no advice, made where it is read.
pub(crate) fn cause((file, line): (String, u32), element: String, said: &str) -> Undecided {
    let (message, advice) = parted(said);
    Undecided {
        file,
        line,
        element,
        message: message.to_owned(),
        advice: advice.map(str::to_owned),
    }
}

/// The findings `eess check` makes of what a Python rule file threw (the reviews of tasks 97, 56 and 57; bug
/// 0780), each about the file and none to suppress: `{"error": <words>}`, the file did not load or did not
/// give its rules; `{"config": {"subject", "message"}}`, a rule or the file's `RULES` refused by name;
/// `{"fault": {"subject", "message"}}`, the engine faulted on one rule, which is eess's to fix and leaves
/// the file's other rules judged; `{"rule": {"violations"}}`, what a preset or a rule's `.check()` found as the
/// file was loaded, each finding as it is (read by `held`, as eess-ts's command reads a rule error's) and one
/// more, that the file stopped there. Each may say its `line` in the file. `total`: how many rule files the run names.
/// `Err`: a throw that is none.
pub fn rule_file_findings(
    file: &str,
    thrown: &serde_json::Value,
    total: f64,
    held: impl FnOnce(&serde_json::Value) -> Result<Vec<eess_kernel::Violation>, String>,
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
    let line = thrown.get("line").and_then(serde_json::Value::as_u64);
    let line = line.and_then(|line| u32::try_from(line).ok()).unwrap_or(1);
    let base = file.trim_end_matches('/');
    let name = base.rsplit('/').next().unwrap_or(base);
    let finding = |element: &str, message: String, suggestion: &str| eess_kernel::Violation {
        rule: "eess: rule file".to_owned(),
        element: element.to_owned(),
        file: file.to_owned(),
        line,
        message,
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
    if let Some(rule) = thrown.get("rule") {
        let mut found = eess_kernel::cli::attribute_to_rule_file(held(&rule["violations"])?, file);
        found.push(finding(
            name,
            format!(
                "This rule file stopped at what is found above: nothing after that call ran, and no rule in its RULES was judged, so what they find is not in this report.{others}"
            ),
            "Clear what is found above, then run again to see the rest of this file. To have its rules judged whatever else is found: hold each in `RULES = [rule1, rule2]` and leave out its `.check()`, for `eess check` judges what RULES holds. A preset is judged where it is called, so call it in a test of its own, or in another rule file.",
        ));
        return Ok(found);
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use eess_kernel::words::TYPESCRIPT;

    /// A cause's words part once, at the first `; ` that is not in a name they quote, and another thing to do joins what they
    /// say to do.
    #[test]
    fn a_cause_is_said_as_why_and_what_to_do() {
        assert_eq!(
            parted("`a` is not found; correct the name; or install it"),
            ("`a` is not found", Some("correct the name; or install it"))
        );
        assert_eq!(
            parted("a line runs (`import a; import b`) may; leave it out"),
            (
                "a line runs (`import a; import b`) may",
                Some("leave it out")
            )
        );
        assert_eq!(parted("`a; b` is a or b"), ("`a; b` is a or b", None));
        assert_eq!(or_else("why; do", "do that"), "why; do, or do that");
        assert_eq!(or_else("why", "do that"), "why; do that");
        assert_eq!(
            or_declared("why; do", "x()"),
            "why; do, or declare it with .x()"
        );
        assert_eq!(
            or_declared("why", "x()"),
            "why; correct the name, or declare it with .x()"
        );
        // A folder of the project's that would hold what is missing is one more thing to do, by the option that gives it.
        let or = |folder| or_its_folder(["install it", "correct it"], folder, &TYPESCRIPT);
        assert_eq!(or(None), "install it, or correct it");
        assert_eq!(
            or(Some("deploy")),
            "install it, correct it, or, if the program runs with `deploy` on its path, add project({ scriptDirs: ['deploy'] })"
        );
        assert_eq!(listed(&["a"]), "`a`");
        assert_eq!(listed(&["a", "b", "c"]), "`a`, `b` and `c`");
        let cause = cause(("a.py".to_owned(), 3), "a".to_owned(), "why; do");
        assert_eq!((cause.message.as_str(), cause.line), ("why", 3));
        assert_eq!(cause.advice.as_deref(), Some("do"));
    }

    #[test]
    fn what_a_rule_file_threw_is_a_finding_of_the_file() {
        let one = |thrown: serde_json::Value, total: f64| {
            rule_file_findings("tools/eess/arch_rules.py", &thrown, total, |list| {
                Ok(list
                    .as_array()
                    .ok_or("no list")?
                    .iter()
                    .map(|file| eess_kernel::Violation {
                        file: file.as_str().unwrap_or_default().to_owned(),
                        line: 5,
                        ..eess_kernel::Violation::default()
                    })
                    .collect())
            })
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
        // Where Python says the line, an editor opens the file there; else at its first.
        let at = |line: serde_json::Value| {
            let thrown = serde_json::json!({ "error": "it raised", "line": line });
            one(thrown, 1.0).unwrap()[0].line
        };
        assert_eq!(error[0].line, 1);
        assert_eq!(at(7.into()), 7);
        assert_eq!(at((1_u64 << 40).into()), 1);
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
            "db/one-driver is refused in this rule file, so it enforced nothing in this run: use expectMissing('x')."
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
        // What a preset or a `.check()` found as the file was loaded: each finding at its own place, one of no place
        // at the rule file, and that the file stopped, at the line of that call.
        let found = one(
            serde_json::json!({ "rule": { "message": "m", "violations": ["adr/001.md", ""] }, "line": 9 }),
            2.0,
        )
        .unwrap();
        let places: Vec<(&str, u32)> = found.iter().map(|v| (v.file.as_str(), v.line)).collect();
        assert_eq!(
            places,
            [
                ("adr/001.md", 5),
                ("tools/eess/arch_rules.py", 1),
                ("tools/eess/arch_rules.py", 9)
            ]
        );
        let stopped = &found[2];
        assert_eq!(stopped.rule, "eess: rule file");
        assert_eq!(stopped.element, "arch_rules.py");
        assert!(stopped.bypass_filters);
        assert!(
            stopped
                .message
                .starts_with("This rule file stopped at what is found above:"),
            "{}",
            stopped.message
        );
        assert!(
            stopped
                .message
                .ends_with(" The other rule files in this run were still checked."),
            "{}",
            stopped.message
        );
        assert!(one(serde_json::json!({ "rule": { "message": "m" } }), 1.0).is_err());
        // What is not text, and a throw that is none of the four, are no finding.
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
            rule_file_findings("tools/", &serde_json::json!({ "error": "e" }), 1.0, |_| {
                Err("nothing to read".to_owned())
            })
            .unwrap();
        assert_eq!(folder[0].element, "tools");
    }
}
