//! `format-github.ts`: one workflow command per finding.
use crate::paths;
use crate::rows::Shown;
use crate::violation::{MemberWriter, Thrown, Violation, Writing};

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
    v: Shown<'_>,
    message: Option<String>,
    tail: &str,
    writer: Option<&dyn MemberWriter>,
) -> Result<String, Thrown> {
    Ok(match message {
        Some(m) => format!("{m}{}{tail}", join(&m)),
        None => {
            let tested = v.text("message", Writing::Template, writer)?;
            let written = v.text("message", Writing::Concat, writer)?;
            format!("{written}{}{tail}", join(&tested))
        }
    })
}

/// One finding's workflow command.
fn command(
    v: Shown<'_>,
    severity: &str,
    cwd: &str,
    writer: Option<&dyn MemberWriter>,
) -> Result<String, Thrown> {
    // `escapeGitHubProperty(path.relative(cwd, v.file))`, first: a `file` the host holds is read
    // there by the host (finding 5864).
    let relative = match v.found().filter(|f| f.held("file").is_some()) {
        Some(found) => Some(found.text_of("file", "", Writing::Relative, writer)?),
        None => None,
    };
    let [rule_id, because, suggestion, docs] = v.stamps();
    let title = match rule_id.filter(|id| !id.is_empty()) {
        Some(id) => format!("Architecture Violation: {id}"),
        None => format!("Architecture Violation: {}", v.rule()),
    };
    // The message as the host's object holds it (finding 5735); one it holds is written where
    // stock's text reads it (finding 5758): `None` while it is still the member.
    let mut message = match because.filter(|b| !b.is_empty()) {
        Some(because) => Some(format!(
            "{} ({because})",
            v.text("message", Writing::Template, writer)?
        )),
        None if v.writes("message") => None,
        None => Some(v.message().to_string()),
    };
    if let Some(fix) = suggestion.filter(|s| !s.is_empty() && !v.remedy_repeats_message()) {
        message = Some(appended(v, message, &format!("Fix: {fix}"), writer)?);
    }
    if let Some(docs) = docs.filter(|d| !d.is_empty()) {
        message = Some(appended(v, message, &format!("Docs: {docs}"), writer)?);
    }
    // The command's template: `String(v.line)` (where there is a file), then `escapeGitHub(message)`:
    // the member itself, while nothing was added to it, is escaped by the host, its own `replace`
    // called (finding 5863).
    let line = if v.has_no_file() {
        None
    } else {
        Some(v.text("line", Writing::String, writer)?)
    };
    let escaped = match message {
        Some(m) => escape_github(&m),
        None if v.held("message").is_some() => {
            v.text("message", Writing::GitHub, writer)?.into_owned()
        }
        None => escape_github(&v.text("message", Writing::Template, writer)?),
    };
    let Some(line) = line else {
        return Ok(format!(
            "::{severity} title={}::{escaped}",
            escape_property(&title),
        ));
    };
    let relative =
        escape_property(&relative.unwrap_or_else(|| paths::relative(cwd, cwd, v.file())));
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
    let shown: Vec<Shown<'_>> = violations.iter().map(Shown::Found).collect();
    format_shown_github(&shown, severity, cwd, writer)
}

/// [`format_violations_github`] of findings each read where it lies (finding 6184), written into
/// one text.
pub fn format_shown_github(
    shown: &[Shown<'_>],
    severity: &str,
    cwd: &str,
    writer: Option<&dyn MemberWriter>,
) -> Result<String, Thrown> {
    let mut out = String::new();
    for (i, v) in shown.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&command(*v, severity, cwd, writer)?);
    }
    Ok(out)
}
