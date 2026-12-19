//! eess-py over the seam (plan 0686, tasks 22 and 23; ADR-026), each operation the engine crate's
//! own:
//!
//! - `{"op":"facts","cwd","environment","files"}`: each file's facts, read as the environment's
//!   Python reads it (`eess_py_native::facts`): `{"judged":true,"files":[{"file","facts"}|{"file",
//!   "syntax":{"message","offset"}}|{"file","declined":<why>}…]}`.
//! - `{"op":"rule","cwd","plan","environment","roots","runs"?,"declared"?,"select"?,"terminal"?,
//!   "format"?}`: the rule judged ([`eess_py_native::judge`]), each file with the roots of the run of
//!   pytest that holds it (plan 0686, task 97); with `terminal` (`check`, `warn` or `violations`),
//!   what the kernel's terminal says of its receipt, its writes and what it returned or threw (task
//!   56). A handle keeps the projects its rules read ([`State`]): the rules of one project read it once.
//! - `{"op":"resolve","cwd","environment","roots","files"}`: each file's module, by the longest
//!   root that holds it, and what each of its imports names, found as importlib's finders would over
//!   the environment's path and the roots, running nothing (`eess_py_native::resolve`), each
//!   relatively bound name qualified, and the calls that import by name when they run:
//!   `{"judged":true,"files":[{"file","module","package","imports":[…],"dynamic":[…]}…]}`.
//!
//! - `{"op":"derived","cwd","derived":{"at","files","folders"}}`: whether what the host derived the
//!   roots and the environment from still holds ([`eess_py_native::derived`], bug 0797): each file it
//!   read or probed and each folder it listed since `at`, asked through the kernel's door and kept in
//!   the handle's bounded map; `{"holds":true|false}`. The host derives them again where it does not.
//!
//! The environment is what only the interpreter knows, read by the host (ADR-026 clause 1); the
//! roots are the host's, each with its reason (clause 2). A path is read from `cwd`. Each request is
//! judged on a thread of its own with a stack of [`STACK`], whatever thread the host calls from and
//! whatever `RUST_MIN_STACK` says, so the parser's depth guard has the budget it was measured with
//! (spike 0687). A panic on that thread is the seam call's, as one on the calling thread is
//! ([`crate::quiet::on_its_own_thread`]).
use std::path::Path;

use eess_kernel::Invocation;
use eess_py_native::resolve::{Environment, Resolver, Root, dynamic_imports, qualify_relative};
use eess_py_native::{Parse, PyVersion, request};
use serde_json::{Map, Value, json};

use crate::{Refused, Said, needed};

/// What a handle keeps of eess-py's: the projects its rules read (plan 0686, task 56), and what its host
/// derived their roots and environment from (bug 0797), until `clear()`.
#[derive(Default)]
pub struct State {
    held: std::sync::Arc<std::sync::Mutex<eess_py_native::judge::Held>>,
    host: eess_py_native::derived::HostReads,
}

/// The stack each request is judged on: the seam pool's threads' default, above the 291 KiB the
/// deepest input took in the release profile (spike 0687).
const STACK: usize = 2 << 20;

pub fn answer(
    op: &str,
    request: &Map<String, Value>,
    run: Option<&Invocation>,
    state: &mut State,
) -> Option<Result<Said, Refused>> {
    #[cfg(feature = "planted-panic")]
    let planted = op == "panic";
    #[cfg(not(feature = "planted-panic"))]
    let planted = false;
    if !planted && !matches!(op, "facts" | "resolve" | "rule" | "derived") {
        return None;
    }
    let run = match needed(run) {
        Ok(run) => run.clone(),
        Err(refused) => return Some(Err(refused)),
    };
    if op == "derived" {
        // Paths stamped, no source parsed: on the calling thread.
        let said = eess_py_native::derived::answer(request, &run.cwd, &mut state.host);
        return Some(
            said.map(|answer| Said::out(format!("{answer}\n")))
                .map_err(Refused::from),
        );
    }
    let request = request.clone();
    let op = op.to_owned();
    let held = std::sync::Arc::clone(&state.held);
    let thread = std::thread::Builder::new()
        .name("eess-py".to_owned())
        .stack_size(STACK);
    let judged = crate::quiet::on_its_own_thread(thread, move || {
        #[cfg(feature = "planted-panic")]
        if planted {
            crate::planted::on_this_thread("eess-py's thread");
        }
        // What the author reads is in Python's spelling (plan 0686, task 43's part).
        judge(&op, &request, &run, &held).map(|mut answer| {
            eess_py_native::words::answer_in_python(&mut answer);
            answer
        })
    })
    .map_err(|error| Refused::from(format!("eess-py could not start its thread: {error}")))
    .and_then(|judged| judged);
    Some(judged.map(|answer| Said::out(format!("{answer}\n"))))
}

fn judge(
    op: &str,
    request: &Map<String, Value>,
    run: &Invocation,
    held: &std::sync::Mutex<eess_py_native::judge::Held>,
) -> Result<Value, Refused> {
    if op == "rule" {
        // A hand-written function is refused by name until task 58, so no host is asked yet.
        let mut held = held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        return crate::recorded_rule_with(
            request,
            Some(run),
            None,
            |request, select, cwd, _host| rule(request, select, cwd, run, &mut held),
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
    let reading = std::sync::Arc::new(eess_py_native::disk::Reading::new());
    let resolver = Resolver::new(reading, environment, roots, version);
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

/// `{"op": "rule"}` (spike 0695): the plan judged with the environment and the roots beside it,
/// read as `eess_py_native::judge::rule_request` reads them; a Python eess-py does not read refuses
/// the rule by name.
fn rule(
    request: &Map<String, Value>,
    select: bool,
    cwd: &str,
    run: &Invocation,
    held: &mut eess_py_native::judge::Held,
) -> Result<Value, Refused> {
    let terminal = match request.get("terminal") {
        None => None,
        Some(Value::String(terminal)) if !select => Some(terminal.as_str()),
        Some(_) if select => {
            return Err(Refused::from(
                "a rule request with both `select` and `terminal`: a selection has no terminal"
                    .to_owned(),
            ));
        }
        Some(other) => {
            return Err(Refused::from(format!(
                "a `terminal` that is not a text: {other}"
            )));
        }
    };
    let format = match request.get("format") {
        None => eess_kernel::report::OutputFormat::Terminal,
        Some(format) => format
            .as_str()
            .and_then(|format| eess_kernel::report::OutputFormat::parse(format, run))
            .ok_or_else(|| {
                Refused::from(format!(
                    "a `format` that is not \"terminal\", \"json\", \"github\" or \"auto\": {format}"
                ))
            })?,
    };
    let answered = eess_py_native::judge::rule_request_held(request, select, cwd, held)
        .map_err(Refused::from)?;
    let (Some(terminal), Some((rule, collected))) = (terminal, answered.judged) else {
        return Ok(answered.said);
    };
    let mut said = eess_py_native::judge::terminal_answer(&rule, collected, terminal, format, cwd)
        .map_err(Refused::from)?;
    // What the walk did not walk and what the caller declared, as the receipt carries them, and what a
    // green says of a declaration the project's configuration contradicts (task 97).
    for key in ["leftOut", "declared"] {
        if let Some(value) = answered.said.get(key) {
            said[key] = value.clone();
        }
    }
    let notes: Vec<String> = answered
        .said
        .get("declared")
        .and_then(request::contradicted)
        .into_iter()
        .collect();
    said["notes"] = json!(notes);
    Ok(said)
}

/// The environment the host read (ADR-026 clause 1), its paths read from `cwd`.
fn environment(environment: Option<&Value>, cwd: &str) -> Result<Environment, Refused> {
    request::environment(environment, cwd).map_err(Refused::from)
}

/// The Python an environment names (`version_info`): one eess-py reads, or why not.
fn version(environment: Option<&Value>) -> Result<Result<PyVersion, String>, Refused> {
    request::version(environment).map_err(Refused::from)
}

/// The roots the host derived (ADR-026 clause 2), each with its reason, read from `cwd`.
fn roots(roots: Option<&Value>, cwd: &Path) -> Result<Vec<Root>, Refused> {
    request::roots(roots, cwd).map_err(Refused::from)
}

/// A list of texts, or why not.
fn texts(value: Option<&Value>, key: &str) -> Result<Vec<String>, Refused> {
    request::texts(value, key).map_err(Refused::from)
}
