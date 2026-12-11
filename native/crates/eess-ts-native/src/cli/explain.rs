//! `eess-ts explain` (`packages/ts/src/cli/commands/explain.ts`): every rule's description, as
//! JSON, a markdown table, or the imperative block for an agent's instructions. A description is
//! `describeRule()`'s: the sentence the rule's predicates and conditions make, its id, reason,
//! suggestion, docs and imperative. This program describes the rules of the builders whose
//! `describeRule()` is `RuleBuilder`'s (modules, classes, functions, types, calls, JSX elements),
//! from their words as the engine reads them; any other entry is declined.
use serde_json::Value;

use super::{Args, End, RuleFile};
use eess_ts_native::{eval, hosted};

/// `RuleDescription`
pub struct Description {
    pub rule: String,
    pub id: Option<String>,
    pub because: Option<String>,
    pub suggestion: Option<String>,
    pub docs: Option<String>,
    pub imperative: Option<String>,
    /// Its keys are in the order the JSON output writes them (a description the engine makes
    /// always is; one a test wrote may not be, and JSON.stringify keeps the test's order).
    pub in_order: bool,
}

/// The heads whose builder takes `describeRule()` from `RuleBuilder` (`describeRuleOf`).
const DESCRIBED_BY_RULE_BUILDER: [&str; 6] = [
    "modules",
    "classes",
    "functions",
    "types",
    "calls",
    "jsxElements",
];

/// `/^(not|no)\b/i` and the body `cond.replace(/^(not|no)\s+/i, '')`.
fn polarity(condition: &str) -> (bool, &str) {
    let lower = condition.to_ascii_lowercase();
    let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
    let lead = ["not", "no"]
        .into_iter()
        .find(|w| lower.starts_with(w) && !word(lower[w.len()..].chars().next()));
    let negative = lead.is_some();
    // The body drops `not`/`no` and the white space after it, where there is white space.
    let body = ["not", "no"]
        .into_iter()
        .find_map(|w| {
            if !lower.starts_with(w) {
                return None;
            }
            let rest = &condition[w.len()..];
            let trimmed = rest.trim_start_matches(super::init::js_space);
            (trimmed.len() < rest.len()).then_some(trimmed)
        })
        .unwrap_or(condition);
    (negative, body)
}

/// A metadata field: a string, absent, or (`Err`) a value the recording cannot tell apart from
/// another (`null` stands for `undefined` too) or that is not a string.
fn text(object: &Value, key: &str) -> Result<Option<String>, String> {
    match object.get(key) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(other) => Err(format!(
            "`.rule({{ {key} }})` is {other}, which the recording does not tell apart from undefined, or is not text"
        )),
    }
}

/// What `.because()` and `.rule()` leave on the builder: the last `.rule()`'s metadata (it
/// replaces, not merges), and the reason (`.rule({ because })` sets it only when non-empty).
#[derive(Default)]
struct Metadata {
    id: Option<String>,
    suggestion: Option<String>,
    docs: Option<String>,
    imperative: Option<String>,
    reason: Option<String>,
}

fn metadata(chain: &[Value]) -> Result<Metadata, String> {
    let mut m = Metadata::default();
    for step in chain {
        let args = step.get("args").and_then(Value::as_array);
        match step.get("name").and_then(Value::as_str) {
            Some("because") => {
                m.reason = match args.and_then(|a| a.first()) {
                    Some(Value::String(s)) => Some(s.clone()),
                    other => {
                        return Err(format!(
                            "`.because()` with {}: not text",
                            other.map_or("nothing".to_string(), Value::to_string)
                        ));
                    }
                };
            }
            Some("rule") => {
                let given = args
                    .and_then(|a| a.first())
                    .filter(|v| v.is_object())
                    .ok_or("`.rule()` without an object")?;
                let because = text(given, "because")?;
                m.id = text(given, "id")?;
                m.suggestion = text(given, "suggestion")?;
                m.docs = text(given, "docs")?;
                m.imperative = text(given, "imperative")?;
                if let Some(because) = because.filter(|b| !b.is_empty()) {
                    m.reason = Some(because);
                }
            }
            _ => {}
        }
    }
    Ok(m)
}

/// `describeRule()` of one default-export entry. `Ok(None)`: not describable (no `describeRule`),
/// left out as eess-ts leaves it out.
fn describe(
    entry: &Value,
    sidecar: &std::collections::HashMap<String, usize>,
) -> Result<Option<Description>, String> {
    let id = entry["id"].as_str().unwrap_or(eval::NO_ID);
    if let Some(mocked) = entry.get("mocked") {
        return super::mocked::description(mocked).map_err(|r| format!("{id}: {r}"));
    }
    let plan = &entry["plan"];
    let Some(chain) = plan.get("chain").and_then(Value::as_array) else {
        if plan["opaque"] == "object with functions" {
            let members: Vec<&str> = plan["members"]
                .as_array()
                .map(|m| m.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            if members.contains(&"describeRule") {
                return Err(format!(
                    "{id}: a hand-written builder with its own describeRule(), which only running it answers"
                ));
            }
            if !members.contains(&"violations") {
                return Err(format!(
                    "{id}: an entry that is not a rule builder; eess-ts's load error for it is not ported"
                ));
            }
            return Ok(None);
        }
        return Err(format!(
            "{id}: an entry that is not a recorded rule; eess-ts's load error for it is not ported"
        ));
    };
    let head = chain
        .first()
        .and_then(|h| h.get("name"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !DESCRIBED_BY_RULE_BUILDER.contains(&head) {
        return Err(format!(
            "{id}: describing a rule over `{head}` is not ported (its builder has its own describeRule())"
        ));
    }
    let mut registry = eval::Registry::new(sidecar.len());
    let rule = eval::rule_of(id, plan, sidecar, &mut registry).map_err(|r| format!("{id}: {r}"))?;
    let (predicates, conditions) = rule.words();
    let m = metadata(chain).map_err(|r| format!("{id}: {r}"))?;
    let mut parts: Vec<String> = Vec::new();
    if !predicates.is_empty() {
        parts.push(format!("that {}", predicates.join(" and ")));
    }
    if !conditions.is_empty() {
        parts.push(format!("should {}", conditions.join(" and ")));
    }
    let sentence = parts.join(" ");
    let imperative = match &m.imperative {
        Some(i) => i.clone(),
        None if conditions.len() != 1 => {
            if sentence.is_empty() {
                "Follow the architecture rule.".to_string()
            } else {
                sentence.clone()
            }
        }
        None => {
            let (negative, body) = polarity(&conditions[0]);
            let scope = predicates.join(" and ");
            let suffix = if scope.is_empty() {
                String::new()
            } else {
                format!(" (in code that {scope})")
            };
            format!(
                "{} {body}{suffix}",
                if negative { "Do NOT" } else { "MUST" }
            )
        }
    };
    Ok(Some(Description {
        rule: sentence,
        id: m.id,
        because: m.reason,
        suggestion: m.suggestion,
        docs: m.docs,
        imperative: Some(imperative),
        in_order: true,
    }))
}

/// `new Date().toISOString()`
pub fn now_iso() -> String {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let ms = since.as_millis() as i64;
    let (days, rest) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000));
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000
    )
}

/// Every rule file's describable entries, in order. `Err`: one this program declines.
pub fn descriptions(
    files: &[RuleFile],
    sidecar: &std::collections::HashMap<String, usize>,
) -> Result<Vec<Description>, String> {
    let mut out = Vec::new();
    for file in files {
        for entry in &file.entries {
            if let Some(d) = describe(entry, sidecar).map_err(|r| format!("{}: {r}", file.name))? {
                out.push(d);
            }
        }
    }
    Ok(out)
}

/// A description as the object `describeRule()` answers, its keys in the order JSON writes them.
fn value(d: &Description) -> Value {
    let mut o = serde_json::Map::new();
    o.insert("rule".into(), Value::String(d.rule.clone()));
    for (key, v) in [
        ("id", &d.id),
        ("because", &d.because),
        ("suggestion", &d.suggestion),
        ("docs", &d.docs),
        ("imperative", &d.imperative),
    ] {
        if let Some(v) = v {
            o.insert(key.into(), Value::String(v.clone()));
        }
    }
    Value::Object(o)
}

pub fn run(args: &Args, stdout: &mut String, stderr: &mut String) -> End {
    let format = args.string("format");
    if let Some(error) = super::invalid_format("explain", format, &["json", "markdown", "agent"]) {
        stderr.push_str(&error);
        return End::Exit(1);
    }
    if args.positionals.is_empty() {
        stderr.push_str(&eess_kernel::cli::no_rule_files("eess-ts.config.ts"));
        stderr.push('\n');
        return End::Exit(1);
    }
    let files = match super::rule_files(&args.positionals) {
        Ok(files) => files,
        Err(reason) => return End::Decline(reason),
    };
    // What the presets a file calls at import wrote while it loaded (finding 3703), in order; an
    // import that threw ends the loading, and the command.
    for file in &files {
        if let Some(written) = &file.at_import {
            stdout.push_str(&written.stdout);
            stderr.push_str(&written.stderr);
        }
        if let Some(thrown) = &file.threw {
            let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
            let names: Vec<String> = names.into_iter().map(String::from).collect();
            stderr.push_str(&hosted::explain_not_loaded(&names, thrown.text()));
            return End::Exit(1);
        }
    }
    let described = super::sidecar(args).and_then(|sidecar| descriptions(&files, &sidecar));
    let described = match described {
        Ok(d) => d,
        Err(reason) => return End::Decline(reason),
    };
    let values: Vec<Value> = described.iter().map(value).collect();
    let text = if format == Some("agent") {
        hosted::explain_agent(&values)
    } else if args.flag("markdown") || format == Some("markdown") {
        hosted::explain_markdown(&values)
    } else {
        if described.iter().any(|d| !d.in_order) {
            return End::Decline(
                "a description whose keys a test wrote in another order than this program writes them"
                    .to_string(),
            );
        }
        hosted::explain_json(&values, &now_iso())
    };
    match text {
        // A half of a surrogate pair alone (a group's title) is written as Node writes it, U+FFFD.
        Ok(text) => stdout.push_str(&eess_kernel::carried::node_written(&text)),
        Err(reason) => return End::Decline(reason),
    }
    End::Exit(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_polarity_of_a_condition_is_read_as_the_two_patterns_read_it() {
        assert_eq!(
            polarity("not import from \"x\""),
            (true, "import from \"x\"")
        );
        assert_eq!(polarity("No cycles"), (true, "cycles"));
        assert_eq!(polarity("nothing"), (false, "nothing"));
        assert_eq!(polarity("not(x)"), (true, "not(x)"));
        assert_eq!(polarity("only import from"), (false, "only import from"));
    }

    #[test]
    fn the_time_is_written_as_to_iso_string_writes_it() {
        let now = now_iso();
        assert_eq!(now.len(), 24);
        assert!(now.ends_with('Z') && now.as_bytes()[10] == b'T');
    }
}
