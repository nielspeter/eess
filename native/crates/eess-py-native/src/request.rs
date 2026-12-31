//! What an eess-py request carries beside its files or its plan (ADR-026 clauses 1 and 2): the
//! environment the host read from the interpreter, the Python it names, and the roots the host
//! derived, each read or refused. The seam reads every eess-py request through these, and so does
//! the rule cases' runner, so the request it replays is read as the seam reads it.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

use crate::PyVersion;
use crate::compiled::Compiled;
use crate::plan;
use crate::resolve::{Environment, Root};

/// One run of pytest the host derived (plan 0686, task 97): the folder it is run from, why it is a
/// run of its own, and the roots it puts on the path beside those every run shares. A file is
/// judged with the roots of the run whose folder is the longest that holds it.
#[derive(Clone, Debug)]
pub struct Run {
    /// Its folder, read from `cwd`.
    pub folder: std::path::PathBuf,
    /// Its folder as the request spells it, which a finding names it by.
    pub shown: String,
    pub reason: String,
    pub roots: Vec<Root>,
}

/// A list of texts, or why not.
pub fn texts(value: Option<&Value>, key: &str) -> Result<Vec<String>, String> {
    value
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .map(|item| item.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
        })
        .ok_or_else(|| format!("`{key}` that is not a list of texts"))
}

/// `named_stdlib_modules`: each module with its names, or `null`.
fn named_modules(modules: &Value) -> Result<BTreeMap<String, Option<BTreeSet<String>>>, String> {
    let of_one = |(module, names): (&String, &Value)| {
        let held = match names {
            Value::Null => None,
            names => {
                let key = format!("named_stdlib_modules.{module}");
                Some(texts(Some(names), &key)?.into_iter().collect())
            }
        };
        Ok((module.clone(), held))
    };
    let modules = modules.as_object();
    let modules = modules.ok_or_else(|| {
        "`named_stdlib_modules` that is not an object of modules, each with a list of its names or `null`"
            .to_owned()
    })?;
    modules.iter().map(of_one).collect()
}

/// `compiled_classes`: each module with its classes, or with why it cannot be imported.
fn compiled_classes(modules: &Value) -> Result<BTreeMap<String, Compiled>, String> {
    let of_one = |(module, held): (&String, &Value)| {
        let key = format!("compiled_classes.{module}");
        let said = match held {
            Value::String(why) => Compiled::NotImported(why.clone()),
            Value::Object(classes) => {
                let classes = classes.iter().map(|(name, class)| {
                    let key = format!("{key}.{name}");
                    match texts(Some(class), &key)? {
                        class if class.is_empty() => Err(format!("`{key}` that names no class")),
                        class => Ok((name.clone(), class)),
                    }
                });
                Compiled::Classes(classes.collect::<Result<_, String>>()?)
            }
            _ => {
                return Err(format!(
                    "`{key}` that is neither an object of classes nor why the module cannot be imported"
                ));
            }
        };
        Ok((module.clone(), said))
    };
    let modules = modules.as_object();
    let modules = modules.ok_or("`compiled_classes` that is not an object of modules")?;
    modules.iter().map(of_one).collect()
}

/// The environment of a rule, which also says what the names the rule asks for may be: the builtins, and the standard
/// library's modules they lie in; and, of a rule that asks what a class extends, the classes that no source says. Left out, a
/// misspelt name would pass, or a class of theirs be under none, so none of them may be.
pub fn environment_of_a_rule(
    sent: Option<&Value>,
    plan: &Value,
    cwd: &str,
) -> Result<Environment, String> {
    let read = environment(sent, cwd)?;
    let sends = |key: &str| sent.is_some_and(|sent| sent.get(key).is_some());
    let of_classes = plan::asks_what_classes_extend(plan).then_some("compiled_classes");
    match ["builtin_names", "named_stdlib_modules"]
        .into_iter()
        .chain(of_classes)
        .find(|key| !sends(key))
    {
        Some(key) => Err(format!("a rule's `environment` with no `{key}`")),
        None => Ok(read),
    }
}

/// The environment the host read (ADR-026 clause 1), its paths read from `cwd`; `Err`: a request
/// whose environment is not one, which the seam turns away for its shape.
pub fn environment(environment: Option<&Value>, cwd: &str) -> Result<Environment, String> {
    let environment = environment
        .and_then(Value::as_object)
        .ok_or_else(|| "a request with no `environment`".to_owned())?;
    let field = |key: &str| texts(environment.get(key), key);
    let set =
        |key: &str| -> Result<BTreeSet<String>, String> { Ok(field(key)?.into_iter().collect()) };
    Ok(Environment {
        sys_path: field("sys_path")?
            .into_iter()
            .map(|path| Path::new(cwd).join(path))
            .collect(),
        builtin_module_names: set("builtin_module_names")?,
        frozen_module_names: set("frozen_module_names")?,
        frozen_package_names: set("frozen_package_names")?,
        stdlib_module_names: set("stdlib_module_names")?,
        extension_suffixes: field("extension_suffixes")?,
        meta_path_finders: field("meta_path_finders")?,
        pth_import_lines: field("pth_import_lines")?,
        pth_import_files: match environment.get("pth_import_files") {
            Some(files) => texts(Some(files), "pth_import_files")?,
            None => Vec::new(),
        },
        builtin_names: match environment.get("builtin_names") {
            Some(names) => texts(Some(names), "builtin_names")?.into_iter().collect(),
            None => BTreeSet::new(),
        },
        named_stdlib_modules: match environment.get("named_stdlib_modules") {
            Some(modules) => named_modules(modules)?,
            None => BTreeMap::new(),
        },
        compiled_classes: match environment.get("compiled_classes") {
            Some(modules) => compiled_classes(modules)?,
            None => BTreeMap::new(),
        },
    })
}

/// The Python an environment names (`version_info`): one eess-py reads, or why not (an answer the
/// request is judged with, refused by name). `Err`: an environment with no version that reads.
pub fn version(environment: Option<&Value>) -> Result<Result<PyVersion, String>, String> {
    let info = environment
        .and_then(|e| e.get("version_info"))
        .and_then(Value::as_array)
        .ok_or_else(|| "an environment with no `version_info`".to_owned())?;
    let part = |at: usize| info.get(at).and_then(Value::as_u64);
    let (Some(major), Some(minor)) = (part(0), part(1)) else {
        return Err(
            "an environment whose `version_info` does not start with two numbers".to_owned(),
        );
    };
    let name = format!("{major}.{minor}");
    Ok(PyVersion::ALL
        .into_iter()
        .find(|version| version.name() == name)
        .ok_or_else(|| {
            format!("Python {name}, which eess-py does not read (it reads 3.12 to 3.15)")
        }))
}

/// The roots the host derived (ADR-026 clause 2), each with its reason, read from `cwd`.
pub fn roots(roots: Option<&Value>, cwd: &Path) -> Result<Vec<Root>, String> {
    roots
        .and_then(Value::as_array)
        .ok_or_else(|| "a request with no `roots`".to_owned())?
        .iter()
        .map(|root| {
            let path = root.get("path").and_then(Value::as_str);
            let reason = root.get("reason").and_then(Value::as_str);
            match (path, reason) {
                (Some(path), Some(reason)) => Ok(Root {
                    path: cwd.join(path),
                    reason: reason.to_owned(),
                }),
                _ => Err("a root that is not `{\"path\", \"reason\"}`".to_owned()),
            }
        })
        .collect()
}

/// The runs of pytest the host derived (plan 0686, task 97), each read from `cwd`: `None` where the
/// request names none, and every file is then judged with `roots` alone, as one run of everything. A
/// list that names no run, two runs of one folder, or a run that is not `{"folder", "reason", "roots"}`
/// is no request.
pub fn runs(runs: Option<&Value>, cwd: &Path) -> Result<Option<Vec<Run>>, String> {
    let Some(runs) = runs else {
        return Ok(None);
    };
    let runs = runs.as_array().ok_or("`runs` that is not a list of runs")?;
    if runs.is_empty() {
        return Err(
            "`runs` that names no run: leave it out to judge every file with `roots`".to_owned(),
        );
    }
    let mut read: Vec<Run> = Vec::new();
    for run in runs {
        let folder = run.get("folder").and_then(Value::as_str);
        let reason = run.get("reason").and_then(Value::as_str);
        let (Some(folder), Some(reason)) = (folder, reason) else {
            return Err("a run that is not `{\"folder\", \"reason\", \"roots\"}`".to_owned());
        };
        let path = crate::project::normal(&cwd.join(folder));
        if read.iter().any(|other| other.folder == path) {
            return Err(format!("two runs of the folder `{folder}`"));
        }
        read.push(Run {
            folder: path,
            shown: folder.to_owned(),
            reason: reason.to_owned(),
            roots: roots(run.get("roots"), cwd)?,
        });
    }
    Ok(Some(read))
}

/// The command that installs every package of the project (`install`), which a note about what is missing names.
pub fn install(command: Option<&Value>) -> Result<Option<&str>, String> {
    command
        .map(|command| {
            command
                .as_str()
                .ok_or("`install` that is not a text".to_owned())
        })
        .transpose()
}

/// What the caller declared of how the project is run (plan 0686, task 97): `{"runs", "contradicts"?}`,
/// carried as it is into the receipt, so that a green says what it rests on. `None` where the request
/// declares nothing.
pub fn declared(declared: Option<&Value>) -> Result<Option<Value>, String> {
    let Some(declared) = declared else {
        return Ok(None);
    };
    let fields = declared
        .as_object()
        .ok_or("`declared` that is not an object")?;
    for (key, value) in fields {
        match (key.as_str(), value) {
            ("runs", Value::String(runs)) if runs == "members" || runs == "together" => {}
            ("contradicts", Value::String(_)) => {}
            _ => {
                return Err(format!(
                    "`declared` holds `{key}`: {value}, which is not `runs` (\"members\" or \"together\") or `contradicts` (a text)"
                ));
            }
        }
    }
    if !fields.contains_key("runs") {
        return Err("`declared` with no `runs`".to_owned());
    }
    Ok(Some(declared.clone()))
}

/// What a green says of a declaration the project's configuration contradicts (plan 0686, task 97;
/// the second re-check of tasks 50 and 51): the rules were judged as the caller declared its tests
/// run, which a file of the project says otherwise. `None` for a declaration nothing contradicts.
pub fn contradicted(declared: &Value) -> Option<String> {
    let runs = declared.get("runs").and_then(Value::as_str)?;
    let contradicts = declared.get("contradicts").and_then(Value::as_str)?;
    Some(format!(
        "judged as the caller declared its tests run (runs=\"{runs}\"), which the project's configuration contradicts: {contradicts}"
    ))
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::json;

    use super::*;

    /// An interpreter's environment that holds nothing, as a rule request carries it.
    pub(crate) fn bare_environment() -> Value {
        json!({
            "version_info": [3, 12, 0], "sys_path": [], "builtin_module_names": [],
            "frozen_module_names": [], "frozen_package_names": [], "stdlib_module_names": [],
            "extension_suffixes": [], "meta_path_finders": [], "pth_import_lines": [],
            "builtin_names": [], "named_stdlib_modules": {},
        })
    }

    /// What an interpreter says of its classes is read whole, or refused by name; and a rule that asks what a class extends is
    /// never judged without it, where every other is.
    #[test]
    fn what_an_interpreter_says_of_its_classes_is_read_or_refused_by_name() {
        let extend =
            json!({ "chain": [{ "name": "classes" }, { "name": "extend", "args": ["a.B"] }] });
        let plain = json!({ "chain": [{ "name": "classes" }] });
        let read = |plan: &Value, classes: Option<Value>| {
            let mut sent = bare_environment();
            if let Some(classes) = classes {
                sent["compiled_classes"] = classes;
            }
            environment_of_a_rule(Some(&sent), plan, "/").map(|read| read.compiled_classes)
        };
        let none = Ok(BTreeMap::new());
        assert_eq!(read(&plain, None), none);
        assert_eq!(read(&extend, Some(json!({}))), none);
        let said =
            json!({ "_io": { "FileIO": ["_io.FileIO", "object"] }, "_tkinter": "no library" });
        let file = vec!["_io.FileIO".to_owned(), "object".to_owned()];
        let of_io = Compiled::Classes([("FileIO".to_owned(), file)].into());
        let lacks = Compiled::NotImported("no library".to_owned());
        let held = [("_io".to_owned(), of_io), ("_tkinter".to_owned(), lacks)];
        assert_eq!(read(&extend, Some(said)), Ok(held.into()));
        for (classes, named) in [
            (None, "no `compiled_classes`"),
            (Some(json!(["_io"])), "`compiled_classes` that is not"),
            (Some(json!({ "_io": 0 })), "`compiled_classes._io` that is"),
            (
                Some(json!({ "_io": { "FileIO": "object" } })),
                "`compiled_classes._io.FileIO` that is not a list",
            ),
            (
                Some(json!({ "_io": { "FileIO": [] } })),
                "`compiled_classes._io.FileIO` that names no class",
            ),
        ] {
            let refused = read(&extend, classes).unwrap_err();
            assert!(refused.contains(named), "{refused}");
        }
    }
}
