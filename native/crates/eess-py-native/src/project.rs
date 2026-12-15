//! A project as eess-py's rules read it (spike 0695, points 2 to 4): `project()` as the caller wrote
//! it, the Python files the walk keeps, what it does not walk and why, and each file's facts or why
//! it has none. The interpreter's data (ADR-026) is not here: the request carries it beside the plan.
use std::path::Path;

use eess_kernel::file_walk::{NotWalked, Walked, walk_marked};
use eess_kernel::glob::Glob;
use serde::Serialize;
use serde_json::Value;

use crate::facts::Facts;
use crate::resolve::Root;
use crate::{Parse, PyVersion};

/// `project({ root, scriptDirs, ignore })` as the caller wrote it, each key absent when not given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectCall {
    /// The folder walked, read from the request's working directory.
    pub root: String,
    /// The folders the caller runs scripts from; each must be among the request's roots.
    pub script_dirs: Vec<String>,
    /// The caller's globs of files left out, matched against the path from `root`.
    pub ignore: Vec<String>,
}

/// A list of texts an option takes.
fn texts(value: &Value, what: &str) -> Result<Vec<String>, String> {
    value
        .as_array()
        .ok_or_else(|| format!("{what} is {value}, not a list of texts"))?
        .iter()
        .map(|v| {
            v.as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("{what} holds {v}, not a text"))
        })
        .collect()
}

/// The one `project()` call a plan's subject was given, or why it is refused.
pub fn project_call(value: &Value) -> Result<ProjectCall, String> {
    let step = match value["chain"].as_array().map(Vec::as_slice) {
        Some([step]) if step["name"] == "project" => step,
        _ => return Err(format!("a subject given {value}, not one project() call")),
    };
    let options = match step["args"].as_array().map(Vec::as_slice) {
        Some([options]) => options
            .as_object()
            .ok_or_else(|| format!("project() given {options}, not an options object"))?,
        _ => {
            return Err(
                "project() takes one options object: project({ root, scriptDirs, ignore })"
                    .to_owned(),
            );
        }
    };
    let mut call = ProjectCall {
        root: ".".to_owned(),
        script_dirs: Vec::new(),
        ignore: Vec::new(),
    };
    for (key, value) in options {
        match key.as_str() {
            "root" => {
                call.root = value
                    .as_str()
                    .ok_or_else(|| format!("project({{ root }}) is {value}, not a text"))?
                    .to_owned();
            }
            "scriptDirs" => call.script_dirs = texts(value, "project({ scriptDirs })")?,
            "ignore" => call.ignore = texts(value, "project({ ignore })")?,
            other => {
                return Err(format!(
                    "the project() option `{other}` is not eess-py's: it reads root, scriptDirs and ignore"
                ));
            }
        }
    }
    if let Some(refusal) =
        eess_kernel::file_walk::empty_folder_refusal("project({ root })", &call.root)
    {
        return Err(refusal);
    }
    Ok(call)
}

/// What a file read gave: its facts, CPython's syntax error, or why eess-py declines it.
#[derive(Debug)]
pub enum Read {
    Facts(Box<Facts>),
    /// A syntax error, with its message and its byte offset.
    Syntax {
        message: String,
        offset: u32,
    },
    /// Declined by this code: `not-utf-8`, `not-read`, or the parser's (`nested-too-deeply`, …).
    Declined(String),
}

/// One Python file of the project.
#[derive(Debug)]
pub struct PyFile {
    /// Its path from the request's working directory: what a finding names.
    pub file: String,
    /// Its path from the project's root: what a glob matches.
    pub path: String,
    pub read: Read,
}

/// A path the walk did not walk, with why and how many Python files it holds where that is known.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LeftOut {
    pub path: String,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files: Option<usize>,
}

/// A project read: its Python files, what the walk left out (disclosed), and the folders it could
/// not read (each a cause, task 37).
#[derive(Debug, Default)]
pub struct Project {
    pub files: Vec<PyFile>,
    pub left_out: Vec<LeftOut>,
    pub unreadable: Vec<(String, String)>,
}

impl Project {
    /// Whether the walk kept no Python file: the kernel's `sourceEmpty` (spike 0695, point 3).
    pub fn source_empty(&self) -> bool {
        self.files.is_empty()
    }
}

/// Why a folder is not walked, by what it holds, never by a name a package can have (spike 0695,
/// point 3): a folder holding `__init__.py` or `__init__.pyi` is always walked; a venv (`pyvenv.cfg`,
/// Python's own marker), a hidden folder, `node_modules` and `__pycache__` are not.
pub fn leave_out(folder: &Path, relative: &str) -> Option<String> {
    if folder.join("__init__.py").is_file() || folder.join("__init__.pyi").is_file() {
        return None;
    }
    let name = relative.rsplit('/').next().unwrap_or(relative);
    if folder.join("pyvenv.cfg").is_file() {
        Some("a venv: it holds pyvenv.cfg".to_owned())
    } else if name.starts_with('.') {
        Some("a hidden folder".to_owned())
    } else if name == "node_modules" || name == "__pycache__" {
        Some(format!("{name}, which is not the project's source"))
    } else {
        None
    }
}

/// How many Python files a folder not walked holds, as the run's explanation names it: each `.py`
/// file under it, a link to a file among them, as the walk would keep them were nothing left out
/// (no link to a folder followed, so the count is bounded).
fn python_files_in(folder: &Path) -> usize {
    let dir = folder.to_string_lossy();
    walk_marked("", &dir, &dir, &|_, _| None)
        .files
        .iter()
        .filter(|f| f.ends_with(".py"))
        .count()
}

/// Why a symbolic link to a folder is not walked, saying whether it links a package (spike 0695,
/// point 3: links to folders are not followed; the enforcement review of tasks 30 to 32).
fn folder_link_reason(target: &Path) -> String {
    if target.join("__init__.py").is_file() || target.join("__init__.pyi").is_file() {
        "a symbolic link to a package, not followed".to_owned()
    } else {
        "a symbolic link to a folder, not followed".to_owned()
    }
}

/// A path from `root` written from the working directory, with `/`.
fn from_cwd(root: &str, path: &str) -> String {
    if root == "." || root.is_empty() {
        return path.to_owned();
    }
    format!("{}/{path}", root.trim_end_matches('/'))
}

/// A path with its `.` parts gone and its `..` parts applied, as a root's path is compared.
fn normal(path: &Path) -> std::path::PathBuf {
    let mut out = std::path::PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// The folders the rule names under the project's root, each from the root with `/`: its
/// `scriptDirs` and the request's roots (ADR-026 clause 2). The caller naming a folder is evidence
/// that it holds source, so it outranks a marker: each is walked, and so is each folder on the way
/// to one (the enforcement review of tasks 30 to 32), or the rule is refused by name.
#[derive(Debug, Default)]
struct Named(Vec<String>);

impl Named {
    fn of(cwd: &Path, root: &Path, call: &ProjectCall, roots: &[Root]) -> Result<Named, String> {
        let root = normal(root);
        let cwd = normal(cwd);
        let mut named = Vec::new();
        // A `scriptDirs` entry is among the roots (`plan::judge` checks it first), so the roots' own
        // check below finds one that is not there.
        for dir in &call.script_dirs {
            named.push(normal(&root.join(dir)));
        }
        for given in roots {
            let path = normal(&given.path);
            if path.starts_with(&root) && !path.is_dir() {
                return Err(format!(
                    "the request's root `{}` ({}) is no folder: the host derives the roots from folders that are there",
                    path.strip_prefix(&cwd).unwrap_or(&path).display(),
                    given.reason
                ));
            }
            named.push(path);
        }
        let mut relative: Vec<String> = named
            .iter()
            .filter_map(|path| path.strip_prefix(&root).ok())
            .map(|path| {
                path.components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .filter(|path| !path.is_empty())
            .collect();
        relative.sort();
        relative.dedup();
        Ok(Named(relative))
    }

    fn is_named(&self, relative: &str) -> bool {
        self.0.iter().any(|n| n == relative)
    }

    /// Whether `relative` lies on the way to a folder the rule names.
    fn on_the_way(&self, relative: &str) -> bool {
        self.0.iter().any(|n| {
            n.strip_prefix(relative)
                .is_some_and(|rest| rest.starts_with('/'))
        })
    }

    /// The marker of a folder the walk enters only because a named folder lies under it, if it is
    /// one: what lies beside the way is left out by that marker.
    fn passed_through(&self, folder: &Path, relative: &str) -> Option<String> {
        if self.is_named(relative) || !self.on_the_way(relative) {
            return None;
        }
        leave_out(folder, relative)
    }

    /// A folder the rule names is walked, or the rule is refused by name: never only disclosed.
    fn reached(&self, walked: &Walked, project_root: &str) -> Result<(), String> {
        for name in &self.0 {
            let blocked = walked.not_walked.iter().find(|(path, why)| {
                !matches!(why, NotWalked::Unreadable(_))
                    && (name == path || name.starts_with(&format!("{path}/")))
            });
            if let Some((path, why)) = blocked {
                let what = match why {
                    NotWalked::FolderLink => {
                        "a symbolic link to a folder, which the walk does not follow"
                    }
                    NotWalked::BrokenLink => "a symbolic link to nothing",
                    NotWalked::LeftOut(_) | NotWalked::Unreadable(_) => "left out",
                };
                return Err(format!(
                    "`{}` is a folder the rule names (a root or a scriptDirs entry), and the walk cannot enter it: `{}` is {what}; name the folder it links to",
                    from_cwd(project_root, name),
                    from_cwd(project_root, path),
                ));
            }
        }
        Ok(())
    }

    /// How the walk decides on a folder: a named folder and each folder on the way to one are
    /// walked; what lies in a folder passed through is left out by its marker; anything else by
    /// its own.
    fn decide(&self, folder: &Path, relative: &str) -> Option<String> {
        if self.is_named(relative) || self.on_the_way(relative) {
            return None;
        }
        let own = leave_out(folder, relative);
        if own.is_some() {
            return own;
        }
        let (parent, _) = relative.rsplit_once('/')?;
        let marker = self.passed_through(folder.parent()?, parent)?;
        Some(format!(
            "in `{parent}`, {marker}, which the walk enters only toward a folder the rule names"
        ))
    }
}

/// The project `call` names, read in `cwd` as Python `version` reads it, the request's `roots`
/// beside it: the walk, then each kept `.py` file read to its facts or to why it has none. Refused
/// when its root is no folder, one of its `ignore` globs is not one, or a folder the rule names
/// (a `scriptDirs` entry, a root under the project's) is not there or cannot be walked.
pub fn load(
    cwd: &str,
    call: &ProjectCall,
    roots: &[Root],
    version: PyVersion,
) -> Result<Project, String> {
    let root_path = Path::new(cwd).join(&call.root);
    if !root_path.is_dir() {
        return Err(format!(
            "project({{ root: {:?} }}) is no folder in {cwd}: give the folder the rules read",
            call.root
        ));
    }
    let ignore = call
        .ignore
        .iter()
        .map(|g| Glob::new(g, false).map(|glob| (g.clone(), glob)))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("project({{ ignore }}) holds a glob that does not read: {e}"))?;
    let named = Named::of(Path::new(cwd), &root_path, call, roots)?;
    let root = root_path.to_string_lossy().into_owned();
    let walked = walk_marked("", &root, &root, &|folder, relative| {
        named.decide(folder, relative)
    });
    named.reached(&walked, &call.root)?;
    let mut project = Project::default();
    for (path, why) in walked.not_walked {
        match why {
            NotWalked::LeftOut(reason) => {
                let files = python_files_in(&root_path.join(&path));
                project.left_out.push(LeftOut {
                    path,
                    reason,
                    files: Some(files),
                });
            }
            NotWalked::FolderLink => {
                let target = root_path.join(&path);
                project.left_out.push(LeftOut {
                    reason: folder_link_reason(&target),
                    files: Some(python_files_in(&target)),
                    path,
                });
            }
            NotWalked::BrokenLink => project.left_out.push(LeftOut {
                path,
                reason: "a symbolic link to nothing".to_owned(),
                files: None,
            }),
            NotWalked::Unreadable(error) => project
                .unreadable
                .push((from_cwd(&call.root, &path), error)),
        }
    }
    let mut passed: Vec<LeftOut> = Vec::new();
    let mut ignored: Vec<(String, usize)> = Vec::new();
    for path in walked.files.into_iter().filter(|p| p.ends_with(".py")) {
        let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
        if let Some(reason) = named.passed_through(&root_path.join(parent), parent) {
            match passed.iter_mut().find(|l| l.path == parent) {
                Some(LeftOut { files: Some(n), .. }) => *n += 1,
                _ => passed.push(LeftOut {
                    path: parent.to_owned(),
                    reason: format!(
                        "{reason}; the walk enters it only toward a folder the rule names"
                    ),
                    files: Some(1),
                }),
            }
            continue;
        }
        if let Some((glob, _)) = ignore.iter().find(|(_, g)| g.is_match(&path)) {
            match ignored.iter_mut().find(|(g, _)| g == glob) {
                Some((_, n)) => *n += 1,
                None => ignored.push((glob.clone(), 1)),
            }
            continue;
        }
        let read = read_file(&root_path.join(&path), version);
        project.files.push(PyFile {
            file: from_cwd(&call.root, &path),
            path,
            read,
        });
    }
    project.left_out.extend(passed);
    project
        .left_out
        .extend(ignored.into_iter().map(|(glob, files)| LeftOut {
            path: glob,
            reason: "the project's ignore".to_owned(),
            files: Some(files),
        }));
    Ok(project)
}

/// One file read as Python `version` reads it.
fn read_file(path: &Path, version: PyVersion) -> Read {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(_) => return Read::Declined("not-read".to_owned()),
    };
    // Other encodings are task 8's: until then, declined by name (decision 3).
    let Ok(source) = String::from_utf8(bytes) else {
        return Read::Declined("not-utf-8".to_owned());
    };
    match crate::facts(&source, version) {
        Ok(facts) => Read::Facts(Box::new(facts)),
        Err(Parse::SyntaxError { message, offset }) => Read::Syntax { message, offset },
        Err(Parse::Declined { reason }) => Read::Declined(reason.code().to_owned()),
        Err(Parse::Module { .. }) => Read::Declined("not-read".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn call(options: Value) -> Result<ProjectCall, String> {
        project_call(&json!({ "chain": [{ "name": "project", "args": [options] }] }))
    }

    #[test]
    fn project_takes_its_three_options_and_refuses_anything_else_by_name() {
        assert_eq!(
            call(json!({ "root": "src", "scriptDirs": ["scripts"], "ignore": ["gen/**"] }))
                .unwrap(),
            ProjectCall {
                root: "src".to_owned(),
                script_dirs: vec!["scripts".to_owned()],
                ignore: vec!["gen/**".to_owned()]
            }
        );
        assert_eq!(call(json!({})).unwrap().root, ".");
        assert!(
            call(json!({ "roots": ["x"] }))
                .unwrap_err()
                .contains("`roots`")
        );
        assert!(
            call(json!({ "root": "" }))
                .unwrap_err()
                .contains("empty text")
        );
        assert!(
            call(json!({ "ignore": "gen/**" }))
                .unwrap_err()
                .contains("not a list")
        );
        assert!(
            project_call(&json!({ "chain": [{ "name": "features", "args": [{}] }] }))
                .unwrap_err()
                .contains("project()")
        );
    }

    /// A folder the rule names (a `scriptDirs` entry, a request's root) is walked whatever marks it,
    /// and so is each folder on the way to one, whose other contents stay left out by its marker; a
    /// link to a package is disclosed as one, with its count; a named folder the walk cannot enter,
    /// or one that is not there, refuses the rule by name. Written by hand, apart from the evaluator.
    #[cfg(unix)]
    #[test]
    fn a_folder_the_rule_names_is_walked_whatever_marks_it() {
        let dir = std::env::temp_dir().join(format!("eess-py-named-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (file, text) in [
            ("app/__init__.py", ""),
            (".ci/deploy.py", ""),
            ("lib/pyvenv.cfg", ""),
            ("lib/l.py", ""),
            (".github/w.py", ""),
            (".github/scripts/s.py", ""),
            (".github/workflows/x.py", ""),
            ("elsewhere/pkg/__init__.py", ""),
            ("elsewhere/pkg/m.py", ""),
        ] {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        std::os::unix::fs::symlink(dir.join("elsewhere/pkg"), dir.join("app/linked")).unwrap();
        let cwd = dir.to_string_lossy().into_owned();
        let root = |path: &str| Root {
            path: dir.join(path),
            reason: "the test's".to_owned(),
        };
        let call = |script_dirs: &[&str]| ProjectCall {
            root: ".".to_owned(),
            script_dirs: script_dirs.iter().map(|d| (*d).to_owned()).collect(),
            ignore: Vec::new(),
        };
        let loaded = |script_dirs: &[&str], roots: &[&str]| {
            let roots: Vec<Root> = roots.iter().map(|r| root(r)).collect();
            load(&cwd, &call(script_dirs), &roots, PyVersion::Py312)
        };
        let unnamed = loaded(&[], &["."]).unwrap();
        let named = loaded(
            &[".ci", ".github/scripts"],
            &[".", ".ci", ".github/scripts", "lib"],
        );
        let behind_a_link = loaded(&[], &[".", "app/linked"]);
        let not_there = loaded(&["gone"], &[".", "gone"]);
        let _ = std::fs::remove_dir_all(&dir);
        let paths = |p: &Project| p.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>();
        let left = |p: &Project| {
            p.left_out
                .iter()
                .map(|l| (l.path.clone(), l.reason.clone(), l.files))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            paths(&unnamed),
            vec![
                "app/__init__.py",
                "elsewhere/pkg/__init__.py",
                "elsewhere/pkg/m.py"
            ]
        );
        assert!(left(&unnamed).contains(&(
            "app/linked".to_owned(),
            "a symbolic link to a package, not followed".to_owned(),
            Some(2)
        )));
        let named = named.unwrap();
        assert_eq!(
            paths(&named),
            vec![
                ".ci/deploy.py",
                ".github/scripts/s.py",
                "app/__init__.py",
                "elsewhere/pkg/__init__.py",
                "elsewhere/pkg/m.py",
                "lib/l.py"
            ]
        );
        let left = left(&named);
        assert!(left.contains(&(
            ".github/workflows".to_owned(),
            "in `.github`, a hidden folder, which the walk enters only toward a folder the rule names".to_owned(),
            Some(1)
        )));
        assert!(left.contains(&(
            ".github".to_owned(),
            "a hidden folder; the walk enters it only toward a folder the rule names".to_owned(),
            Some(1)
        )));
        assert!(
            !left.iter().any(|(p, _, _)| p == ".ci" || p == "lib"),
            "{left:?}"
        );
        assert!(
            behind_a_link
                .unwrap_err()
                .contains("`app/linked` is a symbolic link to a folder")
        );
        assert!(
            not_there
                .unwrap_err()
                .contains("the request's root `gone` (the test's) is no folder")
        );
    }

    /// A folder is left out by what it holds: a package is always walked, whatever else marks it; a
    /// venv, a hidden folder, `node_modules` and `__pycache__` are not. Each package here carries a
    /// marker that would leave it out were it not a package, so the package rule is what keeps it
    /// (without it, or with `__init__.pyi` not read, each answer below changes).
    #[test]
    fn a_folder_is_left_out_by_its_marker_never_by_a_package_name() {
        let dir = std::env::temp_dir().join(format!("eess-py-leave-out-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (folder, markers) in [
            ("build", &["__init__.py", "pyvenv.cfg"][..]),
            ("venv", &["__init__.pyi", "pyvenv.cfg"][..]),
            ("env", &["pyvenv.cfg"][..]),
            (".hidden", &[][..]),
            (".pkg", &["__init__.py"][..]),
            (".stubs", &["__init__.pyi"][..]),
            ("node_modules", &[][..]),
            ("dist", &[][..]),
        ] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
            for marker in markers {
                std::fs::write(dir.join(folder).join(marker), "").unwrap();
            }
        }
        let decided = |f: &str| leave_out(&dir.join(f), f);
        let answers: Vec<Option<String>> = [
            "build",
            "venv",
            "env",
            ".hidden",
            ".pkg",
            ".stubs",
            "node_modules",
            "dist",
        ]
        .into_iter()
        .map(decided)
        .collect();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            answers[0], None,
            "a package named build that holds pyvenv.cfg"
        );
        assert_eq!(
            answers[1], None,
            "a stub package named venv that holds pyvenv.cfg"
        );
        assert!(answers[2].as_deref().unwrap().contains("pyvenv.cfg"));
        assert!(answers[3].as_deref().unwrap().contains("hidden"));
        assert_eq!(answers[4], None, "a hidden folder that is a package");
        assert_eq!(answers[5], None, "a hidden folder that is a stub package");
        assert!(answers[6].as_deref().unwrap().contains("node_modules"));
        assert_eq!(answers[7], None, "a folder named dist");
    }
}
