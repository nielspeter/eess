//! A project as eess-py's rules read it (spike 0695, points 2 to 4): `project()` as the caller wrote
//! it, the Python files the walk keeps, what it does not walk and why, and each file's facts or why
//! it has none. The interpreter's data (ADR-026) is not here: the request carries it beside the plan.
use std::path::Path;

use eess_kernel::file_walk::{NotWalked, walk_files, walk_marked};
use eess_kernel::glob::Glob;
use serde::Serialize;
use serde_json::Value;

use crate::facts::Facts;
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
        Some(format!("{name}, which holds no source"))
    } else {
        None
    }
}

/// How many Python files a folder left out holds, as the run's explanation names it.
fn python_files_in(folder: &Path) -> usize {
    let dir = folder.to_string_lossy();
    walk_files("", &dir, &dir, &|_| false)
        .iter()
        .filter(|f| f.ends_with(".py"))
        .count()
}

/// A path from `root` written from the working directory, with `/`.
fn from_cwd(root: &str, path: &str) -> String {
    if root == "." || root.is_empty() {
        return path.to_owned();
    }
    format!("{}/{path}", root.trim_end_matches('/'))
}

/// The project `call` names, read in `cwd` as Python `version` reads it: the walk, then each kept
/// `.py` file read to its facts or to why it has none. Refused when its root is no folder or one of
/// its `ignore` globs is not one.
pub fn load(cwd: &str, call: &ProjectCall, version: PyVersion) -> Result<Project, String> {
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
    let root = root_path.to_string_lossy().into_owned();
    let walked = walk_marked("", &root, &root, &leave_out);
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
            NotWalked::FolderLink => project.left_out.push(LeftOut {
                path,
                reason: "a symbolic link to a folder, not followed".to_owned(),
                files: None,
            }),
            NotWalked::BrokenLink => project.left_out.push(LeftOut {
                path,
                reason: "a symbolic link to nothing".to_owned(),
                files: None,
            }),
            NotWalked::Unreadable(error) => project.unreadable.push((path, error)),
        }
    }
    let mut ignored: Vec<(String, usize)> = Vec::new();
    for path in walked.files.into_iter().filter(|p| p.ends_with(".py")) {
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
