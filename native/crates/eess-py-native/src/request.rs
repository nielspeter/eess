//! What an eess-py request carries beside its files or its plan (ADR-026 clauses 1 and 2): the
//! environment the host read from the interpreter, the Python it names, and the roots the host
//! derived, each read or refused. The seam reads every eess-py request through these, and so does
//! the rule cases' runner, so the request it replays is read as the seam reads it.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

use crate::PyVersion;
use crate::resolve::{Environment, Root};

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

/// The environment of a rule, which also says what the names the rule asks for may be: the builtins, and the standard
/// library's modules they lie in. Left out, a misspelt name would pass, so neither may be.
pub fn environment_of_a_rule(sent: Option<&Value>, cwd: &str) -> Result<Environment, String> {
    let read = environment(sent, cwd)?;
    let sends = |key: &str| sent.is_some_and(|sent| sent.get(key).is_some());
    match ["builtin_names", "named_stdlib_modules"]
        .into_iter()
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
        builtin_names: match environment.get("builtin_names") {
            Some(names) => texts(Some(names), "builtin_names")?.into_iter().collect(),
            None => BTreeSet::new(),
        },
        named_stdlib_modules: match environment.get("named_stdlib_modules") {
            Some(modules) => named_modules(modules)?,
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
