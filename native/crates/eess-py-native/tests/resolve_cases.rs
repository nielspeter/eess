//! The resolution cases (plan 0686, tasks 24 to 26): the imports of the resolution fixture
//! (`conformance/cases/py-resolve/fixture`), as importlib's finders find them without running
//! anything on CPython 3.12 to 3.15 (`conformance/cases/py-resolve/cases.json`, recorded by
//! `conformance/record/py/resolve.py`), replayed through eess-py-native's own import facts and its
//! resolver, over each version's recorded environment. Every import is compared whole: the module
//! it names, what that is found as, where, and for `from m import x` whether `x` is a submodule.
#![expect(
    clippy::unwrap_used,
    reason = "an integration test: it stops on what it cannot read"
)]

use std::path::{Path, PathBuf};

use eess_py_native::resolve::{Environment, Resolver, Root, qualify_relative};
use eess_py_native::{PyVersion, facts};
use serde_json::{Value, json};

#[expect(
    dead_code,
    reason = "shared with the other runners; this one reads no inputs folder"
)]
mod common;
use common::{Kind, STACK, json_file, version};

const RESOLVE: Kind = Kind {
    folder: "py-resolve",
    recorder: "record/py/resolve.py",
};

fn set() -> PathBuf {
    RESOLVE.set("")
}

/// Each version's recorded environment, the fixture's roots and its `sys.path`, whose last entry is
/// inside a root.
fn resolver(tree: &Path, environment: &Value, version: PyVersion) -> Resolver {
    let names = |key: &str| {
        environment[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|name| name.as_str().unwrap().to_owned())
            .collect()
    };
    Resolver::new(
        std::sync::Arc::new(eess_py_native::disk::Reading::new()),
        Environment {
            sys_path: vec![
                tree.join("site"),
                tree.join("site2"),
                tree.join("root_a/vendored"),
            ],
            builtin_module_names: names("builtin_module_names"),
            frozen_module_names: names("frozen_module_names"),
            frozen_package_names: names("frozen_package_names"),
            stdlib_module_names: names("stdlib_module_names"),
            extension_suffixes: names("extension_suffixes").into_iter().collect(),
            ..Environment::default()
        },
        ["root_a", "root_b"]
            .into_iter()
            .map(|root| Root {
                path: tree.join(root),
                reason: "the fixture's".to_owned(),
                remedy: None,
            })
            .collect(),
        version,
    )
}

/// `value` with each path made relative to `tree`, as the recorder writes them.
fn relative(value: Value, tree: &Path) -> Value {
    match value {
        Value::String(text) => Value::String(
            Path::new(&text)
                .strip_prefix(tree)
                .map_or(text.clone(), |path| path.to_string_lossy().into_owned()),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(|v| relative(v, tree)).collect()),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, v)| (key, relative(v, tree)))
                .collect(),
        ),
        other => other,
    }
}

/// What both oracles answer of an import: the module, what it is found as, where, and its
/// submodule the same; not which search entry (the executing oracle does not say).
fn projected(row: &Value) -> Value {
    let mut out = serde_json::Map::new();
    for key in ["module", "found", "path", "package", "portions"] {
        if let Some(value) = row.get(key) {
            out.insert(key.to_owned(), value.clone());
        }
    }
    let submodule = &row["submodule"];
    out.insert(
        "submodule".to_owned(),
        if submodule.is_null() {
            Value::Null
        } else {
            projected(submodule)
        },
    );
    Value::Object(out)
}

/// Every file of the fixture is one the recorder was given or wrote on purpose: no bytecode an
/// oracle left behind (the executing one runs with `-B`); and no folder is empty, which git would
/// not keep, so a fresh checkout would answer otherwise than the recording.
#[test]
fn the_fixture_holds_no_bytecode_an_oracle_wrote() {
    fn walk(folder: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().is_some_and(|name| name == "__pycache__") {
                found.push(path);
            } else if path.is_dir() && !path.is_symlink() {
                if std::fs::read_dir(&path).unwrap().next().is_none() {
                    found.push(path.clone());
                }
                walk(&path, found);
            }
        }
    }
    let mut found = Vec::new();
    walk(&set().join("fixture"), &mut found);
    assert!(
        found.is_empty(),
        "bytecode or an empty folder in the fixture: {found:?}"
    );
}

#[test]
fn the_resolution_cases_answer_as_importlib_does() {
    let doc = json_file(&set().join("cases.json"));
    let tree = set().join("fixture/tree").canonicalize().unwrap();
    let files: Vec<String> = doc["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file.as_str().unwrap().to_owned())
        .collect();
    let (mut failures, mut compared, mut relative_names, mut twice) = (Vec::new(), 0, 0, 0);
    let mut executed = std::collections::HashMap::new();
    let mut differing = Vec::new();
    for (name, answer) in doc["answers"].as_object().unwrap() {
        let resolver = resolver(&tree, &answer["environment"], version(name));
        for file in &files {
            let path = tree.join(file);
            let source = std::fs::read_to_string(&path).unwrap();
            let read_as = version(name);
            let mut read = std::thread::Builder::new()
                .stack_size(STACK)
                .spawn(move || facts(&source, read_as).unwrap())
                .unwrap()
                .join()
                .unwrap();
            let resolutions: Vec<_> = read
                .imports
                .iter()
                .map(|import| {
                    resolver.resolve_import(
                        &path,
                        import.level,
                        import.module.as_deref(),
                        import.name.as_deref(),
                    )
                })
                .collect();
            let got: Vec<Value> = read
                .imports
                .iter()
                .zip(&resolutions)
                .map(|(import, resolved)| {
                    let mut row = json!({
                        "line": import.line,
                        "level": import.level,
                        "import": import.module,
                        "name": import.name,
                    });
                    let resolved = relative(serde_json::to_value(resolved).unwrap(), &tree);
                    for (key, value) in resolved.as_object().unwrap() {
                        row[key] = value.clone();
                    }
                    row
                })
                .collect();
            let want = answer["imports"][file].as_array().unwrap();
            assert_eq!(want.len(), got.len(), "{file} · {name}: the imports read");
            // A name a relative import binds is qualified by the module importlib resolved it to.
            qualify_relative(&mut read, &resolutions);
            let named =
                read.references
                    .iter()
                    .map(|reference| (&reference.name, &reference.parts, &reference.resolved))
                    .chain(read.calls.iter().filter_map(|call| {
                        Some((&call.callee, call.parts.as_ref()?, &call.resolved))
                    }));
            for (written, parts, resolved) in named {
                // Bound by two imports, one relative, naming different modules: declined.
                if resolved.imports.len() > 1 {
                    twice += 1;
                    if resolved.declined != Some("imported-twice") {
                        failures.push(format!(
                            "  {file} · {name}: {written} bound twice, declined {:?}",
                            resolved.declined
                        ));
                    }
                    continue;
                }
                let Some(&[at]) = Some(resolved.imports.as_slice()) else {
                    continue;
                };
                if want[at]["level"] == 0 {
                    continue;
                }
                relative_names += 1;
                // Qualified by the module importlib resolved; past the top, still declined.
                let expected = want[at]["module"].as_str().map(|module| {
                    std::iter::once(format!("{module}.{}", want[at]["name"].as_str().unwrap()))
                        .chain(parts.iter().skip(1).cloned())
                        .collect::<Vec<_>>()
                        .join(".")
                });
                let declined = expected.is_none().then_some("relative-import");
                if (resolved.qualified.clone(), resolved.declined) != (expected.clone(), declined) {
                    failures.push(format!(
                        "  {file} · {name}: {written} qualified {:?} declined {:?}, resolved as {expected:?}",
                        resolved.qualified, resolved.declined
                    ));
                }
            }
            for (want, got) in want.iter().zip(&got) {
                compared += 1;
                let mut want = want.clone();
                let executing = want
                    .as_object_mut()
                    .and_then(|row| row.remove("executing"))
                    .unwrap();
                if want != *got {
                    failures.push(format!(
                        "  {file} · {name}: CPython {want}\n      native  {got}"
                    ));
                }
                // The executing oracle agrees too, but where a listed cause says why not.
                if projected(&executing) != projected(got) {
                    let key = format!("{file} · {name} · {}", got["line"]);
                    executed.insert(key.clone(), executing);
                    differing.push(key);
                }
            }
        }
    }
    eprintln!(
        "py-resolve: {compared} imports compared, {relative_names} names a relative import binds, {twice} bound twice"
    );
    assert!(
        compared > 0 && relative_names > 0 && twice > 0,
        "nothing compared"
    );
    let known = json_file(&set().join("known-differences.json"));
    let mut listed: Vec<String> = known["cases"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    listed.sort();
    differing.sort();
    assert_eq!(
        differing, listed,
        "the executing oracle differs where known-differences.json lists no cause, or a listed cause no longer holds"
    );
    // A cause is the evidence's: a parent raising (finding 4135) is the executing oracle's error,
    // for the module or its submodule, never a module it did not find.
    for (key, cause) in known["cases"].as_object().unwrap() {
        if cause.as_str().unwrap().starts_with("finding 4135") {
            let answer = &executed[key];
            assert!(
                answer["found"] == "error" || answer["submodule"]["found"] == "error",
                "{key}: listed as a parent raising, yet the executing oracle answers {answer}"
            );
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {compared} differ from importlib:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
