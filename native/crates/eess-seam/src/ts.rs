//! eess-ts over the seam: four operations, each `eess-ts-native`'s own request handling, called in
//! its library (finding 4152), so each answer is that command's by construction:
//!
//!   {"op":"rule","cwd","id","plan","where"?}          `serve`'s answer line for one rule
//!   {"op":"expand","cwd","expand": <a preset's call>}  `serve`'s answer line for an `expand`
//!   {"op":"diagnose","cwd","diagnose": {…}}            `serve`'s answer line for eess-ts's `diagnose()`
//!   {"op":"check","cwd","plans":[{"file","plan"}],"matchers"?}
//!                                                     what `check [--matchers f] <plan.json>…` writes
//!                                                     on stdout and stderr, and its exit status
//!   {"op":"elements","method","plan","elements","context"?,"tsconfig","workspace"?,"held"?}
//!                                                     a condition's `evaluate(elements, context)`, a
//!                                                     predicate's `test(element)` or a matcher's
//!                                                     `matches(node)` a caller made itself, judged on
//!                                                     the elements given (finding 5204):
//!                                                     `{"value": bool}` or `{"violations": […]}`;
//!                                                     with `"describe": "test" | "evaluate" |
//!                                                     "matches"`, what the recipe says it is:
//!                                                     `{"description", "syntaxKinds"}`; with
//!                                                     `"describe": "globs"`, the globs it declares:
//!                                                     `{"globs": tree | null}`; `"method":
//!                                                     "trivia"`, a comment matcher's
//!                                                     `matchedTriviaPositions(node)`:
//!                                                     `{"positions": […]}`; a matcher that writes a
//!                                                     warning when asked adds `"stderr"` (finding 5211);
//!                                                     `"method": "type"`, a type matcher applied to
//!                                                     the `"type"` facts the host's checker read:
//!                                                     `{"value": bool}`; with a host, a predicate's
//!                                                     or condition's type reads are asked of the
//!                                                     caller's checker (`typeReads` of the elements
//!                                                     given, by index); `"method": "pairs"`, a
//!                                                     cross-layer pair condition's `evaluate(pairs,
//!                                                     context)` on the `layers` and `pairs` given
//!                                                     (`{"violations"}`, or `{"wants": "symbols"}`
//!                                                     for its extractors' symbols; finding 5206);
//!                                                     `"viewed": true`, the elements are views a
//!                                                     rule's call back handed out, judged on the
//!                                                     read that rule holds (finding 5531);
//!                                                     `"held": {"id", "version"}`, a project built
//!                                                     by hand a rule named, its texts sent in
//!                                                     `heldProjects` once per handle, else asked
//!                                                     again by `{"heldMissing": [{"id",
//!                                                     "version"}]}` (finding 5616); `"each": true`
//!                                                     with `"method": "test"`, the test of each
//!                                                     element: `{"values": [true | false | null…]}`,
//!                                                     or `{"values": null}` where none is judged
//!                                                     here, never a decline (finding 5647)
//!   {"op":"call","function","args"}                    one of eess-ts's exported functions that
//!                                                     reads or judges, called by its caller
//!                                                     (`eess_ts_native::called`, finding 5209):
//!                                                     `{"value"}` or `{"threw": {"name",
//!                                                     "message"}}`, what it writes on stderr apart;
//!                                                     a node naming its file by `"held": {"realm",
//!                                                     "id", "version"}`, the file the handle keeps,
//!                                                     its text sent once per handle and version,
//!                                                     else asked again by `{"heldMissing":
//!                                                     [{"realm", "id", "version"}]}` (bug 0703)
//!   {"op":"diskSet","tsconfig"}                       `diskSet(project)`'s walk, held for the host:
//!                                                     `{"diskSet": <its number>, "exhaustion"}`;
//!                                                     each later `call` of `diskSet` names the
//!                                                     number (argument 3) and is answered from
//!                                                     that walk (findings 5323, 5350)
//!   {"op":"release","diskSet"}                        the walk given back, once the host's disk set
//!                                                     is collected: `{"ok": true, "held": <walks
//!                                                     held now>}`
//!
//! On a handle, projects stay loaded between requests as `serve` keeps them, by working directory,
//! at most [`crate::PROJECTS_AT_MOST`] in each map (finding 4164); the files calls name, at most
//! [`crate::HELD_FILES_AT_MOST`] of their readings' weight (bug 0703). The disk sets' walks are the
//! process's, not a handle's: a host's function the engine calls back asks through the next handle,
//! and `clear()` keeps them, as eess-ts's `clearRegisteredCaches` kept its disk sets (finding 5350).
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use eess_kernel::Invocation;
use eess_ts_native::vacuity::{DiskSet, DiskSets};
use eess_ts_native::{check, serve};
use serde_json::{Map, Value, json};

use crate::{HELD_FILES_AT_MOST, PROJECTS_AT_MOST, Refused, Said, needed};

#[derive(Default)]
pub struct State {
    /// `serve`'s link: the projects of rule lines.
    link: Option<serve::Link>,
    /// `check`'s: the projects read for a run's rules, by working directory and what they were
    /// read with.
    held: check::Held,
    /// The read the last views a caller asked a token of were judged on (finding 5531).
    viewed: eess_ts_native::elements_only::ViewedRead,
    /// The files the calls about their nodes name, each read once while kept (bug 0703).
    files: eess_ts_native::called::HeldFiles,
}

/// `diskSet(project)`'s walks, one per disk set the host holds, until it gives each back (findings
/// 5323, 5350). The host's numbers are given here, so the threads of one process (Node's workers
/// share the library) never name each other's walk.
static DISKS: LazyLock<Mutex<DiskSets>> = LazyLock::new(Mutex::default);

/// The walks held. A panic is caught inside a request, never while they are held; were the lock
/// poisoned, what it holds is still whole (each change is one insert or remove).
fn disks() -> MutexGuard<'static, DiskSets> {
    DISKS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn answer(
    op: &str,
    request: &Map<String, Value>,
    state: &mut State,
    run: Option<&Invocation>,
    host: Option<&mut crate::HostFn<'_>>,
    carried: bool,
) -> Option<Result<Said, Refused>> {
    if !matches!(
        op,
        "rule" | "expand" | "check" | "diagnose" | "elements" | "call" | "diskSet" | "release"
    ) {
        return None;
    }
    // Neither reads the working directory: a release is asked bare, from the host's finalizer.
    match op {
        "diskSet" => return Some(disk_set_op(request)),
        "release" => return Some(release_op(request)),
        _ => {}
    }
    let run = match needed(run) {
        Ok(run) => run,
        Err(refused) => return Some(Err(refused)),
    };
    Some(match op {
        "elements" => elements_op(request, host, &mut state.viewed),
        "call" => call_op(request, run, carried, &mut state.files),
        "check" => {
            eess_ts_native::elements_only::a_rule_begins();
            let said = check_op(request, state, run);
            state.held.trim(PROJECTS_AT_MOST);
            said
        }
        _ => {
            // A rule begins: the reads kept for views are checked against the disk before they are
            // used again (finding 5646).
            eess_ts_native::elements_only::a_rule_begins();
            let link = match &mut state.link {
                Some(link) => {
                    link.run_as(run.clone());
                    link
                }
                None => state.link.insert(serve::Link::new(run.clone())),
            };
            // `serve` writes each answer as a line. A request with a host has its calls answered
            // on the calling thread, where the host's functions run (`Engine::judge_with`): a
            // rule's hand-written conditions are called back with views of its elements (decision
            // record 4340).
            // A selection's answer is written around its views' text (finding 4920), and the
            // line break pushed onto it, not a copy of it.
            let mut answer = link.answer_text_with(&Value::Object(request.clone()), host);
            answer.push('\n');
            link.trim(PROJECTS_AT_MOST);
            Ok(Said::out(answer))
        }
    })
}

/// `{"op":"elements"}`: `eess_ts_native::elements_only`'s judgement of one call a caller made of a
/// condition, a predicate or a matcher on elements it holds. The line is `{"value": bool}` or
/// `{"violations": […]}`; what the engine cannot identify or read is refused by its reason.
fn elements_op(
    request: &Map<String, Value>,
    host: Option<&mut crate::HostFn<'_>>,
    viewed: &mut eess_ts_native::elements_only::ViewedRead,
) -> Result<Said, Refused> {
    use eess_ts_native::elements_only::{
        Answer, Call, declared_globs, describe, judge_keeping, type_matches, warning,
    };
    let text = |k: &str| request.get(k).and_then(Value::as_str);
    let method = text("method").ok_or("an elements call with no method".to_string())?;
    let none = Vec::new();
    let elements = request
        .get("elements")
        .and_then(Value::as_array)
        .unwrap_or(&none);
    let tsconfig: Vec<String> = request
        .get("tsconfig")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let call = Call {
        method,
        plan: request.get("plan").unwrap_or(&Value::Null),
        elements,
        context: request.get("context").unwrap_or(&Value::Null),
        tsconfig: &tsconfig,
        workspace: request.get("workspace").and_then(Value::as_bool) == Some(true),
        held: request.get("held").filter(|h| !h.is_null()),
        viewed: request.get("viewed").and_then(Value::as_bool) == Some(true),
    };
    if method == "pairs" {
        let line =
            match eess_ts_native::elements_only::pairs(&call, &Value::Object(request.clone()))? {
                eess_ts_native::elements_only::Paired::Found(v) => {
                    serde_json::json!({ "violations": v })
                }
                eess_ts_native::elements_only::Paired::WantsSymbols => {
                    serde_json::json!({ "wants": "symbols" })
                }
            };
        return Ok(Said::out(format!("{line}\n")));
    }
    if method == "type" {
        let facts = request
            .get("type")
            .ok_or("a type matcher asked of no type".to_string())?;
        let value = type_matches(&call, facts)?;
        return Ok(Said::out(format!(
            "{}\n",
            serde_json::json!({ "value": value })
        )));
    }
    if request.get("describe").and_then(Value::as_str) == Some("globs") {
        let globs = declared_globs(&call)?;
        return Ok(Said::out(format!(
            "{}\n",
            serde_json::json!({ "globs": globs })
        )));
    }
    if let Some(kind) = request.get("describe").and_then(Value::as_str) {
        let (description, kinds) = describe(&Call {
            method: kind,
            ..call
        })?;
        let line = serde_json::json!({ "description": description, "syntaxKinds": kinds });
        return Ok(Said::out(format!("{line}\n")));
    }
    // The host's TypeScript checker, where the caller's request brings one (finding 5206).
    let mut checker = host.map(|host| {
        move |call: Value| -> Result<Value, String> {
            let text = host(call.to_string())?;
            serde_json::from_str(&text).map_err(|e| format!("the host's answer is not JSON: {e}"))
        }
    });
    let checked = checker
        .as_mut()
        .map(|c| c as &mut eess_ts_native::elements_only::Checker<'_>);
    // Elements of a project built by hand name its version: one this handle was not sent is asked
    // of the host again, as a rule's is (finding 5616).
    viewed.receive(request.get("heldProjects"));
    if let Some(missing) = viewed.missing(&call) {
        let line = json!({ "heldMissing": [missing] });
        return Ok(Said::out(format!("{line}\n")));
    }
    // `"each": true`: the test of each element, those not judged here `null`, and all of them where
    // none is; never a decline, as no caller asked it (finding 5647).
    if request.get("each").and_then(Value::as_bool) == Some(true) {
        let values = eess_ts_native::elements_only::test_each(&call, viewed)
            .map_or(Value::Null, |each| json!(each));
        return Ok(Said::out(format!("{}\n", json!({ "values": values }))));
    }
    let mut line = match judge_keeping(&call, checked, viewed)? {
        Answer::Value(b) => serde_json::json!({ "value": b }),
        Answer::Violations(v) => serde_json::json!({ "violations": v }),
        Answer::Positions(p) => serde_json::json!({ "positions": p }),
    };
    // What the matcher writes the first time it is asked; the host writes it once per matcher.
    if let Some(text) = warning(&call) {
        line["stderr"] = Value::String(format!("{text}\n"));
    }
    Ok(Said::out(format!("{line}\n")))
}

/// `{"op":"diskSet","tsconfig"}`: the project's disk walked now, outside the lock, and held under a
/// new number: `{"diskSet": <number>, "exhaustion": … | null}`.
fn disk_set_op(request: &Map<String, Value>) -> Result<Said, Refused> {
    let tsconfig = request
        .get("tsconfig")
        .and_then(Value::as_str)
        .ok_or("a diskSet with no tsconfig".to_string())?;
    let disk = DiskSet::of(tsconfig);
    let exhaustion = disk.exhaustion();
    let held = disks().hold(disk);
    let line = json!({ "diskSet": held, "exhaustion": exhaustion });
    Ok(Said::out(format!("{line}\n")))
}

/// `{"op":"release","diskSet"}`: the walk held by that number let go (none, for a number not held
/// now): `{"ok": true, "held": <walks held now>}`.
fn release_op(request: &Map<String, Value>) -> Result<Said, Refused> {
    let id = request
        .get("diskSet")
        .and_then(Value::as_u64)
        .ok_or("a release that names no disk set".to_string())?;
    let mut held = disks();
    let gone = held.release(id);
    let line = json!({ "ok": true, "held": held.held() });
    drop(held);
    // Dropped outside the lock: a large repository's walk takes a while to free.
    drop(gone);
    Ok(Said::out(format!("{line}\n")))
}

/// `{"op":"call","function","args"}`: `eess_ts_native::called`'s answer, its stderr the answer's.
/// `diskSet` of a project the host numbers is answered from the walk held by that number.
/// `{"op":"call"}`; `carried`: its texts carry half of a surrogate pair alone as stand-ins
/// (finding 5401), answered by `called::answer_carrying`. A node naming a file the handle keeps is
/// read from `files`; one naming a file it does not keep and does not send is answered
/// `{"heldMissing"}`, and the host sends it again (bug 0703).
fn call_op(
    request: &Map<String, Value>,
    run: &Invocation,
    carried: bool,
    files: &mut eess_ts_native::called::HeldFiles,
) -> Result<Said, Refused> {
    let function = request
        .get("function")
        .and_then(Value::as_str)
        .ok_or("a call that names no function".to_string())?;
    let none = Vec::new();
    let args = request
        .get("args")
        .and_then(Value::as_array)
        .unwrap_or(&none);
    let called = if carried {
        eess_ts_native::called::answer_carrying(function, args)?
    } else if function == "diskSet" {
        eess_ts_native::called::disk_set_held(args, &mut disks())?
    } else {
        let received = files.receive(args);
        let called = match &received {
            Ok(missing) if missing.is_empty() => Some(eess_ts_native::called::answer_held(
                function,
                args,
                run,
                Some(files),
            )),
            _ => None,
        };
        // Whatever the call answers, what it brought is trimmed with what the handle keeps.
        files.trim(HELD_FILES_AT_MOST);
        let missing = received?;
        match called {
            Some(called) => called?,
            None => {
                return Ok(Said::out(format!(
                    "{}\n",
                    json!({ "heldMissing": missing })
                )));
            }
        }
    };
    let (line, stderr) = eess_ts_native::called::line(called);
    Ok(Said::of(format!("{line}\n"), stderr, 0))
}

/// The name the matchers are handed over by: no plan file can be named so.
const MATCHERS: &str = "\u{0}matchers";

/// `eess-ts-native check [--matchers <matchers>] <file>…` with each plan file's text the plan's:
/// what it writes on each stream, and its exit status, as the command line ends.
fn check_op(
    request: &Map<String, Value>,
    state: &mut State,
    run: &Invocation,
) -> Result<Said, Refused> {
    let plans = request
        .get("plans")
        .and_then(Value::as_array)
        .ok_or("a check with no plans list".to_string())?;
    let mut args: Vec<String> = Vec::new();
    let mut texts: Vec<(String, String)> = Vec::new();
    if let Some(matchers) = request.get("matchers").filter(|m| !m.is_null()) {
        args.extend([String::from("--matchers"), MATCHERS.to_string()]);
        texts.push((MATCHERS.to_string(), matchers.to_string()));
    }
    for given in plans {
        let file = given["file"]
            .as_str()
            .ok_or("a plan with no file name".to_string())?;
        args.push(file.to_string());
        texts.push((file.to_string(), given["plan"].to_string()));
    }
    let read = |path: &str| -> std::io::Result<String> {
        texts
            .iter()
            .find(|(name, _)| name == path)
            .map(|(_, text)| text.clone())
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))
    };
    let ran = check::command("check", &args, run, &read, &mut state.held);
    let (stdout, stderr) = (ran.stdout(), ran.stderr());
    Ok(match ran.end {
        Ok(code) => Said::of(stdout, stderr, code),
        Err(fail) => Said::failed("eess-ts-native", stdout, &stderr, &fail.to_string()),
    })
}
