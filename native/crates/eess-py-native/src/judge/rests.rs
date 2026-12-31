//! What the verdict of an eess-py rule rests on (plan 0686, task 42), said beside it and never a finding
//! (`eess_kernel::notes`): what the walk read and what it left out, which environment the rule was judged in and what that
//! holds nothing for, what of a rule's names no source says, and of how many variables a rule asks no hint. A green that says
//! none of them reads the same over an empty environment as over the right one.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use eess_kernel::notes::{Looked, Note, Told, listed};

use crate::PyVersion;
use crate::defined::{Unchecked, is_ours};
use crate::globs::python_files;
use crate::modules::Modules;
use crate::project::{self, Left, Marker, Project, Read, from_cwd, named, normal};
use crate::resolve::{Decline, Environment, Found, Root};
use crate::unread;

/// How many of the names that are no package's to give a note says, the rest of them counted.
const OTHERS: usize = 3;

/// What the walk left out that holds Python, or may, as a sentence lists it: each path from the working directory with why and
/// how many Python files it holds. `None`: it left no Python out, and a folder that holds none (a `__pycache__`) is not said.
/// A file that is no `.py` file is said by its kind ([`not_read`]).
fn left_out(project: &Project) -> Option<String> {
    // A venv is in nobody's doubt, and `leftOut` holds it.
    let held = (project.left_out.iter())
        .filter(|left| left.files != Some(0) && left.what != Left::Folder(Marker::Venv))
        .filter(|left| !matches!(left.what, Left::Unread(_)));
    let items: Vec<String> = held
        .map(|left| {
            // An `ignore` is a glob from the project's root, and no path.
            let path = match left.what {
                Left::Ignored => left.path.clone(),
                Left::Folder(_) | Left::Link | Left::Unreadable | Left::Unread(_) => {
                    from_cwd(&project.root, &left.path)
                }
            };
            let files = match (left.files, left.more_than) {
                (Some(n), _) => format!(", {}", python_files(n)),
                // Read no further than its bound: how many Python files it holds is not known, and is said so.
                (None, Some(entries)) => format!(", more than {entries} entries, not counted"),
                (None, None) => String::new(),
            };
            format!("`{path}` ({}{files})", left.reason)
        })
        .collect();
    (!items.is_empty()).then(|| listed(&items, ", "))
}

/// What holds Python and is no `.py` file, each kind with its count and the first of its files, as a clause after what was read
/// (bug 0931); nothing where there is none.
fn not_read(project: &Project) -> String {
    let of = |kind: unread::Unread| {
        let each = project.left_out.iter();
        let each = each.filter(move |left| left.what == Left::Unread(kind));
        let mut names: Vec<String> = each
            .map(|left| format!("`{}`", from_cwd(&project.root, &left.path)))
            .collect();
        let count = names.len();
        names.truncate(OTHERS);
        names.extend((count > OTHERS).then(|| format!("and {} more", count - OTHERS)));
        (count > 0).then(|| format!("{} ({})", kind.counted(count), names.join(", ")))
    };
    let kinds: Vec<String> = unread::KINDS.into_iter().filter_map(of).collect();
    if kinds.is_empty() {
        return String::new();
    }
    format!(
        "; not read, for eess-py reads only `.py` files: {}",
        kinds.join(", ")
    )
}

/// Why a project whose walk kept no Python file is one, said after the kernel's own words of a source that loaded nothing.
pub(super) fn no_python(project: &Project) -> String {
    let left = left_out(project).map_or_else(String::new, |left| {
        format!(" but in what the walk leaves out: {left}")
    });
    format!(
        "No Python file lies under the project's root `{}`{left}{}.",
        project.root,
        not_read(project)
    )
}

/// What the walk read, and what it left out.
pub(super) fn walked(project: &Project) -> Note {
    let left = left_out(project).map_or_else(String::new, |left| format!("; left out {left}"));
    Note::says(format!(
        "read {} under `{}`{left}{}",
        python_files(project.files.len()),
        named(&normal(&project.root_path)),
        not_read(project)
    ))
}

/// The folders of the project that its modules are imported from, each with why it is one, in the host's words (ADR-026
/// clause 2; bug 1080): those every run of pytest shares, and what each run adds for its own files. What "resolved as Python
/// does" rests on, so it is said of every run: a folder nobody named may be one.
pub(super) fn roots(project: &Project, runs: &[&[Root]]) -> Note {
    // What every run has, in the first one's order; and what is not every run's, each once, in the runs' order.
    let in_every = |root: &&Root| {
        runs.iter()
            .all(|run| run.iter().any(|other| other.path == root.path))
    };
    let first = runs.first().copied().unwrap_or_default();
    let shared: Vec<&Root> = first.iter().filter(in_every).collect();
    let mut added: Vec<&Root> = Vec::new();
    for root in runs.iter().flat_map(|run| run.iter()) {
        if !in_every(&root) && !added.iter().any(|seen| seen.path == root.path) {
            added.push(root);
        }
    }
    // A note is read beside every run: it names eight of what every run has and three of what the runs add, which are alike,
    // each with its reason in short. The finding that turns on a root says its reason whole.
    let said = |root: &&Root| {
        let shown = project::root_shown(project, root);
        format!("`{shown}` ({})", in_short(&root.reason))
    };
    let each = |roots: &[&Root]| listed(&roots.iter().map(said).collect::<Vec<_>>(), ", ");
    let first_of = |roots: &[&Root]| {
        let more = roots.len().saturating_sub(OTHERS);
        let mut first: Vec<String> = roots.iter().take(OTHERS).map(said).collect();
        first.extend((more > 0).then(|| format!("and {more} more")));
        first.join(", ")
    };
    let folders = |count: usize| if count == 1 { "folder" } else { "folders" };
    let own = match shared.len() {
        0 if added.is_empty() => {
            "the project's modules are imported from no folder of its own: no root is given"
                .to_owned()
        }
        0 => "the project's modules are imported from no folder that every run of pytest shares"
            .to_owned(),
        count => format!(
            "the project's modules are imported from {count} {} (its roots): {}",
            folders(count),
            each(&shared)
        ),
    };
    let added = match added.len() {
        0 => String::new(),
        count => format!(
            "; each run of pytest adds its own for the files it collects, {count} {}: {}",
            folders(count),
            first_of(&added)
        ),
    };
    Note {
        project: Some(named(&normal(&project.root_path))),
        ..Note::says(format!("{own}{added}"))
    }
}

/// A root's reason as a note says it: the host writes what it is, then `: ` and how that is so, and a note says the first. A
/// `: ` in a name the reason quotes, between backticks, parts nothing.
fn in_short(reason: &str) -> &str {
    let mut places = reason.match_indices(": ").map(|(at, _)| at);
    let outside = |at: &usize| reason[..*at].matches('`').count().is_multiple_of(2);
    places.find(outside).map_or(reason, |at| &reason[..at])
}

/// How a module is held: by none of the runs, by one, or it is not known. What the environment's own finders might serve, though
/// no folder holds it, is held by none: which they are is the environment's ([`servers`]), and one that starts a tool serves nothing.
#[derive(Clone, Copy)]
enum Held {
    Yes,
    No(Apart),
    NotKnown,
}

/// Whose a module is that no run holds, where no package is missing.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Apart {
    No,
    /// The project's own: a package of its lacks it, or a file of its is on no path given.
    Own,
    /// The standard library's by its name, which this Python does not have: another platform's, for one.
    Python,
}

/// Whether `module` is held, asked by its whole name: what a namespace package holds of it is not known from the package's.
fn held(module: &str, runs: &[Modules<'_>]) -> Held {
    let mut not_known = false;
    let mut apart = Apart::No;
    for modules in runs {
        match modules.find_named(module) {
            // Where the folder of the standard library is read, what is its own by the name alone is no module of this Python's.
            Found::Stdlib if !module.contains('.') => {
                if !matches!(modules.find_named("json"), Found::File { .. }) {
                    return Held::Yes;
                }
                apart = Apart::Python;
            }
            Found::NotFound
            | Found::Declined {
                reason: Decline::MetaPathFinder | Decline::PthImport,
                ..
            } => {
                let over = module.rsplit_once('.');
                match over.map(|(over, _)| modules.find_named(over)) {
                    // A module that is no package holds none, but by what it does as it runs (`six.moves`).
                    Some(Found::File { package: false, .. }) => not_known = true,
                    Some(found) if is_ours(&found, modules) => apart = Apart::Own,
                    _ => {}
                }
            }
            Found::Declined { .. } => not_known = true,
            _ => return Held::Yes,
        }
    }
    if not_known {
        Held::NotKnown
    } else {
        Held::No(apart)
    }
}

/// The shortest part of `module` that is not held, and how that is not: a package that nothing holds holds none of its modules.
fn lacking<'m>(module: &'m str, runs: &[Modules<'_>]) -> Option<(&'m str, Held)> {
    if matches!(held(module, runs), Held::Yes) {
        return None;
    }
    let dots = module.match_indices('.').map(|(at, _)| at);
    let (part, how) = dots.chain([module.len()]).find_map(|end| {
        let part = &module[..end];
        match held(part, runs) {
            Held::Yes => None,
            not => Some((part, not)),
        }
    })?;
    let is_own = || runs.iter().any(|modules| modules.is_off_the_path(module));
    let how = match how {
        Held::No(Apart::No) if is_own() => Held::No(Apart::Own),
        how => how,
    };
    Some((part, how))
}

/// What of the environment's own might serve a module that no folder holds: its import finders, and what its `.pth` files run.
fn servers(environment: &Environment) -> Option<String> {
    let finders = environment.meta_path_finders.iter();
    let finders = finders.map(|finder| format!("the import finder `{finder}`"));
    let files = environment.pth_import_files.iter();
    let files = files.map(|file| format!("what `{file}` runs"));
    let unnamed =
        environment.pth_import_files.is_empty() && !environment.pth_import_lines.is_empty();
    let unnamed = unnamed.then(|| "what a `.pth` line runs".to_owned());
    let mut each: Vec<String> = finders.chain(files).chain(unnamed).collect();
    let more = each.len().saturating_sub(OTHERS);
    each.truncate(OTHERS);
    each.extend((more > 0).then(|| format!("{more} more")));
    let last = each.pop()?;
    Some(if each.is_empty() {
        last
    } else {
        format!("{} or {last}", each.join(", "))
    })
}

/// What the files import of a name that is not held.
struct Lacked {
    /// How the first of them is not held.
    how: Held,
    modules: BTreeSet<String>,
    files: BTreeSet<usize>,
    /// Whether each import of it is under `TYPE_CHECKING`; and whether each is there or in a `try` that catches `ImportError`.
    for_types: bool,
    may_fail: bool,
}

/// Names that are not held, as a note says them.
#[derive(Default)]
struct Names {
    /// Each with how many files import it.
    names: Vec<(usize, String)>,
    modules: usize,
}

impl Names {
    fn add(&mut self, name: &str, lacked: &Lacked) {
        self.names.push((lacked.files.len(), format!("`{name}`")));
        self.modules += lacked.modules.len();
    }

    /// The names, those most files import first.
    fn in_order(mut self) -> (usize, Vec<String>) {
        self.names
            .sort_by(|(more, one), (less, other)| (less, one).cmp(&(more, other)));
        let names = self.names.into_iter().map(|(_, name)| name).collect();
        (self.modules, names)
    }
}

/// What the files import by its name, and which of it is not held.
#[derive(Default)]
struct Imported<'p> {
    modules: usize,
    /// By the part of the name that is not held.
    lacked: BTreeMap<&'p str, Lacked>,
    /// How many files say nothing of what they import.
    without_facts: usize,
}

impl<'p> Imported<'p> {
    fn by(project: &'p Project, runs: &[Modules<'_>]) -> Self {
        let mut imported = Self::default();
        let mut asked: BTreeMap<&str, Option<(&str, Held)>> = BTreeMap::new();
        for (at, file) in project.files.iter().enumerate() {
            let Read::Facts(facts) = &file.read else {
                imported.without_facts += 1;
                continue;
            };
            for import in facts.imports.iter().filter(|import| import.level == 0) {
                let Some(module) = import.module.as_deref() else {
                    continue;
                };
                let answer = asked.entry(module).or_insert_with(|| lacking(module, runs));
                let Some((part, how)) = answer else {
                    continue;
                };
                let lacked = imported.lacked.entry(part).or_insert_with(|| Lacked {
                    how: *how,
                    modules: BTreeSet::new(),
                    files: BTreeSet::new(),
                    for_types: true,
                    may_fail: true,
                });
                lacked.modules.insert(module.to_owned());
                lacked.files.insert(at);
                let context = import.context;
                lacked.for_types &= context.type_checking;
                lacked.may_fail &= context.type_checking || context.try_import_error;
            }
        }
        imported.modules = asked.len();
        imported
    }
}

/// Which environment the rules were judged in, by the folders of installed packages on its path, and which of the modules the
/// project's files import it holds, each asked by its whole name, as no run's roots do either: on a workspace of many members
/// the number of lines not judged was the only sign of an environment with four of them installed (plan 0686, the trial on a
/// workspace). `install`: the command that installs every package of the project, where its host knows one. None where no file
/// imports a module by its name.
pub(super) fn environment(
    project: &Project,
    runs: &[Modules<'_>],
    environment: &Environment,
    version: PyVersion,
    install: Option<&str>,
) -> Option<Note> {
    let Imported {
        modules: imported,
        lacked,
        without_facts,
    } = Imported::by(project, runs);
    if imported == 0 {
        return None;
    }
    let (mut missing, mut not_known) = (Names::default(), Names::default());
    let mut others = [
        ("of the project's own", Names::default()),
        ("for type checkers only", Names::default()),
        ("in a `try` that catches `ImportError`", Names::default()),
        (
            "that this Python's standard library lacks",
            Names::default(),
        ),
    ];
    for (part, lacked) in &lacked {
        let into = match lacked.how {
            Held::NotKnown => &mut not_known,
            Held::No(Apart::Own) => &mut others[0].1,
            _ if lacked.for_types => &mut others[1].1,
            _ if lacked.may_fail => &mut others[2].1,
            Held::No(Apart::Python) => &mut others[3].1,
            Held::No(Apart::No) | Held::Yes => &mut missing,
        };
        into.add(part, lacked);
    }
    let mut said = Vec::new();
    // A package that is missing takes each of its modules with it, so there may be fewer names than modules.
    let under = |modules: usize, names: &[String]| {
        let fewer = names.len() < modules;
        let name = if names.len() == 1 { "name" } else { "names" };
        fewer.then(|| format!(", under {} {name}", names.len()))
    };
    let (lacking, names) = missing.in_order();
    if lacking > 0 {
        let under = under(lacking, &names).unwrap_or_default();
        let with = install.map_or_else(String::new, |command| format!(" (`{command}`)"));
        let names = listed(&names, ", ");
        let imported =
            format!("{lacking} of the {imported} modules the files import{under} ({names})");
        let what = match servers(environment) {
            None => format!("nothing holds {imported}"),
            Some(by) => {
                let them = if lacking == 1 { "it" } else { "them" };
                format!("no folder holds {imported}, and whether {by} serves {them} is not known")
            }
        };
        said.push(format!(
            "{what}: run the rules where their packages are installed{with}"
        ));
    }
    let (unknown, names) = not_known.in_order();
    if unknown > 0 {
        let under = under(unknown, &names).unwrap_or_default();
        said.push(format!(
            "it is not known whether the environment holds {unknown} of the {imported} modules the files import{under} ({})",
            listed(&names, ", ")
        ));
    }
    let apart: usize = others.iter().map(|(_, names)| names.modules).sum();
    if said.is_empty() {
        let found = imported - apart;
        said.push(if apart == 0 {
            format!("every module the files import is found ({imported})")
        } else {
            format!("{found} of the {imported} modules the files import are found")
        });
    }
    if apart > 0 {
        let each = others.into_iter().filter(|(_, names)| names.modules > 0);
        let each = each.map(|(whose, names)| {
            let (_, names) = names.in_order();
            let count = names.len();
            let more = names.len().saturating_sub(OTHERS);
            let mut first: Vec<String> = names.into_iter().take(OTHERS).collect();
            first.extend((more > 0).then(|| format!("and {more} more")));
            format!("{count} {whose} ({})", first.join(", "))
        });
        said.push(format!(
            "counted apart: {}",
            each.collect::<Vec<_>>().join(", ")
        ));
    }
    if without_facts > 0 {
        said.push(format!(
            "the imports of {} that could not be read as Python are not counted",
            python_files(without_facts)
        ));
    }
    let judged = format!(
        "imports resolved as Python {} does, with {}",
        version.name(),
        packages(project, environment)
    );
    Some(Note {
        project: Some(named(&normal(&project.root_path))),
        ..Note::says(format!("{judged}: {}", said.join("; ")))
    })
}

/// The folders of installed packages on the environment's path, as a note says them.
fn packages(project: &Project, environment: &Environment) -> String {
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
    let folders = environment.sys_path.iter().filter(holds_packages);
    let folders: Vec<String> = folders.map(shown).collect();
    if folders.is_empty() {
        "no folder of installed packages on its path".to_owned()
    } else {
        format!("the packages in {}", listed(&folders, ", "))
    }
}

/// What no source says of the names the rule asks for, so that one of them that names nothing passes; but for a name that the
/// rule found used (`used`), which is spelt as the code spells it.
pub(super) fn not_checked(names: &[Unchecked], used: &BTreeSet<String>) -> Option<Note> {
    let names = names.iter().filter(|name| !used.contains(&name.name));
    let names: Vec<String> = names.map(|name| name.what.clone()).collect();
    (!names.is_empty()).then(|| Note {
        told: Told::Together(names),
        ..Note::says("not checked, so that a misspelling would pass: ".to_owned())
    })
}

/// How much of what it is about the rule `looked` at: of the `of` `subjects` there are, in as many of the Python files as `files`.
pub(super) fn looked(
    project: &Project,
    looked: Looked,
    of: u64,
    subjects: &str,
    files: usize,
) -> Note {
    let count = match (looked.examined, of) {
        (0, 0) => "no".to_owned(),
        (0, of) => format!("none of {of}"),
        (1, 1) => "the only".to_owned(),
        (examined, of) if examined == of => format!("all {of}"),
        (examined, of) => format!("{examined} of the {of}"),
    };
    let read = project.files.len();
    let file = if read == 1 { "file" } else { "files" };
    let text = if matches!(subjects, "module" | "modules") {
        format!("{count} Python {file} read")
    } else if looked.examined == 0 {
        format!("{count} {subjects} in the {} read", python_files(read))
    } else if read == 1 {
        format!("{count} {subjects}, in the Python file read")
    } else {
        format!("{count} {subjects}, in {files} of the {read} Python files read")
    };
    Note {
        told: Told::Least(looked),
        ..Note::says(text)
    }
}

/// How often a condition of the rule `named` let an import by because the rule declares its name missing, each name with its
/// count: what a pass rests on (plan 0686, task 92). It counts conditions, and says nothing of the rule's verdict: another
/// condition may be red on the same import.
pub(super) fn passed_as_declared(named: &str, passed: &BTreeMap<String, usize>) -> Option<Note> {
    let imports: usize = passed.values().sum();
    let each: Vec<String> = passed
        .iter()
        .map(|(name, count)| format!("`{name}` ({count})"))
        .collect();
    (imports > 0).then(|| {
        Note::says(format!(
            "`{named}`: a condition let an import by {imports} time{} on what the rule declares missing: {}",
            if imports == 1 { "" } else { "s" },
            listed(&each, ", ")
        ))
    })
}

/// What the rule `named` is taken at its word for: each class that it names an enumeration and nothing here holds, with how many
/// variables no hint is asked of for it.
pub(super) fn on_its_word(named: &str, names: &BTreeMap<String, usize>) -> Option<Note> {
    let each = names
        .iter()
        .map(|(name, count)| format!("`{name}` ({count})"));
    let each: Vec<String> = each.collect();
    (!each.is_empty()).then(|| {
        Note::says(format!(
            "`{named}` takes a class for an enumeration on the rule's word, for nothing in this environment holds it, and asks its members no hint: {}",
            listed(&each, ", ")
        ))
    })
}

/// Of how many of the variables examined the rule `named` asks no hint.
pub(super) fn asked_no_hint(named: &str, none: usize, examined: usize) -> Option<Note> {
    (none > 0).then(|| {
        Note::says(format!(
            "`{named}` asks no hint of {none} of the {examined} variables it examined: members of an enumeration, types a call declares, `_`, and names like `__all__`"
        ))
    })
}
