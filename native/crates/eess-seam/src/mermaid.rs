//! eess-mermaid over the seam, each operation the library's own function (finding 4152):
//!
//! - `{"op":"diagram","cwd","input"}`: `diagram(input)` loaded, or its parse errors
//!   (`eess_mermaid_native::plan::diagram_answer`).
//! - `{"op":"function","name","text"}`: a function over a diagram's text that answers data
//!   (`eess_mermaid_native::plan::function_answer`); `{"op":"function","name":"mermaidVerdicts",
//!   "texts","facts"}`, eess-mermaid's outcome table over what Mermaid threw on each block
//!   (`eess_mermaid_native::verdict::verdicts_answer`).
//! - `{"op":"parse","grammar","text"}`, `{"op":"read","what","text"}`: the parser's value and
//!   what the package's functions read of a diagram, as data (finding 4591).
//! - `{"op":"rule","cwd","plan","select"?,"context"?,"host"?}`: a rule the host's builder recorded
//!   (`classes(diagram(…))…`), judged: its evidenced receipt before the filters, with `context` in
//!   the form the kernel's `terminal` takes it, beside the rule; or with `select`, what
//!   `.select()` admits; a function the caller wrote is called back on the host (`judge_with`,
//!   ADR-025 clause 6) (`eess_mermaid_native::plan::answer`); with `"describe": true`, its
//!   `describeRule()` read off the plan (`eess_mermaid_native::plan::describe_answer`).
//!
//! Its rule commands still write on stdout and exit, so they are not callable in a host's process
//! (finding 4177); the host's command line judges each rule through `rule` instead.
use eess_kernel::Invocation;
use serde_json::{Map, Value};

use crate::{HostFn, Refused, Said, needed};

pub fn answer(
    op: &str,
    request: &Map<String, Value>,
    run: Option<&Invocation>,
    host: Option<&mut HostFn<'_>>,
) -> Option<Result<Said, Refused>> {
    match op {
        "parse" | "read" => Some(parsed(op, request)),
        "function" => Some(function(request, run)),
        "diagram" => Some(diagram(request, run)),
        "rule" => Some(crate::recorded_rule(
            request,
            run,
            host,
            eess_mermaid_native::plan::answer,
            eess_mermaid_native::plan::describe_answer,
        )),
        _ => None,
    }
}

/// `{"op":"parse"}` and `{"op":"read"}`: the parser's value, or what the package's functions read
/// of a diagram, as data.
fn parsed(op: &str, request: &Map<String, Value>) -> Result<Said, Refused> {
    let text = |k: &str| request.get(k).and_then(Value::as_str);
    let (Some(name), Some(input)) = (
        text(if op == "parse" { "grammar" } else { "what" }),
        text("text"),
    ) else {
        return Err(format!("a {op} request with no text").into());
    };
    let answer = if op == "parse" {
        eess_mermaid_native::plan::parse_answer(name, input)
    } else {
        eess_mermaid_native::plan::read_answer(name, input)
    };
    Ok(Said::out(format!("{answer}\n")))
}

/// `{"op":"function"}`: a function over a diagram's text that answers data.
#[cfg_attr(
    not(feature = "nonvacuity-mutants"),
    expect(unused_variables, reason = "only the engine mutants read the run")
)]
fn function(request: &Map<String, Value>, run: Option<&Invocation>) -> Result<Said, Refused> {
    let text = |k: &str| request.get(k).and_then(Value::as_str);
    let list = |k: &str| request.get(k).and_then(Value::as_array);
    let answer_of: Box<dyn FnOnce() -> Value> = match (text("name"), text("text")) {
        // The outcome table over the blocks' facts (finding 5956, E25): blocks and facts, no text.
        (Some("mermaidVerdicts"), _) => {
            let (Some(texts), Some(facts)) = (list("texts"), list("facts")) else {
                return Err("a mermaidVerdicts request with no texts or facts"
                    .to_string()
                    .into());
            };
            Box::new(|| eess_mermaid_native::verdict::verdicts_answer(texts, facts))
        }
        (Some(name), Some(input)) => {
            Box::new(|| eess_mermaid_native::plan::function_answer(name, input))
        }
        _ => return Err("a function request with no name or text".to_string().into()),
    };
    // A non-vacuity probe's engine mutants over the line map (`mutants.rs` of
    // eess-mermaid-native), only in a library built with `nonvacuity-mutants`: loud, and
    // refused by name.
    #[cfg(feature = "nonvacuity-mutants")]
    let (answer, said) = match eess_mermaid_native::mutants::answered_with(run, answer_of) {
        Ok(answered) => answered,
        Err(why) => (serde_json::json!({ "refused": why }), String::new()),
    };
    #[cfg(not(feature = "nonvacuity-mutants"))]
    let (answer, said) = (answer_of(), String::new());
    Ok(Said::of(format!("{answer}\n"), said, 0))
}

/// `{"op":"diagram"}`: `diagram(input)` loaded, or its parse errors.
fn diagram(request: &Map<String, Value>, run: Option<&Invocation>) -> Result<Said, Refused> {
    let run = needed(run)?;
    let input = request
        .get("input")
        .and_then(Value::as_str)
        .ok_or_else(|| "a diagram request with no input".to_string())?;
    let answer = eess_mermaid_native::plan::diagram_answer(input, &run.cwd);
    Ok(Said::out(format!("{answer}\n")))
}
