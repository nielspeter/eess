//! What a rule's globs match of the project, and why one matches nothing (plan 0686, task 35; spike
//! 0695 points 7 and 9). A glob in a selector (`resideIn`, `doNotResideIn`) or in `project({ ignore })`
//! that matches no Python file the walk read is a fault, never an answer: it narrows the rule to
//! nothing, or leaves out nothing it was written to leave out.
use eess_kernel::glob::{Glob, negation};

use crate::plan::{PyArgs, PyStep};
use crate::project::{Project, python_files_under};

/// A glob of the rule that matches no file: how the rule writes it, why it matches nothing, and
/// whether it left the selection empty or only leaves nothing out.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct DeadGlob {
    pub site: String,
    pub diagnosis: String,
    pub selects: bool,
}

/// The dead globs of the rule's path filters, then of its project's `ignore`, in the order written.
/// None where the walk kept no Python file: the kernel's zero-loaded finding says that.
pub(crate) fn dead<'r>(
    filters: impl Iterator<Item = &'r PyStep>,
    ignore: &[String],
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
        if !matches_any(glob, &kept)? {
            dead.push(DeadGlob {
                site: format!("{}('{written}')", step.name),
                diagnosis: diagnosis(glob, project)?,
                selects: (step.name == "resideIn") != negated,
            });
        }
    }
    let walked: Vec<&str> = kept
        .into_iter()
        .chain(project.ignored.iter().map(String::as_str))
        .collect();
    for glob in ignore {
        if !matches_any(glob, &walked)? {
            dead.push(DeadGlob {
                site: format!("project({{ ignore }}) glob '{glob}'"),
                diagnosis: diagnosis(glob, project)?,
                selects: false,
            });
        }
    }
    Ok(dead)
}

fn matches_any(glob: &str, paths: &[&str]) -> Result<bool, String> {
    let glob = Glob::new(glob, false)?;
    Ok(paths.iter().any(|path| glob.is_match(path)))
}

/// Why the glob of a condition's target names no file the walk kept, if it names none.
pub(crate) fn names_nothing(glob: &str, project: &Project) -> Result<Option<String>, String> {
    let kept: Vec<&str> = project.files.iter().map(|f| f.path.as_str()).collect();
    if matches_any(glob, &kept)? {
        return Ok(None);
    }
    diagnosis(glob, project).map(Some)
}

fn python_files(n: usize) -> String {
    format!("{n} Python file{}", if n == 1 { "" } else { "s" })
}

/// Why `glob`, which matches no Python file the walk kept, matches none: what it does match, of what
/// the walk left out and of what is not Python, or how it is written otherwise than a glob is read.
pub(crate) fn diagnosis(glob: &str, project: &Project) -> Result<String, String> {
    let read = Glob::new(glob, false)?;
    let ignored = project.ignored.iter().filter(|p| read.is_match(p)).count();
    if ignored > 0 {
        return Ok(format!(
            "it matches {} the project's ignore leaves out",
            python_files(ignored)
        ));
    }
    for left in &project.left_out {
        // What lies behind a link is another folder's, or outside the project: never listed here.
        if !left.folder {
            if glob == left.path || glob.starts_with(&format!("{}/", left.path)) {
                return Ok(format!("it names `{}`, {}", left.path, left.reason));
            }
            continue;
        }
        let inside = python_files_under(&project.root_path.join(&left.path), &project.root_path);
        let matched = inside.iter().filter(|p| read.is_match(p)).count();
        if matched > 0 {
            return Ok(format!(
                "it matches {} in `{}`, which the walk leaves out: {}",
                python_files(matched),
                left.path,
                left.reason
            ));
        }
    }
    let other: Vec<&String> = project.others.iter().filter(|p| read.is_match(p)).collect();
    if let Some(first) = other.first() {
        return Ok(format!(
            "it matches no Python file, only others (`{first}`{})",
            if other.len() == 1 {
                String::new()
            } else {
                format!(" and {} more", other.len() - 1)
            }
        ));
    }
    let kept = || project.files.iter().map(|f| f.path.as_str());
    let folder = glob.trim_end_matches('/');
    if !folder.is_empty() && kept().any(|path| path.starts_with(&format!("{folder}/"))) {
        return Ok(format!(
            "it names a folder, and a glob matches files: write '{folder}/**'"
        ));
    }
    let hidden = Glob::new(glob, true)?;
    if let Some(path) = kept().find(|path| hidden.is_match(path)) {
        return Ok(format!(
            "`*` and `**` pass over a name that starts with a dot (`{path}`): write that name out"
        ));
    }
    let root = project.root.trim_end_matches('/');
    if let Some(rest) = glob.strip_prefix(&format!("{root}/"))
        && matches_any(rest, &kept().collect::<Vec<_>>())?
    {
        return Ok(format!(
            "a glob is read from the project's root `{root}`: write '{rest}'"
        ));
    }
    Ok("no file under the project's root has such a path: a segment is misspelt, or names what is not there".to_owned())
}
