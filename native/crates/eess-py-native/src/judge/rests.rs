//! What the verdict of an eess-py rule rests on (plan 0686, task 42), said beside it and never a finding
//! (`eess_kernel::notes`): what the walk read and what it left out, which environment the rule was judged in and what that
//! holds nothing for, what of a rule's names no source says, and of how many variables a rule asks no hint. A green that says
//! none of them reads the same over an empty environment as over the right one.
use std::collections::BTreeSet;
use std::path::Path;

use eess_kernel::notes::Note;

use super::Judging;
use crate::PyVersion;
use crate::globs::python_files;
use crate::project::{Left, Project, Read, from_cwd, named, normal};
use crate::resolve::{Environment, Found, first_name};

/// How many of what it lists a note names, the rest counted: a note is read beside every run.
const NAMED: usize = 8;

/// A note that warns of nothing.
fn says(text: String) -> Note {
    Note { text, warns: false }
}

/// `items` as a note lists them, the first of them and then how many more.
fn listed(items: &[String], between: &str) -> String {
    let first = items.iter().take(NAMED).map(String::as_str);
    let more = items.len().saturating_sub(NAMED);
    let more = (more > 0).then(|| format!("and {more} more"));
    first
        .chain(more.as_deref())
        .collect::<Vec<_>>()
        .join(between)
}

/// What the walk left out that holds Python, or may, as a sentence lists it: each path from the working directory with why and
/// how many Python files it holds. `None`: it left no Python out, and a folder that holds none (a `__pycache__`) is not said.
fn left_out(project: &Project) -> Option<String> {
    let held = project.left_out.iter().filter(|left| left.files != Some(0));
    let items: Vec<String> = held
        .map(|left| {
            // An `ignore` is a glob from the project's root, and no path.
            let path = match left.what {
                Left::Ignored => left.path.clone(),
                Left::Folder(_) | Left::Link | Left::Unreadable => {
                    from_cwd(&project.root, &left.path)
                }
            };
            let files = left
                .files
                .map_or_else(String::new, |n| format!(", {}", python_files(n)));
            format!("`{path}` ({}{files})", left.reason)
        })
        .collect();
    (!items.is_empty()).then(|| listed(&items, ", "))
}

/// Why a project whose walk kept no Python file is one, said after the kernel's own words of a source that loaded nothing.
pub(super) fn no_python(project: &Project) -> String {
    let nothing = format!(
        "No Python file lies under the project's root `{}`",
        project.root
    );
    left_out(project).map_or_else(
        || format!("{nothing}."),
        |left| format!("{nothing} but in what the walk leaves out: {left}."),
    )
}

/// What the walk read, and what it left out.
pub(super) fn walked(project: &Project) -> Note {
    let left = left_out(project).map_or_else(String::new, |left| format!("; left out {left}"));
    says(format!(
        "read {} under `{}`{left}",
        python_files(project.files.len()),
        named(&normal(&project.root_path))
    ))
}

/// Which environment the rules were judged in, by the folders of installed packages on its path, and for how many of the
/// packages the project's files import it holds nothing, as no run's roots do: on a workspace of many members the number of
/// lines not judged was the only sign of an environment with four of them installed (plan 0686, the trial on a workspace).
pub(super) fn environment(
    project: &Project,
    runs: &[Judging],
    environment: &Environment,
    version: PyVersion,
) -> Note {
    let mut imported: BTreeSet<String> = BTreeSet::new();
    let mut without_facts = 0;
    for file in &project.files {
        let Read::Facts(facts) = &file.read else {
            without_facts += 1;
            continue;
        };
        let absolute = facts.imports.iter().filter(|import| import.level == 0);
        let modules = absolute.filter_map(|import| import.module.as_deref());
        imported.extend(modules.map(first_name));
    }
    let (mut missing, mut not_known) = (Vec::new(), Vec::new());
    for name in &imported {
        let mut known = true;
        let found = runs.iter().any(|run| match run.resolver.find(name) {
            Found::NotFound => false,
            Found::Declined { .. } => {
                known = false;
                false
            }
            _ => true,
        });
        if !found {
            let lacking = if known { &mut missing } else { &mut not_known };
            lacking.push(format!("`{name}`"));
        }
    }
    let holds_packages = |path: &&std::path::PathBuf| {
        let name = path.file_name().and_then(std::ffi::OsStr::to_str);
        matches!(name, Some("site-packages" | "dist-packages"))
    };
    let shown = |path: &std::path::PathBuf| {
        let from_here = path
            .strip_prefix(&project.cwd)
            .map_or(path.as_path(), Path::new);
        format!("`{}`", from_here.display())
    };
    let folders: Vec<String> = environment
        .sys_path
        .iter()
        .filter(holds_packages)
        .map(shown)
        .collect();
    let packages = if folders.is_empty() {
        "no folder of installed packages on its path".to_owned()
    } else {
        format!("the packages in {}", listed(&folders, ", "))
    };
    let judged = format!(
        "imports resolved as Python {} does, with {packages}",
        version.name()
    );
    let names = imported.len();
    let mut said = Vec::new();
    if !missing.is_empty() {
        said.push(format!(
            "nothing holds {} of the {names} names the files import ({}), and a rule needs an environment with every package of the workspace installed to judge what such an import is",
            missing.len(),
            listed(&missing, ", ")
        ));
    }
    if !not_known.is_empty() {
        said.push(format!(
            "whether it holds {} of the {names} names the files import is not known ({})",
            not_known.len(),
            listed(&not_known, ", ")
        ));
    }
    if said.is_empty() {
        said.push(format!("every name the files import is found ({names})"));
    }
    if without_facts > 0 {
        said.push(format!(
            "the imports of {} that could not be read as Python are not counted",
            python_files(without_facts)
        ));
    }
    says(format!("{judged}: {}", said.join("; ")))
}

/// What no source says of the names the rule asks for, so that one of them that names nothing passes.
pub(super) fn not_checked(names: &[String]) -> Option<Note> {
    (!names.is_empty()).then(|| {
        says(format!(
            "not checked of the names a rule asks for: {}",
            listed(names, "; ")
        ))
    })
}

/// Of how many of the variables examined the rule `named` asks no hint.
pub(super) fn asked_no_hint(named: &str, none: usize, examined: usize) -> Option<Note> {
    (none > 0).then(|| {
        says(format!(
            "`{named}` asks no hint of {none} of the {examined} variables it examined: members of an enumeration, types a call declares, `_`, and names like `__all__`"
        ))
    })
}
