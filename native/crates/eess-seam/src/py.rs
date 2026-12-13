//! eess-py over the seam (plan 0686, tasks 22 and 23; ADR-026), each operation the engine crate's
//! own:
//!
//! - `{"op":"facts","cwd","environment","files"}`: each file's facts, read as the environment's
//!   Python reads it (`eess_py_native::facts`): `{"judged":true,"files":[{"file","facts"}|{"file",
//!   "syntax":{"message","offset"}}|{"file","declined":<why>}…]}`.
//! - `{"op":"resolve","cwd","environment","roots","files"}`: each file's module, by the longest
//!   root that holds it, and what each of its imports names, found as importlib's finders would over
//!   the environment's path and the roots, running nothing (`eess_py_native::resolve`), each
//!   relatively bound name qualified, and the calls that import by name when they run:
//!   `{"judged":true,"files":[{"file","module","package","imports":[…],"dynamic":[…]}…]}`.
//!
//! The environment is what only the interpreter knows, read by the host (ADR-026 clause 1); the
//! roots are the host's, each with its reason (clause 2). A path is read from `cwd`. Each request is
//! judged on a thread of its own with a stack of [`STACK`], whatever thread the host calls from and
//! whatever `RUST_MIN_STACK` says, so the parser's depth guard has the budget it was measured with
//! (spike 0687). A panic on that thread is the seam call's, as one on the calling thread is
//! ([`crate::quiet::on_its_own_thread`]).
use std::collections::BTreeSet;
use std::path::Path;

use eess_kernel::Invocation;
use eess_py_native::resolve::{Environment, Resolver, Root, dynamic_imports, qualify_relative};
use eess_py_native::{Parse, PyVersion};
use serde_json::{Map, Value, json};

use crate::{Refused, Said, needed};

/// The stack each request is judged on: the seam pool's threads' default, above the 291 KiB the
/// deepest input took in the release profile (spike 0687).
const STACK: usize = 2 << 20;

pub fn answer(
    op: &str,
    request: &Map<String, Value>,
    run: Option<&Invocation>,
) -> Option<Result<Said, Refused>> {
    #[cfg(feature = "planted-panic")]
    let planted = op == "panic";
    #[cfg(not(feature = "planted-panic"))]
    let planted = false;
    if !planted && !matches!(op, "facts" | "resolve" | "rule") {
        return None;
    }
    let run = match needed(run) {
        Ok(run) => run.clone(),
        Err(refused) => return Some(Err(refused)),
    };
    let request = request.clone();
    let op = op.to_owned();
    let thread = std::thread::Builder::new()
        .name("eess-py".to_owned())
        .stack_size(STACK);
    let judged = crate::quiet::on_its_own_thread(thread, move || {
        #[cfg(feature = "planted-panic")]
        if planted {
            crate::planted::on_this_thread("eess-py's thread");
        }
        judge(&op, &request, &run)
    })
    .map_err(|error| Refused::from(format!("eess-py could not start its thread: {error}")))
    .and_then(|judged| judged);
    Some(judged.map(|answer| Said::out(format!("{answer}\n"))))
}

fn judge(op: &str, request: &Map<String, Value>, run: &Invocation) -> Result<Value, Refused> {
    if op == "rule" {
        // A hand-written function is refused by name until task 58, so no host is asked yet.
        return crate::recorded_rule_with(
            request,
            Some(run),
            None,
            |request, select, cwd, _host| rule(request, select, cwd),
            eess_py_native::plan::describe_answer,
        );
    }
    let environment = environment(request.get("environment"), &run.cwd)?;
    // A well-formed request for a Python eess-py does not read is judged, and refused by name.
    let version = match version(request.get("environment"))? {
        Ok(version) => version,
        Err(refused) => return Ok(json!({ "judged": true, "refused": refused })),
    };
    let files = texts(request.get("files"), "files")?;
    let cwd = Path::new(&run.cwd);
    if op == "facts" {
        let read: Vec<Value> = files
            .iter()
            .map(|file| facts_of(file, &cwd.join(file), version))
            .collect();
        return Ok(json!({ "judged": true, "files": read }));
    }
    let roots = roots(request.get("roots"), cwd)?;
    let resolver = Resolver::new(environment, roots);
    let read: Vec<Value> = files
        .iter()
        .map(|file| resolved(file, &cwd.join(file), version, &resolver))
        .collect();
    Ok(json!({ "judged": true, "files": read }))
}

/// A file's source, or why it is not read.
fn source_of(file: &str, path: &Path) -> Result<String, Value> {
    let bytes = std::fs::read(path).map_err(
        |error| json!({ "file": file, "declined": "not-read", "detail": error.to_string() }),
    )?;
    // Other encodings are task 8's: until then, declined by name.
    String::from_utf8(bytes).map_err(|_| json!({ "file": file, "declined": "not-utf-8" }))
}

fn facts_of(file: &str, path: &Path, version: PyVersion) -> Value {
    let source = match source_of(file, path) {
        Ok(source) => source,
        Err(declined) => return declined,
    };
    match eess_py_native::facts(&source, version) {
        Ok(facts) => json!({ "file": file, "facts": facts }),
        Err(answer) => not_parsed(file, answer),
    }
}

fn not_parsed(file: &str, answer: Parse) -> Value {
    match answer {
        Parse::SyntaxError { message, offset } => {
            json!({ "file": file, "syntax": { "message": message, "offset": offset } })
        }
        Parse::Declined { reason } => json!({ "file": file, "declined": reason.code() }),
        Parse::Module { .. } => json!({ "file": file, "declined": "not-read" }),
    }
}

fn resolved(file: &str, path: &Path, version: PyVersion, resolver: &Resolver) -> Value {
    let source = match source_of(file, path) {
        Ok(source) => source,
        Err(declined) => return declined,
    };
    let mut facts = match eess_py_native::facts(&source, version) {
        Ok(facts) => facts,
        Err(answer) => return not_parsed(file, answer),
    };
    let resolutions: Vec<_> = facts
        .imports
        .iter()
        .map(|import| {
            resolver.resolve_import(
                path,
                import.level,
                import.module.as_deref(),
                import.name.as_deref(),
            )
        })
        .collect();
    qualify_relative(&mut facts, &resolutions);
    let imports: Vec<Value> = facts
        .imports
        .iter()
        .zip(&resolutions)
        .map(|(import, resolution)| {
            json!({
                "line": import.line,
                "level": import.level,
                "import": import.module,
                "name": import.name,
                "resolved": resolution,
            })
        })
        .collect();
    let dynamic: Vec<Value> = dynamic_imports(&facts)
        .iter()
        .map(|call| json!({ "line": call.line, "col": call.col, "callee": call.callee }))
        .collect();
    let (module, package) = resolver
        .module_of(path)
        .map_or((None, false), |(name, package)| (Some(name), package));
    json!({ "file": file, "module": module, "package": package, "imports": imports, "dynamic": dynamic })
}

/// `{"op": "rule"}` (spike 0695): the plan judged with the environment and the roots beside it; a
/// Python eess-py does not read refuses the rule by name.
fn rule(request: &Map<String, Value>, select: bool, cwd: &str) -> Result<Value, Refused> {
    environment(request.get("environment"), cwd)?;
    let roots = roots(request.get("roots"), Path::new(cwd))?;
    let plan = request.get("plan").unwrap_or(&Value::Null);
    Ok(match version(request.get("environment"))? {
        Ok(version) => eess_py_native::plan::answer(plan, select, cwd, version, &roots),
        Err(refused) => json!({ "judged": false, "reason": refused }),
    })
}

/// The Python an environment names (`version_info`): one eess-py reads, or why not.
fn version(environment: Option<&Value>) -> Result<Result<PyVersion, String>, Refused> {
    let info = environment
        .and_then(|e| e.get("version_info"))
        .and_then(Value::as_array)
        .ok_or_else(|| Refused::from("an environment with no `version_info`".to_owned()))?;
    let part = |at: usize| info.get(at).and_then(Value::as_u64);
    let (Some(major), Some(minor)) = (part(0), part(1)) else {
        return Err(Refused::from(
            "an environment whose `version_info` does not start with two numbers".to_owned(),
        ));
    };
    let name = format!("{major}.{minor}");
    Ok(PyVersion::ALL
        .into_iter()
        .find(|version| version.name() == name)
        .ok_or_else(|| {
            format!("Python {name}, which eess-py does not read (it reads 3.12 to 3.15)")
        }))
}

/// The environment the host read (ADR-026 clause 1), its paths read from `cwd`.
fn environment(environment: Option<&Value>, cwd: &str) -> Result<Environment, Refused> {
    let environment = environment
        .and_then(Value::as_object)
        .ok_or_else(|| Refused::from("a request with no `environment`".to_owned()))?;
    let field = |key: &str| texts(environment.get(key), key);
    let set =
        |key: &str| -> Result<BTreeSet<String>, Refused> { Ok(field(key)?.into_iter().collect()) };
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
    })
}

/// The roots the host derived (ADR-026 clause 2), each with its reason, read from `cwd`.
fn roots(roots: Option<&Value>, cwd: &Path) -> Result<Vec<Root>, Refused> {
    roots
        .and_then(Value::as_array)
        .ok_or_else(|| Refused::from("a request with no `roots`".to_owned()))?
        .iter()
        .map(|root| {
            let path = root.get("path").and_then(Value::as_str);
            let reason = root.get("reason").and_then(Value::as_str);
            match (path, reason) {
                (Some(path), Some(reason)) => Ok(Root {
                    path: cwd.join(path),
                    reason: reason.to_owned(),
                }),
                _ => Err(Refused::from(
                    "a root that is not `{\"path\", \"reason\"}`".to_owned(),
                )),
            }
        })
        .collect()
}

/// A list of texts, or why not.
fn texts(value: Option<&Value>, key: &str) -> Result<Vec<String>, Refused> {
    value
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .map(|item| item.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
        })
        .ok_or_else(|| Refused::from(format!("`{key}` that is not a list of texts")))
}
