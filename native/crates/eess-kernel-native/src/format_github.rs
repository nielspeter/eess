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

/// The folders a workflow command's `file` is written from: the run's working folder, and the
/// repository's folder where the run says it (`GITHUB_WORKSPACE`, [`crate::Session::workspace`]).
#[derive(Clone, Copy)]
pub struct Folders<'a> {
    pub cwd: &'a str,
    pub workspace: Option<&'a str>,
}

impl<'a> Folders<'a> {
    /// The folder `file` is named from. GitHub shows an annotation on a file of the repository,
    /// named from the repository's folder, which a run in a subfolder of it is not in (bug 1091):
    /// the workspace where it is given, is a whole path and holds the file, else the working folder,
    /// as it was.
    fn of(self, file: &str) -> &'a str {
        let held = |workspace: &&str| {
            let resolved = paths::resolve(self.cwd, file);
            let folder = paths::normalize(workspace);
            let folder = folder.trim_end_matches('/');
            workspace.starts_with('/')
                && resolved
                    .strip_prefix(folder)
                    .is_some_and(|rest| rest.starts_with('/'))
        };
        self.workspace.filter(held).unwrap_or(self.cwd)
    }
}

/// One finding's workflow command.
fn command(
    v: Shown<'_>,
    severity: &str,
    folders: Folders<'_>,
    writer: Option<&dyn MemberWriter>,
) -> Result<String, Thrown> {
    let cwd = folders.cwd;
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
    let relative = escape_property(
        &relative.unwrap_or_else(|| paths::relative(cwd, folders.of(v.file()), v.file())),
    );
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
    let workspace = None;
    format_shown_github_in(shown, severity, Folders { cwd, workspace }, writer)
}

/// [`format_shown_github`] in a session's folders: a command's report and a terminal's, whose
/// run may say where its repository lies ([`Folders`]).
pub fn format_shown_github_of(
    session: &crate::Session,
    shown: &[Shown<'_>],
    severity: &str,
    writer: Option<&dyn MemberWriter>,
) -> Result<String, Thrown> {
    let folders = Folders {
        cwd: &session.cwd,
        workspace: session.workspace.as_deref(),
    };
    format_shown_github_in(shown, severity, folders, writer)
}

fn format_shown_github_in(
    shown: &[Shown<'_>],
    severity: &str,
    folders: Folders<'_>,
    writer: Option<&dyn MemberWriter>,
) -> Result<String, Thrown> {
    let mut out = String::new();
    for (i, v) in shown.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&command(*v, severity, folders, writer)?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Session;

    /// Bug 1091: a run in a subfolder of its repository names an annotation's file from the
    /// repository's folder, which the run's environment gives (`GITHUB_WORKSPACE`), and not from
    /// the working folder: GitHub shows an annotation on a file of the repository. With none given
    /// the path is from the working folder, as it was; so it is where the workspace does not hold
    /// the file, is no whole path, or only begins as the file's folder does.
    #[test]
    fn an_annotation_names_its_file_from_the_repository_s_folder() {
        let v = |file: &str| Violation {
            rule: "r".to_string(),
            element: "e".to_string(),
            file: file.to_string(),
            line: 3,
            message: "m".to_string(),
            ..Violation::default()
        };
        let said = |cwd: &str, workspace: Option<&str>, file: &str| {
            let mut session = Session::new(cwd);
            session.workspace = workspace.map(str::to_string);
            let found = [v(file)];
            let shown: Vec<Shown<'_>> = found.iter().map(Shown::Found).collect();
            let made = format_shown_github_of(&session, &shown, "error", None).unwrap();
            let (_, rest) = made.split_once("file=").unwrap();
            rest.split_once(',').unwrap().0.to_string()
        };
        let file = "/repo/service/lending/loans.py";
        // Before: from the working folder, which GitHub does not read from.
        assert_eq!(said("/repo/service", None, file), "lending/loans.py");
        // After: from the repository's folder.
        let repo = Some("/repo");
        assert_eq!(
            said("/repo/service", repo, file),
            "service/lending/loans.py"
        );
        assert_eq!(
            said("/repo/service", Some("/repo/"), file),
            "service/lending/loans.py"
        );
        assert_eq!(
            said("/repo/service", Some("/repo/x/.."), file),
            "service/lending/loans.py"
        );
        // A file named from the working folder is read from it first.
        assert_eq!(
            said("/repo/service", repo, "lending/loans.py"),
            "service/lending/loans.py"
        );
        // Run in the repository's folder itself: the same path either way.
        assert_eq!(said("/repo", repo, file), "service/lending/loans.py");
        assert_eq!(said("/repo", None, file), "service/lending/loans.py");
        // A workspace that does not hold the file: the path as it was.
        assert_eq!(
            said("/repo/service", Some("/other"), file),
            "lending/loans.py"
        );
        assert_eq!(
            said("/repo/service", Some("/rep"), file),
            "lending/loans.py"
        );
        assert_eq!(
            said(
                "/repo/service",
                Some("/repo/service/lending/loans.py"),
                file
            ),
            "lending/loans.py"
        );
        assert_eq!(
            said("/repo/service", Some("repo"), file),
            "lending/loans.py"
        );
        assert_eq!(said("/repo/service", repo, "/tmp/x.py"), "../../tmp/x.py");
        // The function a caller formats with is given no run, and is stock's.
        assert_eq!(
            format_violations_github(&[v(file)], "error", "/repo/service", None).unwrap(),
            "::error file=lending/loans.py,line=3,title=Architecture Violation%3A r::m"
        );
    }
}
