//! What a rule's globs match of the project, and why one matches nothing (plan 0686, task 35; spike
//! 0695 points 7 and 9). A glob in a selector (`resideIn`, `doNotResideIn`) or in `project({ ignore })`
//! that matches no Python file the walk read is a fault, never an answer: it narrows the rule to
//! nothing, or leaves out nothing it was written to leave out.
use eess_kernel::glob::{Glob, negation};
use eess_kernel::glob_syntax::{
    BACKSLASH_IS_AN_ESCAPE, backslashes_as_separators, repo_relative_text_problem,
};
use eess_kernel::words::Words;

use crate::disk::Reading;
use crate::plan::{PyArgs, PyStep};
use crate::project::{Project, python_files_under};
use crate::resolve::is_dotted;

/// A glob of the rule that matches no file: how the rule writes it, why it matches nothing, and
/// whether it left the selection empty or only leaves nothing out.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct DeadGlob {
    pub site: String,
    pub diagnosis: String,
    pub selects: bool,
    /// Whether it is at fault ([`Why::broken`]), rather than a name of what is not there.
    pub broken: bool,
}

impl DeadGlob {
    /// What is said of one that selects nothing, and of any by a door with no findings.
    pub(crate) fn said(&self) -> String {
        format!("{} matches no file: {}", self.site, self.diagnosis)
    }
}

/// The dead globs of the rule's path filters, then of its project's `ignore`, in the order written.
/// None where the walk kept no Python file: the kernel's zero-loaded finding says that.
pub(crate) fn dead<'r>(
    reading: &Reading,
    filters: impl Iterator<Item = &'r PyStep>,
    (ignore, words): (&[String], &Words),
    project: &Project,
) -> Result<Vec<DeadGlob>, String> {
    let mut dead = Vec::new();
    if project.source_empty() {
        return Ok(dead);
    }
    let kept: Vec<&str> = project.files.iter().map(|f| f.path.as_str()).collect();
    for step in filters {
        let ("resideIn" | "doNotResideIn", PyArgs::Glob(written)) = (step.name, &step.args) else {
            continue;
        };
        // A negated glob leaves out what it names, as the other of the two filters would.
        let (glob, negated) = negation(written);
        if !matches_any(glob, &kept)? && !may_match_unread(glob, project)? {
            let why = why_dead(reading, glob, project)?;
            dead.push(DeadGlob {
                site: words.called(step.name, &[written]),
                diagnosis: why.said,
                selects: (step.name == "resideIn") != negated,
                broken: why.broken,
            });
        }
    }
    let walked: Vec<&str> = kept
        .into_iter()
        .chain(project.ignored.iter().map(String::as_str))
        .collect();
    for glob in ignore {
        if !matches_any(glob, &walked)? && !may_match_unread(glob, project)? {
            let why = why_dead(reading, glob, project)?;
            dead.push(DeadGlob {
                site: format!(
                    "{} glob {}",
                    words.option_of("project", "ignore"),
                    words.text(glob)
                ),
                diagnosis: why.said,
                selects: false,
                broken: why.broken,
            });
        }
    }
    Ok(dead)
}

fn matches_any(glob: &str, paths: &[&str]) -> Result<bool, String> {
    let glob = Glob::new(glob, false)?;
    Ok(paths.iter().any(|path| glob.is_match(path)))
}

/// Whether `glob` may match a file in a folder the walk could not read, so that what it matches is not
/// known.
pub(crate) fn may_match_unread(glob: &str, project: &Project) -> Result<bool, String> {
    for folder in &project.unreadable {
        if may_match_under(glob, &folder.path)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether `glob` may match some file under `folder`, whose files cannot be listed: name by name down
/// to the folder, and then it must go on. A glob whose names cannot be told apart (a brace or a group,
/// which may hold a `/`) may.
pub(crate) fn may_match_under(glob: &str, folder: &str) -> Result<bool, String> {
    if folder.is_empty() || glob.contains(['{', '(']) {
        return Ok(true);
    }
    let mut written = glob.trim_start_matches("./").split('/');
    for name in folder.split('/') {
        match written.next() {
            None => return Ok(false),
            Some("**") => return Ok(true),
            Some(part) if !Glob::new(part, false)?.is_match(name) => return Ok(false),
            Some(_) => {}
        }
    }
    Ok(written.next().is_some())
}

/// Whether `glob` matches every Python file under `folder`, as far as a glob can tell one from
/// another: files of names no project has, beside each other and one folder down.
pub(crate) fn matches_all_under(glob: &str, folder: &str) -> Result<bool, String> {
    let glob = Glob::new(glob, false)?;
    let at = if folder.is_empty() {
        String::new()
    } else {
        format!("{folder}/")
    };
    Ok(["\u{e000}.py", "\u{e000}/\u{e001}.py"]
        .iter()
        .all(|file| glob.is_match(&format!("{at}{file}"))))
}

/// Whether the rule's path filters may select a file in the folder at `folder`, which the walk could
/// not read (spike 0695, point 3): a filter that leaves the whole folder out settles it, and so does
/// the project's `ignore`.
pub(crate) fn admit_under<'r>(
    filters: impl Iterator<Item = &'r PyStep>,
    ignore: &[String],
    folder: &str,
) -> Result<bool, String> {
    for glob in ignore {
        if matches_all_under(glob, folder)? {
            return Ok(false);
        }
    }
    for step in filters {
        let ("resideIn" | "doNotResideIn", PyArgs::Glob(written)) = (step.name, &step.args) else {
            continue;
        };
        let (glob, negated) = negation(written);
        let admits = if (step.name == "resideIn") != negated {
            may_match_under(glob, folder)?
        } else {
            !matches_all_under(glob, folder)?
        };
        if !admits {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Why the glob of a condition's target names no file the walk kept, if it names none.
pub(crate) fn names_nothing(
    reading: &Reading,
    glob: &str,
    project: &Project,
) -> Result<Option<String>, String> {
    let kept: Vec<&str> = project.files.iter().map(|f| f.path.as_str()).collect();
    if matches_any(glob, &kept)? {
        return Ok(None);
    }
    why_dead(reading, glob, project).map(|why| Some(why.said))
}

pub(crate) fn python_files(n: usize) -> String {
    format!("{n} Python file{}", if n == 1 { "" } else { "s" })
}

/// Why a glob matches no Python file the walk kept.
pub(crate) struct Why {
    /// In words, as a clause with no stop.
    pub said: String,
    /// Whether the glob is at fault: its text can never match, or what it was written for is there, Python that the
    /// project or the walk leaves out, or that it is written otherwise than a glob is read to match. One that is not names
    /// what is not there, or holds no Python, which is what a rule of absence asserts (ADR-018 clause 3): the family's
    /// routes of a selector fault (eess-ts's `unchecked_absence`, eess-md's `selector_fault`).
    pub broken: bool,
}

impl Why {
    fn broken(said: String) -> Result<Why, String> {
        Ok(Why { said, broken: true })
    }

    /// Of a glob that names what is not there, or what holds no Python.
    fn absent(said: String) -> Result<Why, String> {
        Ok(Why {
            said,
            broken: false,
        })
    }
}

/// Why `glob`, which matches no Python file the walk kept, matches none: what it does match, of what
/// the walk left out and of what is not Python, or how it is written otherwise than a glob is read:
/// first what its text alone says can never match (a leading `/`, a `../`, a `./` after the first).
pub(crate) fn why_dead(reading: &Reading, glob: &str, project: &Project) -> Result<Why, String> {
    // What its text alone settles comes first, as eess-md says it (task 100): the kernel's. But a
    // glob written whole, from a root given whole, is a path under the root: what is wrong with it
    // is asked of the rest, below, which says to write it from the root or that a segment is misspelt.
    let whole = format!("{}/", project.root.trim_end_matches('/'));
    let under_root = glob.starts_with('/') && glob.starts_with(&whole);
    if let Some(problem) =
        repo_relative_text_problem(glob, "the project's root").filter(|_| !under_root)
    {
        let mend = problem.correction.map_or_else(
            || "name a folder under it, or change the project's root".to_owned(),
            |corrected| format!("write '{corrected}'"),
        );
        return Why::broken(format!("{}: {mend}", problem.cause));
    }
    let read = Glob::new(glob, false)?;
    let ignored = project.ignored.iter().filter(|p| read.is_match(p)).count();
    if ignored > 0 {
        return Why::broken(format!(
            "it matches {} the project's ignore leaves out",
            python_files(ignored)
        ));
    }
    for left in &project.left_out {
        // What lies behind a link is another folder's, or outside the project: never listed here.
        if left.marker().is_none() {
            if glob == left.path || glob.starts_with(&format!("{}/", left.path)) {
                return Why::broken(format!("it names `{}`, {}", left.path, left.reason));
            }
            continue;
        }
        let inside = python_files_under(
            reading,
            &project.root_path.join(&left.path),
            &project.root_path,
        );
        let matched = inside.iter().filter(|p| read.is_match(p)).count();
        if matched > 0 {
            return Why::broken(format!(
                "it matches {} in `{}`, which the walk leaves out: {}",
                python_files(matched),
                left.path,
                left.reason
            ));
        }
    }
    let kept = || project.files.iter().map(|f| f.path.as_str());
    // Written with `\` between its folders, as eess-md says it of a corpus's glob: the kernel's reading of it.
    if let Some((written, _)) = backslashes_as_separators(glob)
        && matches_any(&written, &kept().collect::<Vec<_>>())?
    {
        return Why::broken(format!("{BACKSLASH_IS_AN_ESCAPE}: write '{written}'"));
    }
    let other: Vec<&String> = project.others.iter().filter(|p| read.is_match(p)).collect();
    if let Some(first) = other.first() {
        let more = if other.len() == 1 {
            String::new()
        } else {
            format!(" and {} more", other.len() - 1)
        };
        return Why::absent(format!(
            "it matches no Python file, only others (`{first}`{more})"
        ));
    }
    let folder = glob.trim_end_matches('/');
    if !folder.is_empty() && kept().any(|path| path.starts_with(&format!("{folder}/"))) {
        return Why::broken(format!(
            "it names a folder, and a glob matches files: write '{folder}/**'"
        ));
    }
    let hidden = Glob::new(glob, true)?;
    if let Some(path) = kept().find(|path| hidden.is_match(path)) {
        return Why::broken(format!(
            "`*` and `**` pass over a name that starts with a dot (`{path}`): write that name out"
        ));
    }
    if let Some(rooted) = from_root(glob, project)? {
        return Why::broken(rooted);
    }
    if let Some(as_a_path) = as_a_module(glob, project) {
        return Why::broken(as_a_path);
    }
    Why::absent(
        "no file under the project's root has such a path: a segment is misspelt, or names what is not there".to_owned(),
    )
}

/// What to write for `glob` where it is written from the working directory and would match from the
/// project's root.
fn from_root(glob: &str, project: &Project) -> Result<Option<String>, String> {
    let kept = || project.files.iter().map(|f| f.path.as_str());
    let root = project.root.trim_end_matches('/');
    if let Some(rest) = glob.strip_prefix(&format!("{root}/"))
        && matches_any(rest, &kept().collect::<Vec<_>>())?
    {
        return Ok(Some(format!(
            "a glob is read from the project's root `{root}`: write '{rest}'"
        )));
    }
    Ok(None)
}

/// What to write for `glob` where it is a module's name, as `.excluding()` and `modulesNamed()` take one, and the files of
/// that module are there by its path from the project's root: its package's folder, or its file.
fn as_a_module(glob: &str, project: &Project) -> Option<String> {
    // A file's name is one, though each part of it could be a module's: `legacy.py` is the file that stays gone.
    if !glob.contains('.') || !is_dotted(glob) || glob.ends_with(".py") {
        return None;
    }
    let path = glob.replace('.', "/");
    let kept = || project.files.iter().map(|f| f.path.as_str());
    let written = if kept().any(|file| file.starts_with(&format!("{path}/"))) {
        format!("{path}/**")
    } else if kept().any(|file| file == format!("{path}.py")) {
        format!("{path}.py")
    } else {
        return None;
    };
    Some(format!(
        "it is a module's name, and a glob is a path from the project's root: write '{written}'"
    ))
}

/// A glob's text as it is compared with another's: without the leading `./` a glob reader strips.
fn text_of(glob: &str) -> &str {
    glob.strip_prefix("./").unwrap_or(glob)
}

/// Whether a glob's text names a name that starts with a dot, which `*` and `**` pass over: what it selects, `**` does not
/// leave out.
fn names_a_dot_name(glob: &str) -> bool {
    text_of(glob).split('/').any(|name| name.starts_with('.'))
}

/// Whether `excluded` leaves out all that `selected` selects, by the two texts alone, in one of three forms and no other
/// (the second look at the pull request of plan 0686's task 94: a check that cannot tell all from all but one must not say
/// all): `**`; the selector's own text; and `P/**`, where `P` is a path written out and the selector's text begins with
/// `P/`. A selector that names a dot name is left out by neither the first nor the third.
fn covers(excluded: &str, selected: &str) -> bool {
    let (excluded, selected) = (text_of(excluded), text_of(selected));
    if excluded == selected {
        return true;
    }
    if names_a_dot_name(selected) {
        return false;
    }
    let written_out = |path: &str| {
        !path.is_empty()
            && !path.contains(['*', '?', '[', ']', '{', '}', '(', ')', '!', '+', '@', '\\'])
    };
    excluded == "**"
        || excluded
            .strip_suffix("/**")
            .is_some_and(|path| written_out(path) && selected.starts_with(&format!("{path}/")))
}

/// The filter of the rule that leaves out all that its path filters select, whatever files there are, with what it leaves
/// out, each as the rule writes it: an exclusion that [`covers`] a selecting glob, or that is `**` where none selects. A
/// rule of absence over it can never find anything (ADR-018: what resolves to everything is a finding). What else selects
/// nothing by construction is not asked (bug 1046).
pub(crate) fn leaves_out_all<'r>(
    filters: impl Iterator<Item = &'r PyStep>,
    words: &Words,
) -> Option<(String, String)> {
    let (mut selecting, mut excluding) = (Vec::new(), Vec::new());
    for step in filters {
        let ("resideIn" | "doNotResideIn", PyArgs::Glob(written)) = (step.name, &step.args) else {
            continue;
        };
        let (glob, negated) = negation(written);
        let site = words.called(step.name, &[written]);
        if (step.name == "resideIn") != negated {
            selecting.push((glob, site));
        } else {
            excluding.push((glob, site));
        }
    }
    for (glob, site) in excluding {
        if selecting.is_empty() && text_of(glob) == "**" {
            return Some((
                site,
                "it leaves out every file whose names do not start with a dot".to_owned(),
            ));
        }
        if let Some((_, selector)) = selecting.iter().find(|(selects, _)| covers(glob, selects)) {
            return Some((
                site,
                format!("it leaves out every file that {selector} selects"),
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{matches_all_under, may_match_under};

    /// What a glob may match, and must match, of a folder whose files cannot be listed.
    #[test]
    fn a_glob_is_asked_of_a_folder_that_cannot_be_read() {
        for (glob, may, all) in [
            ("a/locked/**", true, true),
            ("**", true, true),
            ("**/*.py", true, true),
            ("a/**", true, true),
            ("a/*/**", true, true),
            ("./a/locked/**", true, true),
            ("a/locked/*.py", true, false),
            ("a/locked/b/c.py", true, false),
            ("a/l*/b.py", true, false),
            ("{a,b}/locked/x.py", true, false),
            ("a/locked", false, false),
            ("a/*.py", false, false),
            ("a", false, false),
            ("b/**", false, false),
            ("a/open/**", false, false),
        ] {
            assert_eq!(may_match_under(glob, "a/locked"), Ok(may), "may: {glob}");
            assert_eq!(matches_all_under(glob, "a/locked"), Ok(all), "all: {glob}");
        }
        // The project's root itself cannot be read.
        assert_eq!(may_match_under("a/**", ""), Ok(true));
        assert_eq!(matches_all_under("a/**", ""), Ok(false));
        assert_eq!(matches_all_under("**", ""), Ok(true));
    }
}
