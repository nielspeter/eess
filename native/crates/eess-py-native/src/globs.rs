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

/// Whether `glob` may match some file under `folder`, whose files cannot be listed, or which is walked only for
/// what the glob could match there. It says no only of a glob it can read as the reader does: one in which `/` is
/// nothing but what parts its names, and every name is letters, `*` and `?`. Then the glob is taken name by name down
/// to the folder, and must go on after it. Any other glob may: a `\` or a class can hold a `/` that parts no name
/// (`app\/b`, `app[/]b`), a brace or a group can hold several, a `!` negates, and a name that holds `**` reaches any
/// number of folders (alone, and joined to a dot at the head of a glob, `**.gen.py`, picomatch's reading).
///
/// The reader decides what a glob matches, never this. It was wrong twice by reading more of a glob's text than this
/// (the reviews of task 107's second pull request, B1 and B2), so it reads no more: where this says no, the reader
/// matches no path under the folder, which a test holds over the reader's odd shapes.
pub(crate) fn may_match_under(glob: &str, folder: &str) -> Result<bool, String> {
    if folder.is_empty() || glob.contains(NOT_ONLY_NAMES) {
        return Ok(true);
    }
    let mut written = glob.trim_start_matches("./").split('/');
    for name in folder.split('/') {
        match written.next() {
            None => return Ok(false),
            Some(part) if part.contains("**") => return Ok(true),
            Some(part) if !Glob::new(part, false)?.is_match(name) => return Ok(false),
            Some(_) => {}
        }
    }
    Ok(written.next().is_some())
}

/// What a glob holds where a `/` in it may be other than what parts two names, or a name other than letters, `*` and
/// `?`: [`may_match_under`] judges no such glob.
const NOT_ONLY_NAMES: [char; 5] = ['\\', '[', '{', '(', '!'];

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
        // Bounded by the question first (ADR-016 clause 6): a folder left out is walked only where the glob could
        // match under it, so a glob of the project's own folders never walks a venv or `node_modules`.
        if !may_match_under(glob, &left.path)? {
            continue;
        }
        let entries = project.bounds.walked;
        let folder = project.root_path.join(&left.path);
        let Some(inside) = python_files_under(reading, &folder, &project.root_path, entries) else {
            // The walk gave up, and a rule of absence turns on what it would have found: the uncertain side is that
            // the glob is at fault, never that what it names is not there (ADR-016 clause 1; spike 1026).
            // What clears it turns on how the glob is written: one that begins with the folder left out is about
            // what eess-py does not read; any other is cleared by beginning with the one folder it is about.
            let written = glob.trim_start_matches("./");
            let names_it = written == left.path || written.starts_with(&format!("{}/", left.path));
            let mend = if names_it {
                "the rule is about a folder that eess-py does not read, so nothing can be said of what it holds: write the rule about the project's own folders"
            } else {
                "begin the glob with the one folder it is about, as 'app/**' does, for a glob that begins with `**`, a `*`, a brace or a group is looked for there too"
            };
            return Why::broken(format!(
                "it may match files in `{}`, which the walk leaves out ({}) and which holds more than {entries} entries, so it was not read: {mend}",
                left.path, left.reason
            ));
        };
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

/// The filter of the rule that leaves out all that a selecting glob of it selects, with what it leaves out, each as the rule
/// writes it: an exclusion whose text is the selecting glob's own, which is a comparison of two texts and no reading of a glob.
/// A rule of absence over it can never find anything (ADR-018: what resolves to everything is a finding). Whether one glob
/// covers another otherwise is the glob reader's to say, and is not asked here: two readings of the texts beside the reader
/// each failed rules that can fail (bug 1046).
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
    excluding.into_iter().find_map(|(glob, site)| {
        let same = |(selects, _): &&(&str, String)| text_of(selects) == text_of(glob);
        let (_, selector) = selecting.iter().find(same)?;
        Some((
            site,
            format!("it leaves out every file that {selector} selects"),
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::{matches_all_under, may_match_under};
    use eess_kernel::glob::Glob;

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

    /// The gate never knows better than the reader: wherever [`may_match_under`] says that a glob cannot match under a
    /// folder, the reader matches no path under that folder. Held over the shapes of
    /// `native/conformance/record/py/glob_gate_shapes.json`, which the reference evaluator's twin of this test reads too
    /// (`test_glob_gate.py`): the globs two reviews wrote, and every glob made of one to three of the reader's odd names,
    /// those with an escape or a class among them (a `/` that parts no name), each as it is and after `./` and `././`,
    /// against paths under nine folders. A glob the reader refuses is no glob of a rule's.
    #[test]
    fn where_the_gate_says_no_the_reader_matches_nothing_under_the_folder() {
        let shapes: serde_json::Value = serde_json::from_str(include_str!(
            "../../../conformance/record/py/glob_gate_shapes.json"
        ))
        .unwrap();
        let of = |key: &str| -> Vec<String> {
            let listed = shapes[key].as_array().unwrap().iter();
            listed
                .map(|text| text.as_str().unwrap().to_owned())
                .collect()
        };
        let (folders, under, names, odd) = (
            of("folders"),
            of("under"),
            of("names"),
            of("names of a slash that parts no name"),
        );
        let mut made: Vec<String> = of("reviewed");
        let every: Vec<&String> = names.iter().chain(&odd).collect();
        for one in &every {
            made.push((*one).clone());
            for two in &every {
                made.push(format!("{one}/{two}"));
            }
        }
        for one in &names {
            for two in &names {
                made.extend(names.iter().map(|three| format!("{one}/{two}/{three}")));
            }
        }
        let globs: Vec<String> = of("before each")
            .iter()
            .flat_map(|before| made.iter().map(move |glob| format!("{before}{glob}")))
            .collect();
        let (mut refused, mut said_no, mut wrong) = (0, 0, Vec::new());
        for glob in &globs {
            let Ok(reader) = Glob::new(glob, false) else {
                refused += 1;
                continue;
            };
            for folder in &folders {
                if may_match_under(glob, folder) != Ok(false) {
                    continue;
                }
                said_no += 1;
                let paths = under.iter().map(|file| format!("{folder}/{file}"));
                wrong.extend(
                    paths
                        .filter(|path| reader.is_match(path))
                        .map(|path| format!("{glob} matches {path}")),
                );
            }
        }
        assert_eq!(
            wrong,
            Vec::<String>::new(),
            "the gate says that these cannot match under the folder"
        );
        // It is asked of something: most of the globs are read, and the gate says no thousands of times.
        assert!(
            refused * 2 < globs.len() && said_no > 5_000,
            "{refused} refused of {}, {said_no} noes",
            globs.len()
        );
        // The reader does match what the gate may not rule out: a `**` joined to a dot, an escaped `/`, a class of one.
        for (glob, path) in [
            ("**.x.py", "env/b/c.x.py"),
            ("app\\/b/c.py", "app/b/c.py"),
            ("app[/]b/c.py", "app/b/c.py"),
        ] {
            assert!(Glob::new(glob, false).unwrap().is_match(path), "{glob}");
            let folder = path.split('/').next().unwrap();
            assert_eq!(may_match_under(glob, folder), Ok(true), "{glob}");
        }
    }
}
