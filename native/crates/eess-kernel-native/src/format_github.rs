//! `format-github.ts`: one workflow command per finding.
use crate::paths;
use crate::violation::{MemberWriter, Thrown, Violation, Writing, remedy_repeats_message};

/// `escapeGitHub`
pub fn escape_github(text: &str) -> String {
    text.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

fn escape_property(text: &str) -> String {
    escape_github(text).replace(',', "%2C").replace(':', "%3A")
}

/// `'. '`, or `' '` after text that already ends its sentence.
fn join(text: &str) -> &'static str {
    if text.ends_with(['.', '!', '?']) {
        " "
    } else {
        ". "
    }
}

/// `message += `${join(message)}${tail}``: `message` the text so far, or `None` while it is still
/// the member itself, whose `join` tests its text before `+` writes it (finding 5758).
fn appended(
    v: &Violation,
    message: Option<String>,
    tail: &str,
    writer: Option<&dyn MemberWriter>,
) -> Result<String, Thrown> {
    Ok(match message {
        Some(m) => format!("{m}{}{tail}", join(&m)),
        None => {
            let tested = v.text_of("message", &v.message, Writing::Template, writer)?;
            let written = v.text_of("message", &v.message, Writing::Concat, writer)?;
            format!("{written}{}{tail}", join(&tested))
        }
    })
}

/// One finding's workflow command.
fn command(
    v: &Violation,
    severity: &str,
    cwd: &str,
    writer: Option<&dyn MemberWriter>,
) -> Result<String, Thrown> {
    // `escapeGitHubProperty(path.relative(cwd, v.file))`, first: a `file` the host holds is read
    // there by the host (finding 5864).
    let relative = match v.held("file") {
        Some(_) => Some(v.text_of("file", "", Writing::Relative, writer)?),
        None => None,
    };
    let title = match v.rule_id.as_deref().filter(|id| !id.is_empty()) {
        Some(id) => format!("Architecture Violation: {id}"),
        None => format!("Architecture Violation: {}", v.rule),
    };
    // The message as the host's object holds it (finding 5735); one it holds is written where
    // stock's text reads it (finding 5758): `None` while it is still the member.
    let member = v
        .written
        .as_ref()
        .is_some_and(|w| w.member("message").is_some());
    let mut message = match v.because.as_deref().filter(|b| !b.is_empty()) {
        Some(because) => Some(format!(
            "{} ({because})",
            v.text_of("message", &v.message, Writing::Template, writer)?
        )),
        None if member => None,
        None => Some(v.message.clone()),
    };
    if let Some(fix) = v
        .suggestion
        .as_deref()
        .filter(|s| !s.is_empty() && !remedy_repeats_message(v))
    {
        message = Some(appended(v, message, &format!("Fix: {fix}"), writer)?);
    }
    if let Some(docs) = v.docs.as_deref().filter(|d| !d.is_empty()) {
        message = Some(appended(v, message, &format!("Docs: {docs}"), writer)?);
    }
    // The command's template: `String(v.line)` (where there is a file), then `escapeGitHub(message)`:
    // the member itself, while nothing was added to it, is escaped by the host, its own `replace`
    // called (finding 5863).
    let line = if v.has_no_file() {
        None
    } else {
        Some(v.text_of("line", &v.line.to_string(), Writing::String, writer)?)
    };
    let escaped = match message {
        Some(m) => escape_github(&m),
        None if v.held("message").is_some() => {
            v.text_of("message", &v.message, Writing::GitHub, writer)?
        }
        None => escape_github(&v.text_of("message", &v.message, Writing::Template, writer)?),
    };
    let Some(line) = line else {
        return Ok(format!(
            "::{severity} title={}::{escaped}",
            escape_property(&title),
        ));
    };
    let relative = escape_property(&relative.unwrap_or_else(|| paths::relative(cwd, cwd, &v.file)));
    Ok(format!(
        "::{severity} file={relative},line={line},title={}::{escaped}",
        escape_property(&title),
    ))
}

/// `formatViolationsGitHub(violations, severity)`; `severity` is `error` or `warning`. A member the
/// host holds is written by `writer` where it is read; what writing it threw ends the report.
pub fn format_violations_github(
    violations: &[Violation],
    severity: &str,
    cwd: &str,
    writer: Option<&dyn MemberWriter>,
) -> Result<String, Thrown> {
    Ok(violations
        .iter()
        .map(|v| command(v, severity, cwd, writer))
        .collect::<Result<Vec<_>, _>>()?
        .join("\n"))
}
