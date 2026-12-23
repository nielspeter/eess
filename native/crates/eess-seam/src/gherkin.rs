//! eess-gherkin over the seam, each operation the library's own function (finding 4152):
//!
//! - `{"op":"features","cwd","root"?,"roots"}`: what `eess-gherkin-native load <root> <roots>…`
//!   writes, run in `cwd`. `root` is `features()`' own `cwd` option, kept as given; absent, `cwd`.
//! - `{"op":"parse","text","file","relPath"}`: `parseFeature(text, file, relPath)`, one feature.
//! - `{"op":"rule","cwd","plan","select"?,"context"?,"host"?}`: a rule the host's builder recorded
//!   (`scenarios(features(…))…`), judged: its evidenced receipt before the filters, with `context`
//!   in the form the kernel's `terminal` takes it, beside the rule; or with `select`, what
//!   `.select()` admits; a function the caller wrote is called back on the host (`judge_with`,
//!   ADR-025 clause 6) (`eess_gherkin_native::plan::answer`); with `"describe": true`, its
//!   `describeRule()` read off the plan (`eess_gherkin_native::plan::describe_answer`).
use eess_kernel::Invocation;
use serde_json::{Map, Value, json};

use crate::{HostFn, Refused, Said, needed};

pub fn answer(
    op: &str,
    request: &Map<String, Value>,
    run: Option<&Invocation>,
    host: Option<&mut HostFn<'_>>,
) -> Option<Result<Said, Refused>> {
    match op {
        "features" => Some(features(request, run)),
        "rule" => Some(rule(request, run, host)),
        "parse" => Some(parse(request)),
        _ => None,
    }
}

/// `{"op":"rule"}`: the answer line, the whole request read for it.
fn rule(
    request: &Map<String, Value>,
    run: Option<&Invocation>,
    host: Option<&mut HostFn<'_>>,
) -> Result<Said, Refused> {
    let line = crate::recorded_rule_with(
        request,
        run,
        host,
        |request, select, cwd, host| {
            Ok(eess_gherkin_native::plan::answer(
                request, select, cwd, host,
            ))
        },
        eess_gherkin_native::plan::describe_answer,
    )?;
    Ok(Said::out(format!("{line}\n")))
}

/// `{"op":"features"}`: what `eess-gherkin-native load` writes, run in `cwd`.
fn features(request: &Map<String, Value>, run: Option<&Invocation>) -> Result<Said, Refused> {
    let run = needed(run)?;
    let roots: Vec<String> = request
        .get("roots")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let root = request
        .get("root")
        .and_then(Value::as_str)
        .unwrap_or(&run.cwd);
    // The command line writes the answer and a line break.
    let answer = eess_gherkin_native::load::load_answer(&roots, root, &run.cwd);
    Ok(Said::out(format!("{answer}\n")))
}

/// `parseFeature(text, file, relPath)`: reads no file, so it needs no working directory.
fn parse(request: &Map<String, Value>) -> Result<Said, Refused> {
    let field = |k: &str| {
        request
            .get(k)
            .and_then(Value::as_str)
            .ok_or_else(|| Refused::from(format!("a parse request with no text `{k}`")))
    };
    let feature =
        eess_gherkin_native::load::parse_feature(field("text")?, field("file")?, field("relPath")?);
    let answer = json!(eess_gherkin_native::load::feature_json(&feature));
    Ok(Said::out(format!("{answer}\n")))
}
