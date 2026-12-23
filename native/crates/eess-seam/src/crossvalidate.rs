//! eess-crossvalidate over the seam, each operation the library's own function (finding 4152):
//!
//! - `{"op":"bindings","cwd","cases"}`: what `eess-crossvalidate-native bindings <cases.json>`
//!   writes, run in `cwd`.
//! - `{"op":"call","cwd","function","args","context"?,"host"?}`: an exported function of the package
//!   as the host called it, its arguments as the host's recorder writes them
//!   (`eess_crossvalidate_native::call`): a preset's receipt before `finishPreset`, a value, what it
//!   throws, or why it is refused; with `context`, the receipt as the kernel's `finish-preset` takes
//!   it, and a refusal as every dialect's rule is answered. A function the caller wrote is called back
//!   on the host (`judge_with`, ADR-025 clause 6).
//!
//! The projects the requests read are the handle's, kept between requests at most
//! [`crate::PROJECTS_AT_MOST`] (findings 4164, 4175).
use eess_crossvalidate_native::call::Asked;
use eess_crossvalidate_native::ts::Projects;
use eess_kernel::Invocation;
use eess_kernel::recorded_rule::{Stopped, stopped_answer};
use eess_kernel::words::Words;
use serde_json::{Map, Value};

use crate::{HostFn, PROJECTS_AT_MOST, Refused, Said, json_host, needed};

#[derive(Default)]
pub struct State {
    projects: Projects,
}

pub fn answer(
    op: &str,
    request: &Map<String, Value>,
    state: &mut State,
    run: Option<&Invocation>,
    host: Option<&mut HostFn<'_>>,
) -> Option<Result<Said, Refused>> {
    if op != "bindings" && op != "call" {
        return None;
    }
    let run = match needed(run) {
        Ok(run) => run,
        Err(refused) => return Some(Err(refused)),
    };
    let said = if op == "call" {
        call(request, state, run, host)
    } else {
        bindings(request, state, run)
    };
    state.projects.trim(PROJECTS_AT_MOST);
    Some(Ok(said))
}

/// `{"op":"call"}`: an exported function as the host called it, each function the caller wrote
/// called back on the host.
fn call(
    request: &Map<String, Value>,
    state: &mut State,
    run: &Invocation,
    host: Option<&mut HostFn<'_>>,
) -> Said {
    let function = request
        .get("function")
        .and_then(Value::as_str)
        .unwrap_or("");
    let args = request
        .get("args")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let context = request.get("context") == Some(&Value::Bool(true));
    let how = match Words::of_host(request.get("host")) {
        Ok(words) => Asked { context, words },
        Err(why) => return Said::out(format!("{}\n", stopped_answer(Stopped::Refused(why)))),
    };
    let mut asked = host.map(json_host);
    let answer = eess_crossvalidate_native::call::answer(
        function,
        args,
        &run.cwd,
        &mut state.projects,
        asked
            .as_mut()
            .map(|f| f as &mut eess_crossvalidate_native::call::Host<'_>),
        how,
    );
    Said::out(format!("{answer}\n"))
}

/// `{"op":"bindings"}`: what `eess-crossvalidate-native bindings <cases.json>` writes.
fn bindings(request: &Map<String, Value>, state: &mut State, run: &Invocation) -> Said {
    let cases = request.get("cases").unwrap_or(&Value::Null);
    let ran = eess_crossvalidate_native::cases::run_all(cases, &run.cwd, &mut state.projects);
    match ran {
        // The command line writes the answer and a line break.
        Ok(answer) => Said::out(format!("{answer}\n")),
        Err(error) => Said::failed("eess-crossvalidate-native", String::new(), "", &error),
    }
}
