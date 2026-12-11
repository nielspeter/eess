//! What a deferred warning (`asSeverity('warn', { accepted })`) whose findings are past its accepted
//! list is told: eess-ts's `TerminalBuilder.deferredWarningAdvice()` (`core/terminal-builder.ts`,
//! eess 8595143; plan 0090, bug 0389, spikes 0392 and 0393), natively (finding 5961). Which of its
//! three texts (an identity collision, a subject that spells the portable syntax, the plain advice),
//! the repository its subjects are made portable against, and the subjects it lists.
//!
//! Asked two ways: by `diagnose()` of a rule this engine judges ([`crate::eval::diagnose`]), from the
//! rule's own findings, and by a caller of the method on any builder, eess-ts's or one written
//! outside it ([`advice_of_call`]): the host hands the rule's answers (`violations()`, its findings
//! as collected, `describeRule()`, its project's tsconfig) and the engine writes the advice.
use eess_kernel::Violation;
use eess_kernel::violation::{Severity, subject_of};
use serde_json::Value;

/// The syntax a portable `accepted` entry is written in (`<root:name>/…`).
pub const PORTABLE_MARKER: &str = "<root:";

/// Why a deferred warning's findings are past its list, as the advice says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// Two or more findings as collected share one `rule::subject`: `accepted` cannot tell them apart.
    Collision,
    /// A subject as collected spells [`PORTABLE_MARKER`]: these subjects (each once, in order).
    PortableSyntax(Vec<String>),
    /// Neither.
    NotAccepted,
}

/// `hasIdentityCollision(raw)`, then `spellsPortableSyntax(raw)`, of a rule's findings as collected
/// (before its exclusions: findings excluded with `.excluding()` count too).
pub fn cause_of(collected: &[Violation]) -> Cause {
    let mut seen = std::collections::HashSet::new();
    if collected
        .iter()
        .any(|v| !seen.insert(format!("{}::{}", v.rule, subject_of(v))))
    {
        return Cause::Collision;
    }
    let spelling: Vec<String> = collected
        .iter()
        .map(subject_of)
        .filter(|s| s.contains(PORTABLE_MARKER))
        .collect();
    if spelling.is_empty() {
        Cause::NotAccepted
    } else {
        Cause::PortableSyntax(spelling)
    }
}

/// `deferredWarningMessage(name, cause, acceptedCount, subjects, spelling)`: `subjects` are the
/// findings past the list, each in the form the advice prints (portable, where a repository names
/// it).
pub fn message(name: &str, cause: &Cause, accepted: usize, subjects: &[String]) -> String {
    match cause {
        Cause::PortableSyntax(spelling) => format!(
            "\"{name}\" is a deferred warning, and portable matching is off for it: these findings' \
             subjects (identity, or element and message) contain `{PORTABLE_MARKER}`, the syntax a \
             portable `accepted` entry is written in, so an entry for one could not be told apart from \
             another finding's portable form: {}. Entries are compared by raw subject only until no \
             subject contains `{PORTABLE_MARKER}` (findings excluded with `.excluding()` count too). \
             To restore it, change that identity or give the finding one, and remove the finding's \
             old entry from `accepted`: kept, it can equal another finding's portable form. Not in \
             the list: {}.",
            spelling.join(", "),
            subjects.join(", ")
        ),
        Cause::Collision => format!(
            "\"{name}\" is a deferred warning, but its findings are not reliably identifiable: two or \
             more share one subject (rule + element + message, with no producer-set `identity`), so \
             the repair that keeps them distinct assigns a POSITIONAL \"#1\"/\"#2\" suffix — not \
             stable across runs, so a fixed finding and a genuinely new one can land on the same \
             suffix and `accepted` would silently treat the new one as already-known debt. Every \
             finding here is escalated to error until this is fixed: qualify the condition's \
             message, or set ArchViolation.identity explicitly, so each finding's subject is unique \
             on its own."
        ),
        Cause::NotAccepted => {
            let n = subjects.len();
            format!(
                "\"{name}\" is a deferred warning (accepted: {accepted} finding{}), and {n} current \
                 finding{} {} not in that list — a new finding this deferral did not accept, which \
                 will fail at check() time: {}. Either fix it, or extend `accepted` if it is \
                 genuinely more debt of the same kind you already deferred.",
                if accepted == 1 { "" } else { "s" },
                if n == 1 { "" } else { "s" },
                if n == 1 { "is" } else { "are" },
                subjects.join(", ")
            )
        }
    }
}

/// The advice of a deferred warning: `breaching`, its findings `violations()` escalated to `error`
/// (none: no advice, `None`), `collected` its findings as collected, `repository` the one a project
/// it names sits in (`discoverNamedRepository`), asked only for the plain advice, the one that
/// prints the subjects (`repository` is called at most once).
pub fn advice(
    name: &str,
    accepted: usize,
    collected: &[Violation],
    breaching: &[&Violation],
    repository: impl FnOnce() -> Option<(String, String)>,
) -> Option<String> {
    if breaching.is_empty() {
        return None;
    }
    let cause = cause_of(collected);
    // Only the plain advice prints the subjects: a collision's does not, and the portable
    // syntax's compares raw subjects.
    let repository = match cause {
        Cause::NotAccepted => repository(),
        _ => None,
    };
    let subjects: Vec<String> = breaching
        .iter()
        .map(|v| {
            let raw = subject_of(v);
            match &repository {
                Some((root, name)) => eess_kernel::baseline::portable_tokens(&raw, root, name),
                None => raw,
            }
        })
        .collect();
    Some(message(name, &cause, accepted, &subjects))
}

/// A text argument, or why not.
fn text_of(v: &Value, what: &str) -> Result<Option<String>, String> {
    match v {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some(s.clone())),
        _ => Err(format!("deferredWarningAdvice: {what} that is not a text")),
    }
}

fn findings_of(v: &Value, what: &str) -> Result<Vec<Violation>, String> {
    v.as_array()
        .ok_or_else(|| format!("deferredWarningAdvice: {what} that are not a list"))?
        .iter()
        .map(|v| {
            serde_json::from_value(v.clone()).map_err(|e| {
                format!("deferredWarningAdvice: {what} holding one that is not a finding: {e}")
            })
        })
        .collect()
}

/// `builder.deferredWarningAdvice()` of a deferred warning, from what the host read of the builder
/// (`{"op": "call", "function": "deferredWarningAdvice"}`): `[described, className, accepted,
/// violations, collected, tsConfigPath]`, `described` its `describeRule()` (`{ id?, rule? }`),
/// `className` its constructor's name, `accepted` the length of its list, `violations` what
/// `violations()` gave, `collected` its findings as collected, `tsConfigPath` its project's (`null`
/// for none). Its name is `described.id || described.rule || className`; `''` where no finding is
/// past the list. `cwd`: where a relative tsconfig is read from.
pub fn advice_of_call(args: &[Value], cwd: &str) -> Result<String, String> {
    let at = |i: usize| args.get(i).unwrap_or(&Value::Null);
    let described = at(0);
    let id = text_of(&described["id"], "a rule id")?;
    let rule = text_of(&described["rule"], "a rule sentence")?;
    let class = text_of(at(1), "a class name")?;
    let name = [id, rule, class]
        .into_iter()
        .flatten()
        .find(|n| !n.is_empty())
        .unwrap_or_default();
    let accepted = at(2)
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("deferredWarningAdvice: an accepted count that is not a number")?;
    let violations = findings_of(at(3), "findings")?;
    let collected = findings_of(at(4), "collected findings")?;
    let tsconfig = text_of(at(5), "a tsconfig path")?;
    let breaching: Vec<&Violation> = violations
        .iter()
        .filter(|v| v.severity == Some(Severity::Error))
        .collect();
    let repository = || {
        let tsconfig = tsconfig?;
        let folder = eess_kernel::paths::dirname(&tsconfig);
        eess_kernel::baseline::discover_named_repository(&eess_kernel::paths::resolve(cwd, folder))
    };
    Ok(advice(&name, accepted, &collected, &breaching, repository).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn finding(element: &str, identity: Option<&str>) -> Violation {
        let mut v =
            json!({ "rule": "r", "element": element, "file": "/f.ts", "line": 1, "message": "m" });
        if let Some(identity) = identity {
            v["identity"] = json!(identity);
        }
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn a_collision_is_said_before_the_portable_syntax() {
        let spelled = finding("a", Some("<root:x>/f.ts"));
        let twice = [spelled.clone(), spelled.clone(), finding("b", None)];
        assert_eq!(cause_of(&twice), Cause::Collision);
        assert_eq!(
            cause_of(&[spelled, finding("b", None)]),
            Cause::PortableSyntax(vec!["<root:x>/f.ts".to_string()])
        );
        assert_eq!(cause_of(&[finding("b", None)]), Cause::NotAccepted);
    }

    #[test]
    fn no_finding_past_the_list_is_no_advice() {
        let asked = std::cell::Cell::new(false);
        let none = advice("n", 0, &[finding("a", None)], &[], || {
            asked.set(true);
            None
        });
        assert_eq!(none, None);
        assert!(!asked.get(), "no repository is looked for");
    }

    #[test]
    fn the_counts_choose_singular_or_plural() {
        let one = message("n", &Cause::NotAccepted, 1, &["s".to_string()]);
        assert!(one.contains("(accepted: 1 finding), and 1 current finding is not in"));
        let many = message(
            "n",
            &Cause::NotAccepted,
            0,
            &["s".to_string(), "t".to_string()],
        );
        assert!(many.contains("(accepted: 0 findings), and 2 current findings are not in"));
        assert!(many.contains("time: s, t. Either"));
    }

    #[test]
    fn the_name_is_the_first_of_id_rule_and_class_that_is_not_empty() {
        let found = json!([{ "rule": "r", "element": "a", "file": "/f.ts", "line": 1, "message": "m", "severity": "error" }]);
        let asked = |described: Value| {
            advice_of_call(
                &[
                    described,
                    json!("Klass"),
                    json!(0),
                    found.clone(),
                    found.clone(),
                    Value::Null,
                ],
                "/",
            )
            .unwrap()
        };
        assert!(asked(json!({ "id": "", "rule": "a sentence" })).starts_with("\"a sentence\""));
        assert!(asked(json!({ "id": "x/y", "rule": "a sentence" })).starts_with("\"x/y\""));
        assert!(asked(json!({})).starts_with("\"Klass\""));
    }
}
