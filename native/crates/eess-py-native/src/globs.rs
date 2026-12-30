//! What a rule's globs match of the project, and why one matches nothing (plan 0686, task 35; spike
//! 0695 points 7 and 9). A glob in a selector (`resideIn`, `doNotResideIn`) or in `project({ ignore })`
//! that matches no Python file the walk read is a fault, never an answer: it narrows the rule to
//! nothing, or leaves out nothing it was written to leave out.
use std::collections::BTreeSet;

use eess_kernel::glob::{Glob, negation};
use eess_kernel::glob_syntax::{
    BACKSLASH_IS_AN_ESCAPE, backslashes_as_separators, dead_halves, repo_relative_text_problem,
};
use eess_kernel::missing::distance;
use eess_kernel::words::Words;

use crate::disk::Reading;
use crate::plan::{PyArgs, PyStep};
use crate::project::{Left, Project, python_files_under};
use crate::resolve::is_dotted;
use crate::words::listed;

/// A glob of the rule that matches no file: how the rule writes it, why it matches nothing, and
/// whether it left the selection empty or only leaves nothing out.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct DeadGlob {
    pub site: String,
    pub diagnosis: String,
    pub selects: bool,
    /// What a rule of absence is told beside the diagnosis, where such a rule does not stand ([`Why::of_absence`]).
    pub of_absence: Option<&'static str>,
    /// Whether it is one half of the braces of a selecting glob that matches a file ([`dead_halves`]).
    pub half: bool,
}

impl DeadGlob {
    /// What is said of one that selects nothing, and of any by a door with no findings.
    pub(crate) fn said(&self) -> String {
        format!("{} matches no file: {}", self.site, self.diagnosis)
    }
}

/// How a finding names the glob that one half of a brace makes, before what it says of it: `site` is how the rule writes the whole.
pub(crate) fn of_the_braces(half: &str, site: &str, words: &Words) -> String {
    format!("{}, from the braces of {site},", words.text(half))
}

/// What a finding of one half of a glob's braces says to do.
pub(crate) const MEND_HALF: &str = "Correct it, or take it out of the braces; where one name is left, write that name without braces.";

/// The dead globs of the rule's path filters, then of its project's `ignore`, in the order written: a glob that matches no file, and of
/// one that selects and matches some, each half of its braces that matches none (bug 1241). A half that leaves nothing out is not told:
/// the rule judges more for it, and not less.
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
    let mut ask = |glob: &str, site: String, selects: bool, paths: &[&str]| {
        let lives = |glob: &str| Ok(matches_any(glob, paths)? || may_match_unread(glob, project)?);
        if !lives(glob)? {
            let why = why_dead(Some(reading), glob, project)?;
            dead.push(DeadGlob {
                site,
                diagnosis: why.said,
                selects,
                of_absence: why.of_absence,
                half: false,
            });
            return Ok::<(), String>(());
        }
        let halves = if selects {
            dead_halves(glob, &lives)?
        } else {
            Vec::new()
        };
        for half in halves {
            let why = why_half(Some(reading), &half, project)?;
            dead.push(DeadGlob {
                site: of_the_braces(&half, &site, words),
                diagnosis: why.said,
                selects,
                of_absence: why.of_absence,
                half: true,
            });
        }
        Ok(())
    };
    let kept: Vec<&str> = project.files.iter().map(|f| f.path.as_str()).collect();
    for step in filters {
        let ("resideIn" | "doNotResideIn", PyArgs::Glob(written)) = (step.name, &step.args) else {
            continue;
        };
        // A negated glob leaves out what it names, as the other of the two filters would.
        let (glob, negated) = negation(written);
        let selects = (step.name == "resideIn") != negated;
        ask(glob, words.called(step.name, &[written]), selects, &kept)?;
    }
    let walked: Vec<&str> = kept
        .into_iter()
        .chain(project.ignored.iter().map(String::as_str))
        .collect();
    for glob in ignore {
        let option = words.option_of("project", "ignore");
        ask(
            glob,
            format!("{option} glob {}", words.text(glob)),
            false,
            &walked,
        )?;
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

/// What the glob of a condition's target names nothing by, and why: the whole of it, or, of one that is forbidden, each half of its
/// braces that names no file the walk kept.
pub(crate) enum NamesNothing {
    Whole(Why),
    Halves(Vec<(String, Why)>),
}

/// Why the glob of a condition's target names no file the walk kept, or, where the condition `forbids` what it names, a half of its
/// braces names none: a half that allows nothing passes no import. With no `reading` it is asked of what the project knows alone, and
/// no folder that the walk leaves out is read ([`why_dead`]).
pub(crate) fn names_nothing(
    reading: Option<&Reading>,
    (glob, forbids): (&str, bool),
    project: &Project,
) -> Result<NamesNothing, String> {
    let kept: Vec<&str> = project.files.iter().map(|f| f.path.as_str()).collect();
    if !matches_any(glob, &kept)? {
        return Ok(NamesNothing::Whole(why_dead(reading, glob, project)?));
    }
    let halves = if forbids {
        dead_halves(glob, &|half| matches_any(half, &kept))?
    } else {
        Vec::new()
    };
    let said = halves.into_iter().map(|half| {
        let why = why_half(reading, &half, project)?;
        Ok((half, why))
    });
    said.collect::<Result<_, String>>()
        .map(NamesNothing::Halves)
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
    /// what is not there, or holds no Python.
    pub broken: bool,
    /// What goes on after `said` where a rule of absence is told it: what clears that rule, and no other. None where such a rule
    /// stands, for nothing is where the glob is read from, which is what the rule asserts (ADR-018 clause 3): the family's routes of
    /// a selector fault (eess-ts's `unchecked_absence`, eess-md's `selector_fault`).
    pub of_absence: Option<&'static str>,
}

impl Why {
    fn broken(said: String) -> Result<Why, String> {
        Ok(Why {
            said,
            broken: true,
            of_absence: Some(""),
        })
    }

    /// Of a glob that names what is not there, or what holds no Python.
    fn absent(said: String) -> Result<Why, String> {
        Ok(Why {
            said,
            broken: false,
            of_absence: None,
        })
    }
}

/// What a glob that matches no `.py` file does match of the Python that eess-py does not read: that is there, as what the walk
/// leaves out is (bug 0931).
fn matches_unread(glob: &Glob, project: &Project) -> Option<Why> {
    let mut unread = project.left_out.iter().filter_map(|left| match left.what {
        Left::Unread(what) if glob.is_match(&left.path) => Some((&left.path, what)),
        _ => None,
    });
    let (first, what) = unread.next()?;
    let more = match unread.count() {
        0 => String::new(),
        more => format!(", and {more} more that are not read"),
    };
    Some(Why {
        said: format!(
            "it matches no `.py` file, and eess-py reads only those: it matches `{first}`, {}{more}",
            what.one()
        ),
        broken: true,
        of_absence: Some(
            ", so nothing can be said of what is there: a rule about `.py` files alone has a glob that ends in `.py`",
        ),
    })
}

/// What is said of a glob that names what is not there.
const NOT_THERE: &str = "no file under the project's root has such a path: a segment is misspelt, or names what is not there";

/// [`why_dead`] of the glob that one half of a brace makes, and what is near it where it names what is not there.
fn why_half(reading: Option<&Reading>, half: &str, project: &Project) -> Result<Why, String> {
    let mut why = why_dead(reading, half, project)?;
    if why.said == NOT_THERE {
        let near = near_to(half, project)?;
        let near: Vec<&str> = near.iter().map(String::as_str).collect();
        match near[..] {
            [] => {}
            [_] => why.said += &format!("; near it is {}", listed(&near)),
            _ => why.said += &format!("; near it are {}", listed(&near)),
        }
    }
    Ok(why)
}

/// How many paths a finding names as near a glob.
const NAMED: usize = 5;

/// The folders and files whose name is near the first name of `glob` that nothing there has, the nearest first: in the folders that the
/// names before it match, and at most a third of its letters apart, an ending not counted. None where a brace or a group stands
/// before that name or in it, for then its names cannot be told apart.
fn near_to(glob: &str, project: &Project) -> Result<Vec<String>, String> {
    let names: Vec<&str> = text_of(glob).split('/').collect();
    for (nth, name) in names.iter().enumerate() {
        if name.contains(['{', '(']) {
            break;
        }
        let (before, crossing) = (&names[..nth], names[..nth].iter().all(|name| *name == "**"));
        let folders = Glob::new(&before.join("/"), false)?;
        let mut beside = BTreeSet::new();
        for file in &project.files {
            let folders_of = file.path.match_indices('/').map(|(at, _)| &file.path[..at]);
            for path in folders_of.chain([file.path.as_str()]) {
                let there = match path.rsplit_once('/') {
                    Some((folder, _)) => nth > 0 && folders.is_match(folder),
                    None => crossing,
                };
                if there {
                    beside.insert(path);
                }
            }
        }
        let own = |path: &str| {
            path.rsplit_once('/')
                .map_or(path, |(_, own)| own)
                .to_owned()
        };
        let named = Glob::new(name, false)?;
        if beside.iter().any(|path| named.is_match(&own(path))) {
            continue;
        }
        let letters = name
            .rsplit_once('.')
            .map_or(*name, |(stem, _)| stem)
            .chars()
            .count();
        let mut near: Vec<(usize, &str)> = beside
            .into_iter()
            .map(|path| (distance(name, &own(path)), path))
            .filter(|(apart, _)| *apart <= letters.div_ceil(3))
            .collect();
        near.sort_unstable();
        return Ok(near
            .into_iter()
            .take(NAMED)
            .map(|(_, path)| path.to_owned())
            .collect());
    }
    Ok(Vec::new())
}

/// Why `glob`, which matches no Python file the walk kept, matches none: what it does match, of what
/// the walk left out and of what is not Python, or how it is written otherwise than a glob is read:
/// first what its text alone says can never match (a leading `/`, a `../`, a `./` after the first). What lies in the folders that the
/// walk leaves out is read from the disk for it, and not without a `reading`: one checkout has such a folder and another none, and
/// what is declared missing (plan 1248) is so in both.
pub(crate) fn why_dead(
    reading: Option<&Reading>,
    glob: &str,
    project: &Project,
) -> Result<Why, String> {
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
    if let Some(why) = matches_unread(&read, project) {
        return Ok(why);
    }
    // The text as a folder's path: without the one leading `./` a glob's reader strips, and without a trailing `/`.
    let named = text_of(glob).trim_end_matches('/');
    let names_kept = !named.is_empty()
        && project
            .files
            .iter()
            .any(|f| f.path.starts_with(&format!("{named}/")));
    for left in &project.left_out {
        // What lies behind a link is another folder's, or outside the project: never listed here.
        if left.marker().is_none() {
            if glob == left.path || glob.starts_with(&format!("{}/", left.path)) {
                return Why::broken(format!("it names `{}`, {}", left.path, left.reason));
            }
            continue;
        }
        let Some(reading) = reading else {
            continue;
        };
        let entries = project.bounds.walked;
        let folder = project.root_path.join(&left.path);
        let Some(inside) = python_files_under(reading, &folder, &project.root_path, entries) else {
            // The walk gave up, and a rule of absence turns on what it would have found: the uncertain side is that
            // the glob is at fault, never that what it names is not there (ADR-016 clause 1; spike 1026).
            // What clears it is not the glob's own text: a glob that matches no file read is looked for in every folder
            // left out, however it is written (a gate that skipped the walk by the glob's text was wrong three times, bug
            // 1055). A glob that matches a file eess-py reads is not diagnosed at all, so a rule about what code does can
            // select by one; every `reside_in` is diagnosed on its own, so a rule about a path that must stay gone cannot.
            return Why::broken(format!(
                "it may match files in `{}`, which the walk leaves out ({}) and which holds more than {entries} entries, so it was not read: a glob that matches no file eess-py reads is looked for in every folder the walk leaves out, however it is written, so where the rule is about what code does, select by a glob that matches files eess-py reads and narrow it by a filter that is no path; a rule about a path that must stay gone cannot be written beside such a folder yet, and is red for as long as `{}` holds that many entries",
                left.path, left.reason, left.path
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
        // The folder's fault and the separator's, asked of what the walk left out as of what it kept (bug 1053). The
        // first is the kept files' own question: whether the text is the path of a folder that holds Python. The second
        // gives the glob with its `\` written as `/` to the reader. Neither reads the glob's text as a glob. A folder
        // that holds kept files is the kept files' to say, below, with what to write: a folder left out inside it is
        // not what its author named.
        let under = |path: &&String| path.starts_with(&format!("{named}/"));
        let held = inside.iter().filter(under).count();
        if !named.is_empty() && !names_kept && held > 0 {
            return Why::broken(format!(
                "it names a folder, and a glob matches files: the folder holds {}, in `{}`, which the walk leaves out ({}): the rule is about a folder that eess-py does not read, so nothing can be said of what it holds: write the rule about the project's own folders",
                python_files(held),
                left.path,
                left.reason
            ));
        }
        if let Some((written, _)) = backslashes_as_separators(glob) {
            let slashed = Glob::new(&written, false)?;
            let escaped = inside.iter().filter(|p| slashed.is_match(p)).count();
            if escaped > 0 {
                return Why::broken(format!(
                    "{BACKSLASH_IS_AN_ESCAPE}: '{written}' matches {} in `{}`, which the walk leaves out: {}",
                    python_files(escaped),
                    left.path,
                    left.reason
                ));
            }
        }
    }
    let kept = || project.files.iter().map(|f| f.path.as_str());
    // Written with `\` between its folders, as eess-md says it of a corpus's glob: the kernel's reading of it.
    if let Some((written, _)) = backslashes_as_separators(glob)
        && matches_any(&written, &kept().collect::<Vec<_>>())?
    {
        return Why::broken(format!("{BACKSLASH_IS_AN_ESCAPE}: write '{written}'"));
    }
    // Asked before what is not Python: a text beside the tests of a package is not what a rule on its modules is about.
    let behind = from_a_source_root(glob, project)?;
    if let Some(others) = only_others(&read, project) {
        return behind.map_or_else(|| Why::absent(others), Ok);
    }
    if names_kept {
        return Why::broken(format!(
            "it names a folder, and a glob matches files: write '{named}/**'"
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
    match behind {
        Some(behind) => Ok(behind),
        None => Why::absent(NOT_THERE.to_owned()),
    }
}

/// What is said of a `glob` that matches files the walk kept, and no Python among them.
fn only_others(glob: &Glob, project: &Project) -> Option<String> {
    let mut others = project.others.iter().filter(|path| glob.is_match(path));
    let first = others.next()?;
    let more = match others.count() {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    Some(format!(
        "it matches no Python file, only others (`{first}`{more})"
    ))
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

/// What is said of a `glob` that would match a file that the walk kept, or name a folder of one, from a source root, `src`. An import
/// is written from there, `shop.legacy.db`, and a glob is not. A rule of absence stands: a project whose code has moved into `src`
/// says by the same text that nothing is to be at the old place.
fn from_a_source_root(glob: &str, project: &Project) -> Result<Option<Why>, String> {
    let text = text_of(glob).trim_end_matches('/');
    for root in &project.source_roots {
        let files = project.files.iter().map(|file| file.path.as_str());
        let inside = files.filter_map(|path| path.strip_prefix(root.as_str())?.strip_prefix('/'));
        let inside: Vec<&str> = inside.collect();
        let written = if matches_any(text, &inside)? {
            format!("{root}/{text}")
        } else if let Some(module) = module_among(text, &inside) {
            format!("{root}/{module}")
        } else if inside
            .iter()
            .any(|path| path.starts_with(&format!("{text}/")))
        {
            format!("{root}/{text}/**")
        } else {
            continue;
        };
        return Ok(Some(Why {
            said: format!(
                "a glob is read from the project's root, and not from `{root}`, which modules are imported from: write '{written}'"
            ),
            broken: true,
            of_absence: None,
        }));
    }
    Ok(None)
}

/// What to write for `glob` where it is a module's name, as `.excluding()` and `modulesNamed()` take one, and the files of
/// that module are there by its path from the project's root: its package's folder, or its file.
fn as_a_module(glob: &str, project: &Project) -> Option<String> {
    let kept: Vec<&str> = project.files.iter().map(|f| f.path.as_str()).collect();
    module_among(glob, &kept).map(|written| {
        format!(
            "it is a module's name, and a glob is a path from the project's root: write '{written}'"
        )
    })
}

/// The glob of what the module named `glob` is among `files`: its package's folder, or its file.
fn module_among(glob: &str, files: &[&str]) -> Option<String> {
    // A file's name is one, though each part of it could be a module's: `legacy.py` is the file that stays gone.
    if !glob.contains('.') || !is_dotted(glob) || glob.ends_with(".py") {
        return None;
    }
    let path = glob.replace('.', "/");
    if files
        .iter()
        .any(|file| file.starts_with(&format!("{path}/")))
    {
        return Some(format!("{path}/**"));
    }
    let file = format!("{path}.py");
    files.contains(&file.as_str()).then_some(file)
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
