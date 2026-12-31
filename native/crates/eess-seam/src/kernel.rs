//! The kernel of eess (`@nielspeter/eess`) over the seam: a rule's receipt filtered and reported by
//! the native kernel (ADR-025 clause 1, finding 4285). A dialect judges a rule and hands back its
//! receipt; the host's terminal hands that receipt here, with what the rule says about its filters,
//! and gets back what the kernel's terminal writes, returns and throws. Every operation is the
//! kernel library's own function (`eess_kernel::terminal`, `eess_kernel::report`):
//!
//!   {"op":"terminal","terminal":"violations"|"check"|"warn","receipt","rule","sources"?,
//!    "format"?,"baseline"?,"diff"?}        `TerminalBuilder.violations()` / `executeCheck` /
//!                                          `executeWarn` over the receipt
//!   {"op":"finish-preset","receipt","report"?,"expectEmpty"?,"format"?,"reason"?}
//!                                          `finishPreset(receipt, options)`
//!   {"op":"report","receipt","format"?,"reason"?}
//!                                          `reportViolations(receipt, options)`
//!   {"op":"state", "read"|"reset"|"record"|"coverage"|"active"|"suppression": …}
//!                                          the run's state: the comment suppressions, the diff
//!                                          notice said, the edge coverage, the violations written
//!   {"op":"rule","plan","context"?}       a kernel rule over the host's elements judged (finding
//!                                          4630): `correspondence()`, or a builder extending the
//!                                          kernel's `RuleBuilder`/`TerminalBuilder` outside eess,
//!                                          its evidenced receipt before the filters, each function
//!                                          the caller wrote called back (`eess_kernel::host_rule`)
//!   {"op":"apply-fixes","fixes","write"}   `applyFixes(violations, { write })` over the fixes the
//!                                          violations carry (finding 4631), a relative file read
//!                                          from `cwd`; a failed read or write is Node's `fs` error
//!   {"op":"run","run",…}                   the end of a run: a command line's `check` or `checkAll`
//!                                          over the receipts its rules answered (finding 5956,
//!                                          `kernel/run.rs`), and eess-ts's other commands' (5988)
//!   {"op":"derived","derived":{"at","torn","seen"}}
//!                                          whether what a host derived from the disk itself still
//!                                          holds, judged from the stamps it took by the door's rule
//!                                          (`eess_kernel::derived`, bugs 0797 and 0832): `{"holds"}`
//!   {"op":"hold","value"} / {"op":"release","held"}
//!                                          a value sent once and named after as `{"$held": <id>}`
//!                                          (a baseline, a diff filter: finding 5956's step 13,
//!                                          `eess_kernel::held`): `{"held": <id>}`; released, `{}`
//!   {"op":"call","function","args"}       one of the kernel's functions a host exports under eess's
//!                                          name, called (finding 5201): the formatters, the code
//!                                          frame and the exclusion comments; the line is `{"value"}`;
//!                                          and those that read or judge (finding 5209, `calls`)
//!
//! A check option `baseline` or `diff` the caller wrote (`{"caller": true}`: a `filterNew` or a
//! `filterToChanged` of its own) is called back on the host, `{"call": "filterNew" |
//! "filterToChanged", "violations": [<ref>…], "receipt", "before"}` → `{"kept": [<index> |
//! {"violation"}…], "same"}` (finding 5252): the findings left, as refs into the receipt, and
//! whether that list is still the receipt; the host answers the places of those its filter kept in
//! what it was handed, or one it made, and whether it handed back the very list. `before`: what the
//! terminal wrote before the call and the host has not made, which it makes first (finding 5850).
//!
//! A receipt's member the host holds (`{"$member": {"held": <i>}}`: a cause's object, function,
//! symbol or bigint, finding 5758) is written by the host each time a report reads it, as stock's
//! formats read the caller's own value there: `{"call": "write", "members": [{"held", "as": "text" |
//! "string" | "concat" | "json", "key"?}]}` → `{"values": [{"text"} | {"json"} | {"omitted": true} |
//! {"threw": {"name", "message"}}]}`. What writing one threw ends the terminal there (finding
//! 5759): the answer is what was written before, and `"raise": {"name", "message"}`, which the
//! host throws after it writes them.
//!
//! What JavaScript keeps in module variables for a run (`comment-suppression.ts`,
//! `diff-disclosure.ts`, `edge-coverage.ts`, the emission count of `report.ts`) is the handle's
//! [`State`], so a host
//! keeps one handle for its run's reporting, as a realm keeps one copy of the kernel's modules.
//!
//! A receipt is `{"violations": [<the kernel's serde form>…], "evidence": {…} | null}` (`null`: a
//! bare array, which the evidence gate refuses). The answer line says what the terminal did:
//!
//!   {"writes": [[<"stderr"|"stdout">, <text>]…],  each write, in the order made
//!    "result": {"violations": [<ref>…], "evidence"} | null,
//!    "threw": {"violations": [<ref>…], "reason", "evidence"} | null}
//!
//! A `<ref>` is `{"at": <i>, "set"?: {…}}`, the receipt's own violation `i` with the fields the
//! filters stamped on it (the kernel stamps in place, so the host keeps its own object and every key
//! the kernel does not model, such as eess-md's `fix`), or `{"violation": {…}}`, one the kernel made.
use std::collections::BTreeSet;
use std::sync::Arc;

use eess_kernel::baseline::Baseline;
use eess_kernel::collect_result::{Columns, Evidence};
use eess_kernel::diff_aware::DiffFilter;
use eess_kernel::emitter::is_emitter_finding;
use eess_kernel::exclusion_comments::parse_exclusion_comments;
use eess_kernel::filters::{
    DiskWaivers, Exclusion, NamesNone, ReadFiles, RuleContext, Sight, WaiverSource, Waivers,
};
use eess_kernel::report::{
    OutputFormat, PresetReportOptions, ReportMode, RuleError, finish_preset_with,
    report_violations_with,
};
use eess_kernel::rows::{
    Row, RowsOptions, Stamps, apply_filters_rows, execute_check_rows, execute_warn_rows,
};
use eess_kernel::session::{EdgeCoverage, UntestedReason};
use eess_kernel::terminal::{
    ChangedFilter, CheckOptions, KnownFilter, execute_check, execute_warn_receipt,
};
use eess_kernel::violation::{MemberWriter, Thrown, Writing};
use eess_kernel::words::Words;
use eess_kernel::{CollectResult, Invocation, Session, Violation};
use serde_json::{Map, Value, json};

use crate::{HostFn, Refused, Said, json_host, needed};

mod calls;
mod decided;
mod pairs;
pub mod predicates;
mod run;

/// A run's reporting state, kept on the handle between requests.
#[derive(Default)]
pub struct State {
    session: Option<Session>,
    /// A run that reports each rule as it goes, begun and not yet finished (`kernel/run.rs`).
    reporting: Option<eess_kernel::cli::Reporting>,
}

impl State {
    /// The run's session, writing nothing yet, in the request's working directory, with its colour
    /// (`ansi.ts`: the environment, and whether the host's stdout is a terminal), and with the words of
    /// the request's `host`: a handle keeps none of them for the request after it, which may be another
    /// language's.
    fn session(
        &mut self,
        run: &Invocation,
        request: &Map<String, Value>,
    ) -> Result<&mut Session, String> {
        let words = Words::of_host(request.get("host"))?;
        let mut run = run.clone();
        run.stdout_is_terminal =
            request.get("stdoutIsTerminal").and_then(Value::as_bool) == Some(true);
        // Its colour, and where its repository lies, as the run's environment says them.
        let read = Session::for_invocation(&run);
        let (color, workspace) = (read.color, read.workspace);
        // Only its writes are read, each answered as one (`writes`).
        let session = self.session.get_or_insert_with(|| {
            let mut session = Session::new(run.cwd.clone());
            session.writes_only();
            session
        });
        session.take_streams();
        session.take_raised();
        session.cwd = run.cwd;
        session.color = color;
        session.workspace = workspace;
        session.words = words;
        Ok(session)
    }
}

pub fn answer(
    op: &str,
    request: &Map<String, Value>,
    receipt: Option<CollectResult>,
    state: &mut State,
    run: Option<&Invocation>,
    host: Option<&mut HostFn<'_>>,
) -> Option<Result<Said, Refused>> {
    if !matches!(
        op,
        "terminal"
            | "finish-preset"
            | "report"
            | "hold"
            | "release"
            | "state"
            | "rule"
            | "apply-fixes"
            | "call"
            | "run"
            | "derived"
    ) {
        return None;
    }
    Some(answered(op, request, receipt, state, run, host))
}

/// One of the kernel's operations: its answer line.
fn answered(
    op: &str,
    request: &Map<String, Value>,
    receipt: Option<CollectResult>,
    state: &mut State,
    run: Option<&Invocation>,
    host: Option<&mut HostFn<'_>>,
) -> Result<Said, Refused> {
    if op == "hold" {
        let value = request
            .get("value")
            .ok_or_else(|| "a hold with no value".to_string())?
            .clone();
        let id = eess_kernel::held::hold(value);
        return Ok(Said::out(format!("{}\n", json!({ "held": id }))));
    }
    if op == "release" {
        let id = request
            .get("held")
            .and_then(Value::as_u64)
            .ok_or_else(|| "a release that names no held value".to_string())?;
        eess_kernel::held::release(id);
        return Ok(Said::out("{}\n".to_string()));
    }
    let run = needed(run)?;
    let line = match op {
        "rule" => rule(request, host),
        "apply-fixes" => apply_fixes(request, &run.cwd)?,
        "derived" => eess_kernel::derived::answer(request, &run.cwd)?,
        "run" => {
            let mut reporting = state.reporting.take();
            let session = state.session(run, request)?;
            let line = run::run(request, session, &mut reporting, host);
            state.reporting = reporting;
            // `explain`'s agent block can hold half of a surrogate pair alone (a group's title after
            // a character past the Basic Multilingual Plane), carried as its stand-in: written as
            // `JSON.stringify` writes it, so the host's text holds the half (finding 5988).
            if request.get("run").and_then(Value::as_str) == Some("eess-ts-explain") {
                let text = format!("{}\n", line?);
                return Ok(Said::out(
                    eess_kernel::carried::json_escaped(&text).into_owned(),
                ));
            }
            line?
        }
        _ => {
            let session = state.session(run, request)?;
            match op {
                "call" => match call(request, receipt, session, host)? {
                    Called::Line(line) => line,
                    Called::Beside(text) => return Ok(Said::out(value_beside(text))),
                },
                "terminal" => match terminal(request, receipt, session, host)? {
                    (line, None) => line,
                    (line, Some(made)) if request.get("beside") == Some(&Value::Bool(true)) => {
                        return Ok(Said::out(beside(line, session, made)));
                    }
                    (mut line, Some(made)) => {
                        line["writes"] = json!(unmade(&session.writes_in_order(), made).0);
                        line
                    }
                },
                "finish-preset" => preset(request, session, host)?,
                "report" => report(request, session, host)?,
                _ => run_state(request, session, host)?,
            }
        }
    };
    Ok(Said::out(format!("{line}\n")))
}

/// A terminal's answer line with the text of each write handed beside it (`"beside": true`, finding
/// 6184): written after the line and its line break, one after another, each named in the line by
/// its length in UTF-16 code units (`{"beside": n}`), so a report of ten megabytes is neither
/// escaped into the line nor read back out of it, nor copied: the answer is written into the
/// longest write's own text. The writes are the session's, taken, but the first `made` of each
/// stream, which the host made already (finding 5759).
fn beside(mut line: Value, session: &mut Session, made: (usize, usize)) -> String {
    let mut left = not_made(made);
    let writes: Vec<(&'static str, String)> = session
        .take_writes()
        .into_iter()
        .filter(|(stream, _)| left(stream))
        .collect();
    line["writes"] = writes
        .iter()
        .map(|(stream, text)| json!([stream, { "beside": utf16_units(text) }]))
        .collect();
    let longest = (0..writes.len()).max_by_key(|&i| writes[i].1.len());
    let mut before = line.to_string();
    before.push('\n');
    let Some(longest) = longest else {
        return before;
    };
    let mut texts = writes.into_iter().map(|(_, text)| text);
    for text in texts.by_ref().take(longest) {
        before.push_str(&text);
    }
    let Some(mut out) = texts.next() else {
        return before;
    };
    // Room for the answer's own head too, written before it in place (`Said::answer`).
    out.reserve(before.len() + 256);
    out.insert_str(0, &before);
    for text in texts {
        out.push_str(&text);
    }
    out
}

/// How many UTF-16 code units `text` is, as a host's string counts it.
fn utf16_units(text: &str) -> usize {
    if text.is_ascii() {
        text.len()
    } else {
        text.chars().map(char::len_utf16).sum()
    }
}

/// What a call answers: its line, or a formatter's report handed beside it ([`value_beside`]).
enum Called {
    Line(Value),
    Beside(String),
}

/// A formatter's answer with its report handed beside the line (`"beside": true`, bug 0710), as a
/// terminal's writes are ([`beside`]): `{"value": {"beside": n}}`, its line break, then the report
/// as it is, neither escaped into the line nor read back out of it; written into the report's own
/// text, with room for the answer's head (`Said::answer`). Its length is counted here, so the answer
/// must not be escaped after (`carried::json_escaped`, `Kept::answer`): the kernel's calls refuse a
/// request that carries a stand-in for half a surrogate pair (`Kept::dispatch_read`), as a terminal's
/// beside writes rely on too.
fn value_beside(mut report: String) -> String {
    let line = format!(
        "{}\n",
        json!({ "value": { "beside": utf16_units(&report) } })
    );
    report.reserve(line.len() + 256);
    report.insert_str(0, &line);
    report
}

/// `{"op":"call","function","args"}` (finding 5201): one of the kernel's functions a host exports
/// under eess's own name, called with the arguments as the host's caller gave them (each value as
/// data; a receipt as `{"violations","evidence"}`), and its value: the line is `{"value": …}`.
///
/// - `formatViolations(violations, reason?, { cwd?, codeFrames? }?)`: colour as the run's session
///   writes it (`ansi.ts`: the environment, and whether the host's stdout is a terminal);
/// - `formatViolationsPlain(violations, reason?)`;
/// - `formatViolationsJson(violations | receipt, reason?, untested?)`: the comment suppressions are
///   the run's (the handle's session), as `commentSuppressions()` reads them;
/// - `formatViolationsGitHub(violations, severity?)`, its paths relative to `cwd`;
/// - `generateCodeFrame(source, line, { contextLines? }?)`;
/// - `parseExclusionComments(source, file, { mask }?)`: a mask the caller wrote is called back on the
///   host (`{"call":"mask","text","file"}` → `{"value"}`); with no host it is refused;
/// - `isExcludedByComment(violation, comments)`;
/// - `matchSelections(options, leftIds, rightIds)`: the pairing, each key or match the caller wrote
///   called back (`kernel/pairs.rs`, finding 5291).
///
/// A formatter's report is handed beside the line when the request asks (`"beside": true`, bug 0710);
/// `read`: the findings a formatter is handed, read already ([`plain_formatter_call`]).
///
/// Anything else, or an argument that is not the data the function reads, is refused by name.
fn call(
    request: &Map<String, Value>,
    read: Option<CollectResult>,
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
) -> Result<Called, String> {
    let function = request
        .get("function")
        .and_then(Value::as_str)
        .ok_or("a call that names no function")?;
    let none = Vec::new();
    let args = request
        .get("args")
        .and_then(Value::as_array)
        .unwrap_or(&none);
    let arg = |i: usize| arg_at(args, i);
    // The findings a formatter is handed, each member the host holds by its place (`{"$member":
    // {"held"}}`, finding 5875), as a terminal's receipt holds them.
    let list = |v: &Value| -> Result<Vec<Violation>, String> {
        let items = match v {
            Value::Object(m) if m.contains_key("violations") => &m["violations"],
            other => other,
        };
        // A list none of whose findings holds a member the host writes is read where it lies, as
        // `receipt_of` reads such a receipt (bug 0710: wrapped in a receipt first, it was copied whole
        // and read twice).
        if items
            .as_array()
            .is_some_and(|list| !list.iter().any(written_by_host))
        {
            return CollectResult::violations_of_json(items)
                .map_err(|e| format!("{function}: not a list of violations: {e}"));
        }
        let mut request = Map::new();
        request.insert("receipt".to_string(), json!({ "violations": items }));
        receipt_of(&request)
            .map(|r| r.violations)
            .map_err(|e| format!("{function}: not a list of violations: {e}"))
    };
    if let Some(given) = function
        .strip_prefix("formatViolations")
        .map(|_| read.map_or_else(|| list(arg(0)), |r| Ok(r.violations)))
        .transpose()?
    {
        let beside = request.get("beside") == Some(&Value::Bool(true));
        return formatted(function, args, &given, session, host, beside);
    }
    if function == "dispatchRule.warn" {
        return warned(&list(arg(0))?, session, host).map(Called::Line);
    }
    let value = match function {
        "generateCodeFrame" => code_frame(function, args)?,
        "parseExclusionComments" => exclusion_comments(function, args, host)?,
        "isExcludedByComment" => excluded_by_comment(function, args)?,
        "matchSelections" => pairs::called(function, args, host)
            .unwrap_or_else(|| Err(format!("not a function of the kernel's: {function}")))?,
        other => {
            return calls::called(other, args, session)
                .unwrap_or_else(|| Err(format!("not a function of the kernel's: {other}")))
                .map(Called::Line);
        }
    };
    Ok(Called::Line(json!({ "value": value })))
}

/// `dispatchRule` of a preset's `'warn'` rule, over the receipt the rule answered (finding 5956):
/// its findings written to stderr as `formatViolations` writes them, when there are any (but those
/// only the preset's end can say, [`eess_kernel::report::warned_written`]), and the places of those kept, the ones that are errors whatever the rule's severity: `{"value": {"kept":
/// [<index>…]}}`, or the `raise` of writing a member the host holds, before anything is written.
fn warned(
    given: &[Violation],
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
) -> Result<Value, String> {
    let written = eess_kernel::report::warned_written(given);
    if !written.is_empty() {
        // The report itself, not a line of it: written to stderr here.
        match formatted(
            "formatViolations",
            &[Value::Null],
            &written,
            session,
            host,
            true,
        )? {
            Called::Beside(text) => session.write_stderr(&text),
            Called::Line(raised) => return Ok(raised),
        }
    }
    let kept = eess_kernel::report::warned_kept(given);
    Ok(json!({ "value": { "kept": kept }, "writes": session.writes_in_order() }))
}

/// eess's exported formatters (`formatViolations`, `formatViolationsPlain`, `formatViolationsJson`,
/// `formatViolationsGitHub`) over `given`, each member the host holds written by the host where
/// stock's formatter reads it (finding 5875): `{"value": <text>}` (its text handed beside the line
/// when `beside`, bug 0710), or `{"raise": {"name", "message"}}` for what writing one threw, which
/// the host throws.
fn formatted(
    function: &str,
    args: &[Value],
    given: &[Violation],
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
    beside: bool,
) -> Result<Called, String> {
    use eess_kernel::format::{FormatOptions, format_violations, format_violations_plain_with};
    use eess_kernel::format_github::format_violations_github;
    use eess_kernel::format_json::{Beside, format_violations_json};
    use eess_kernel::session::Suppression;

    let arg = |i: usize| arg_at(args, i);
    let text = |i: usize| text_at(function, args, i);
    let writer = Callers::writing(host, Given::Found(given));
    let made = match function {
        "formatViolations" => {
            let options = arg(2);
            let cwd = match options.get("cwd") {
                None | Some(Value::Null) => session.cwd.clone(),
                Some(Value::String(c)) => c.clone(),
                Some(other) => {
                    return Err(format!("{function}: a cwd that is not a text: {other}"));
                }
            };
            let o = FormatOptions {
                cwd: &cwd,
                base: &session.cwd,
                code_frames: options.get("codeFrames") != Some(&Value::Bool(false)),
                color: session.color,
                writer: Some(&writer),
            };
            format_violations(given, text(1)?, &o)
        }
        "formatViolationsPlain" => format_violations_plain_with(given, text(1)?, &writer),
        "formatViolationsJson" => {
            let examined = arg(0)
                .get("evidence")
                .and_then(|e| e.get("examined"))
                .and_then(Value::as_i64);
            let untested = coverage_of(Some(arg(2)))?;
            let suppressed: Vec<Suppression> = session.comment_suppressions().to_vec();
            format_violations_json(
                given,
                text(1)?,
                examined,
                Beside {
                    untested: &untested,
                    suppressed: &suppressed,
                    notes: session.notes(),
                },
                Some(&writer),
            )
        }
        // `severity` is written as it is given (`::${severity} …`): stock reads no other.
        "formatViolationsGitHub" => {
            let severity = text(1)?.unwrap_or("error");
            format_violations_github(given, severity, &session.cwd, Some(&writer))
        }
        other => return Err(format!("not a function of the kernel's: {other}")),
    };
    if let (Some(failed), _) = writer.ended() {
        return Err(failed);
    }
    Ok(match made {
        Ok(text) if beside => Called::Beside(text),
        Ok(text) => Called::Line(json!({ "value": text })),
        Err(thrown) => {
            Called::Line(json!({ "raise": { "name": thrown.name, "message": thrown.message } }))
        }
    })
}

/// Argument `i` of a call.
fn arg_at(args: &[Value], i: usize) -> &Value {
    args.get(i).unwrap_or(&Value::Null)
}

/// Argument `i` of a call to `function`, a text or nothing.
fn text_at<'a>(function: &str, args: &'a [Value], i: usize) -> Result<Option<&'a str>, String> {
    match arg_at(args, i) {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some(s.as_str())),
        other => Err(format!("{function}: argument {i} is not a text: {other}")),
    }
}

/// `generateCodeFrame(source, line, { contextLines? }?)`.
fn code_frame(function: &str, args: &[Value]) -> Result<Value, String> {
    use eess_kernel::code_frame::generate_code_frame;
    let arg = |i: usize| arg_at(args, i);
    let source = text_at(function, args, 0)?.unwrap_or_default();
    // A whole number, as JavaScript's numbers carry one (`3` or `3.0`).
    let whole = |v: &Value, what: &str| -> Result<u64, String> {
        v.as_u64()
            .or_else(|| {
                v.as_f64()
                    .filter(|n| n.fract() == 0.0 && *n >= 0.0 && *n <= f64::from(u32::MAX))
                    .and_then(|n| format!("{n:.0}").parse().ok())
            })
            .ok_or_else(|| format!("{function}: a {what} that is not a whole number: {v}"))
    };
    let line = whole(arg(1), "line")?;
    let context = match arg(2).get("contextLines") {
        None | Some(Value::Null) => 3,
        Some(n) => whole(n, "contextLines")?,
    };
    Ok(json!(generate_code_frame(
        source,
        u32::try_from(line).map_err(|e| e.to_string())?,
        usize::try_from(context).map_err(|e| e.to_string())?
    )))
}

/// `parseExclusionComments(source, file, { mask }?)`: a mask the caller wrote is called back on the
/// host (`{"call":"mask","text","file"}` → `{"value"}`); with no host it is refused.
fn exclusion_comments(
    function: &str,
    args: &[Value],
    host: Option<&mut HostFn<'_>>,
) -> Result<Value, String> {
    let source = text_at(function, args, 0)?.unwrap_or_default();
    let file = text_at(function, args, 1)?.unwrap_or_default();
    let wants_mask = arg_at(args, 2).get("mask") == Some(&Value::Bool(true));
    let parsed = if wants_mask {
        let Some(host) = host else {
            return Err(format!(
                "{function}: a mask the caller wrote, and no host to call it on"
            ));
        };
        let host = std::cell::RefCell::new(json_host(host));
        let failed = std::cell::RefCell::new(None::<String>);
        let mask = |text: &str, file: &str| -> String {
            let said = (host.borrow_mut())(json!({ "call": "mask", "text": text, "file": file }));
            match said.map(|v| v.get("value").and_then(Value::as_str).map(str::to_string)) {
                Ok(Some(masked)) => masked,
                Ok(None) => {
                    failed.replace(Some("the mask's answer is not a text".into()));
                    text.to_string()
                }
                Err(e) => {
                    failed.replace(Some(e));
                    text.to_string()
                }
            }
        };
        let parsed = parse_exclusion_comments(source, file, Some(&mask));
        if let Some(e) = failed.into_inner() {
            return Err(format!("{function}: {e}"));
        }
        parsed
    } else {
        parse_exclusion_comments(source, file, None)
    };
    serde_json::to_value(parsed).map_err(|e| e.to_string())
}

/// `isExcludedByComment(violation, comments)`.
fn excluded_by_comment(function: &str, args: &[Value]) -> Result<Value, String> {
    use eess_kernel::exclusion_comments::{ExclusionComment, is_excluded_by_comment};
    let v: Violation = serde_json::from_value(arg_at(args, 0).clone())
        .map_err(|e| format!("{function}: not a violation: {e}"))?;
    let comments = arg_at(args, 1)
        .as_array()
        .ok_or(format!("{function}: comments that are not a list"))?
        .iter()
        .map(|c| {
            Ok(ExclusionComment {
                rule_id: c["ruleId"]
                    .as_str()
                    .ok_or("a comment with no ruleId")?
                    .into(),
                reason: c["reason"].as_str().unwrap_or_default().into(),
                file: c["file"].as_str().ok_or("a comment with no file")?.into(),
                line: c["line"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or("a comment with no line")?,
                is_block: c["isBlock"] == true,
                end_line: c["endLine"].as_u64().and_then(|n| u32::try_from(n).ok()),
            })
        })
        .collect::<Result<Vec<_>, &str>>()
        .map_err(|e| format!("{function}: {e}"))?;
    Ok(json!(is_excluded_by_comment(&v, &comments)))
}

/// `{"op":"rule","plan","context"?,"host"?}`: the kernel rule judged, each function the caller wrote
/// called back on the host (`eess-kernel-host-call`); the line is `eess-kernel-rule-said`, or, for a
/// correspondence whose plan holds its `steps` and whose request asks for its context,
/// `eess-context-said`, as every dialect's engine answers one (plan 1075). With no host, a rule that
/// needs one is refused by its reason in the line, as any other the kernel cannot judge.
fn rule(request: &Map<String, Value>, host: Option<&mut HostFn<'_>>) -> Value {
    match host {
        // The host's answers are handed over as their texts: one of findings is read straight
        // into them (finding 6184).
        Some(host) => {
            eess_kernel::host_rule::answer_read(request, &mut |call: Value| host(call.to_string()))
        }
        None => eess_kernel::host_rule::answer_read(request, &mut |_| {
            Err("a function the caller wrote, and no host to call it on".to_string())
        }),
    }
}

/// `{"op":"apply-fixes","fixes":[{"file","start","end","replacement","describe"}…],"write"}`: the
/// line is `{"applied","skipped","files","descriptions"}` (`ApplyResult`), or `{"error", "errno"?,
/// "code", "syscall", "path"?}`, the error Node's `fs` throws for the call that failed.
fn apply_fixes(request: &Map<String, Value>, cwd: &str) -> Result<Value, String> {
    let given = request
        .get("fixes")
        .and_then(Value::as_array)
        .ok_or("a request with no fixes")?;
    let fixes = given
        .iter()
        .map(run::fix_of)
        .collect::<Result<Vec<_>, String>>()?;
    let write = request.get("write").and_then(Value::as_bool) == Some(true);
    Ok(
        match eess_kernel::apply_fixes::apply_fixes_in(&fixes, write, std::path::Path::new(cwd)) {
            Ok(r) => json!({
                "applied": r.applied,
                "skipped": r.skipped,
                "files": r.files,
                "descriptions": r.descriptions,
            }),
            Err(e) => {
                let (errno, code, message) = e.node();
                let mut out = json!({ "error": message, "code": code, "syscall": e.syscall });
                if let Some(errno) = errno {
                    out["errno"] = json!(errno);
                }
                if let Some(path) = &e.path {
                    out["path"] = json!(path);
                }
                out
            }
        },
    )
}

/// A request of [`MANY_BYTES`] or more whose JSON holds a kernel terminal of plain findings, read
/// with its receipt read straight into one (finding 6184: a receipt of 100,000 findings read into
/// `Value`s first took most of a terminal's time and memory). `None`: read as any request is. A
/// finding whose members the host holds or writes as it wrote them (`$member`, `bypassFilters`,
/// [`receipt_of`]) is read as before, and so is a request nested more than [`SHALLOW`] deep, where
/// `serde_json`'s depth limit, which reading a `Value` meets and skipping a member does not, could
/// tell the two readings apart, and one whose texts carry stand-ins for lone halves of surrogate
/// pairs. What is read is the same: every member but the receipt is read as a `Value`, and the
/// receipt as [`receipt_of`] reads one that holds only plain findings.
pub(crate) fn plain_terminal(text: &str) -> Option<(Map<String, Value>, CollectResult)> {
    if text.len() < MANY_BYTES || !plainly_read(text, &[br#""op":"terminal""#]) {
        return None;
    }
    let (members, receipt) = CollectResult::in_request(text)?;
    let is = |key: &str, value: &str| members.get(key).and_then(Value::as_str) == Some(value);
    (is("dialect", "eess") && is("op", "terminal")).then_some((members, receipt))
}

/// Whether `text` may be read with its findings read straight ([`plain_terminal`],
/// [`plain_formatter_call`]): a kernel request naming each of `named` near its start, none of whose
/// findings the host holds a member of or bypasses the filters, nested no deeper than [`SHALLOW`],
/// and with no stand-in for a lone half of a surrogate pair.
fn plainly_read(text: &str, named: &[&[u8]]) -> bool {
    let head = &text.as_bytes()[..text.len().min(4096)];
    let has = |needle: &[u8]| head.windows(needle.len()).any(|w| w == needle);
    has(br#""dialect":"eess","#)
        && named.iter().all(|n| has(n))
        && !text.contains("\"$member\"")
        && !text.contains("bypassFilters")
        && !deeper_than(text, SHALLOW)
        && matches!(eess_kernel::carried::request(text), Ok(None))
}

/// A call of one of eess's exported formatters whose findings are plain, read with them read straight
/// into findings (bug 0710: read into `Value`s first, then into findings, they were most of the
/// call's time in the engine), and its other members as [`plain_terminal`] reads a terminal's: what
/// is read is the same. `None`, under [`plain_terminal`]'s guards: read as any request is.
pub(crate) fn plain_formatter_call(text: &str) -> Option<(Map<String, Value>, CollectResult)> {
    let named: [&[u8]; 2] = [br#""op":"call""#, br#""function":"formatViolations"#];
    if !plainly_read(text, &named) {
        return None;
    }
    let (members, violations) = eess_kernel::collect_result::in_formatter_call(text)?;
    let is = |key: &str, value: &str| members.get(key).and_then(Value::as_str) == Some(value);
    let formatter = members
        .get("function")
        .and_then(Value::as_str)
        .is_some_and(|f| f.starts_with("formatViolations"));
    (is("dialect", "eess") && is("op", "call") && formatter)
        .then(|| (members, CollectResult::bare(violations)))
}

/// The size of a request from which a terminal's receipt is read straight into one
/// ([`plain_terminal`]): a smaller one costs little either way.
const MANY_BYTES: usize = 64 * 1024;

/// How deep a request read by [`plain_terminal`] may nest: far below `serde_json`'s limit of 128.
const SHALLOW: usize = 64;

/// Whether `json` nests its arrays and objects more than `limit` deep (what its strings hold aside).
fn deeper_than(json: &str, limit: usize) -> bool {
    let (mut depth, mut in_string, mut escaped) = (0usize, false, false);
    for &b in json.as_bytes() {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
        } else {
            match b {
                b'"' => in_string = true,
                b'{' | b'[' => {
                    depth += 1;
                    if depth > limit {
                        return true;
                    }
                }
                b'}' | b']' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    false
}

/// Whether the request's receipt is one whose findings the host holds as plain objects and hands
/// as columns when asked (`{"columns": {"n"}, "ask": true}`, finding 6184).
fn asks_columns(request: &Map<String, Value>) -> bool {
    request
        .get("receipt")
        .is_some_and(|r| r.get("ask") == Some(&Value::Bool(true)))
}

/// The members of a finding every terminal of this kernel reads: those the filters stamp where they
/// are absent (`stamp_after`), and where it lies, for its waivers.
const READ_ALWAYS: [&str; 6] = ["ruleId", "because", "suggestion", "docs", "file", "line"];
/// What `.excluding()` tests (`Exclusion::matches`), with the `file` it tests too.
const READ_BY_EXCLUSIONS: [&str; 2] = ["element", "message"];
/// Every member a report writes: what `check` and `warn` read.
const READ_BY_REPORTS: [&str; 15] = [
    "rule",
    "ruleId",
    "element",
    "file",
    "line",
    "relatedFiles",
    "message",
    "identity",
    "measured",
    "measuredUnit",
    "because",
    "codeFrame",
    "suggestion",
    "docs",
    "severity",
];

/// The members of its findings a terminal reads (finding 6184): `violations()` the stamps, where
/// each lies, and what its exclusions test; `check` and `warn`, which report, all of them. What is
/// not read is not asked for: each finding holds it as absent, on both sides of what the answer
/// names as the receipt's own ([`stamped_from`]), so no answer changes.
fn members_read(request: &Map<String, Value>) -> Vec<&'static str> {
    match request.get("terminal").and_then(Value::as_str) {
        Some("violations") => {
            let excludes = request["rule"]["exclusions"]
                .as_array()
                .is_some_and(|x| !x.is_empty());
            let mut names = READ_ALWAYS.to_vec();
            if excludes {
                names.extend(READ_BY_EXCLUSIONS);
            }
            names
        }
        _ => READ_BY_REPORTS.to_vec(),
    }
}

/// A receipt whose findings the host holds as plain objects ([`asks_columns`]): the columns of the
/// members the terminal reads ([`members_read`]), asked of the host (`{"call": "columns", "names"}`,
/// answered `{"columns": {…}}`, read as [`CollectResult::of_json`] reads a receipt's columns), and
/// the request's evidence. The columns' texts lie in the host's answer, `answered`.
fn asked_receipt<'t>(
    request: &Map<String, Value>,
    answered: &'t str,
) -> Result<(CollectResult, Columns<'t>), String> {
    let (columns, evidence) = asked_columns(request, answered)?;
    let violations = columns.violations();
    Ok((
        CollectResult {
            violations,
            evidence,
        },
        columns,
    ))
}

/// The host's answer to the terminal's ask for its receipt's columns ([`asked_receipt`]).
fn columns_asked(
    request: &Map<String, Value>,
    host: Option<&mut HostFn<'_>>,
) -> Result<String, String> {
    request["receipt"]["columns"]["n"]
        .as_u64()
        .ok_or("a receipt whose columns are asked, and no count of its findings")?;
    let host = host.ok_or("a receipt whose columns are asked, and no host to ask")?;
    host(json!({ "call": "columns", "names": members_read(request) }).to_string())
}

/// [`asked_receipt`]'s columns, read where they lie in the host's answer, and evidence; the
/// findings not made of them.
fn asked_columns<'t>(
    request: &Map<String, Value>,
    answered: &'t str,
) -> Result<(Columns<'t>, Option<eess_kernel::collect_result::Evidence>), String> {
    let given = &request["receipt"];
    let n = given["columns"]["n"]
        .as_u64()
        .ok_or("a receipt whose columns are asked, and no count of its findings")?;
    let columns = eess_kernel::collect_result::columns_answered(answered)?;
    let count = columns.len();
    if u64::try_from(count).ok() != Some(n) {
        return Err(format!(
            "the host answered columns of {count} findings for a receipt of {n}"
        ));
    }
    let evidence = match given.get("evidence") {
        None | Some(Value::Null) => None,
        Some(e) => Some(
            serde_json::from_value(e.clone())
                .map_err(|e| format!("a receipt that is not one: {e}"))?,
        ),
    };
    Ok((columns, evidence))
}

/// The findings a terminal was handed, as it keeps them to name the kept ones among: a copy of the
/// receipt's, or the columns the host handed (finding 6184: a copy of 100,000 findings was most of
/// a terminal's memory).
enum Handed<'t> {
    Found(Vec<Violation>),
    Rows(Box<Columns<'t>>),
}

impl Handed<'_> {
    fn given(&self) -> Given<'_> {
        match self {
            Handed::Found(found) => Given::Found(found),
            Handed::Rows(columns) => Given::Rows(columns),
        }
    }
}

/// [`Handed`], borrowed: each finding read where it lies, or made from its columns' row.
#[derive(Clone, Copy)]
enum Given<'g> {
    Found(&'g [Violation]),
    Rows(&'g Columns<'g>),
}

impl Given<'_> {
    fn len(&self) -> usize {
        match self {
            Given::Found(found) => found.len(),
            Given::Rows(columns) => columns.len(),
        }
    }
    /// Whether `v` is the `k`-th finding, stamped at most ([`stamped_from`]).
    fn is(&self, k: usize, v: &Violation) -> bool {
        match self {
            Given::Found(found) => found.get(k).is_some_and(|g| stamped_from(g, v)),
            Given::Rows(columns) => columns.stamped_into(k, v),
        }
    }
    /// The `k`-th finding's `ruleId`, `because`, `suggestion` and `docs`.
    fn stamps(&self, k: usize) -> [Option<&str>; 4] {
        match self {
            Given::Found(found) => found.get(k).map_or([None; 4], |g| {
                [
                    g.rule_id.as_deref(),
                    g.because.as_deref(),
                    g.suggestion.as_deref(),
                    g.docs.as_deref(),
                ]
            }),
            Given::Rows(columns) => columns.stamps(k),
        }
    }
}

/// Whether a finding is read as the host wrote it: it bypasses the filters, or one of the members a
/// report reads is a member the host holds (`{"$member"}`, finding 5863).
fn written_by_host(v: &Value) -> bool {
    v["bypassFilters"] == true
        || ["element", "file", "line", "message"]
            .iter()
            .any(|k| v.get(*k).is_some_and(|m| m.get("$member").is_some()))
}

/// The receipt a request hands over. A finding about what a predicate could not judge
/// (`bypassFilters`) may carry its cause's members as the caller wrote them (findings 5711, 5735):
/// a member that is not text (a line, for `line`) is read as a template literal writes it, which
/// is all the kernel's filters read of it, and kept as the host's object holds it
/// ([`eess_kernel::violation::Written`]), which is what a report writes of it. Any finding may
/// carry a member the host holds (`{"$member"}`, a hand-written condition's, finding 5863), which
/// the host writes where the filters and the report read it.
fn receipt_of(request: &Map<String, Value>) -> Result<CollectResult, String> {
    let given = request.get("receipt").ok_or("a request with no receipt")?;
    let rewritten = written_by_host;
    // A receipt none of whose findings is read as written is read where it lies, not copied first:
    // a rule of many findings hands a receipt of tens of megabytes (finding 6184).
    if !given
        .get("violations")
        .and_then(Value::as_array)
        .is_some_and(|list| list.iter().any(rewritten))
    {
        return CollectResult::of_json(given)
            .map_err(|e| format!("a receipt that is not one: {e}"));
    }
    let mut given = given.clone();
    let mut written = Vec::new();
    let found = given
        .get_mut("violations")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten();
    for (i, v) in found.enumerate() {
        if !rewritten(v) {
            continue;
        }
        let Some(o) = v.as_object_mut() else { continue };
        let mut members = Vec::new();
        for key in ["element", "file", "line", "message"] {
            let member = match o.get(key) {
                Some(Value::String(_)) if key != "line" => continue,
                Some(l)
                    if key == "line" && l.as_u64().is_some_and(|n| n <= u64::from(u32::MAX)) =>
                {
                    continue;
                }
                given => written_member(key, given)?,
            };
            let text = member.text.clone().unwrap_or_default();
            o.insert(
                key.to_string(),
                if key == "line" {
                    Value::from(0)
                } else {
                    Value::String(text)
                },
            );
            members.push((key, member));
        }
        if !members.is_empty() {
            written.push((i, eess_kernel::violation::Written { members }));
        }
    }
    let mut receipt: CollectResult =
        serde_json::from_value(given).map_err(|e| format!("a receipt that is not one: {e}"))?;
    for (i, w) in written {
        if let Some(v) = receipt.violations.get_mut(i) {
            v.written = Some(std::sync::Arc::new(w));
        }
    }
    Ok(receipt)
}

/// A member of a finding the host wrote as another kind than the finding holds it as: `undefined`
/// (left out of the JSON), `null`, a boolean, a number, or text where a line is; or one the host
/// holds (`{"$member": {"held"}}`, findings 5737 and 5758: an object, a function, a symbol, a
/// bigint), which it writes each time a report reads it ([`Callers`]).
fn written_member(
    key: &str,
    given: Option<&Value>,
) -> Result<eess_kernel::violation::WrittenMember, String> {
    if let Some(m) = given.and_then(|g| g.get("$member")) {
        let held = m["held"]
            .as_u64()
            .ok_or_else(|| format!("a finding whose `{key}` the host holds, by no place: {m}"))?;
        // A held `file`'s lookup that throws (finding 5850): `{"lookup": {"threw": {name, message}}}`.
        let lookup = m
            .get("lookup")
            .and_then(|l| l.get("threw"))
            .map(|t| Thrown {
                name: t["name"].as_str().unwrap_or("Error").to_string(),
                message: t["message"].as_str().unwrap_or("").to_string(),
            });
        // Where no source-text registry exists, the scan reads it from the disk (finding 5864):
        // `{"lookup": {"disk": true}}`.
        let disk = m.get("lookup").and_then(|l| l.get("disk")) == Some(&Value::Bool(true));
        // Under a registry that cannot be read (finding 5874): `{"lookup": {"unreadable": {"before",
        // "after", "remedy"}}}`, the cause around the file's text, which the host writes there.
        let refused = m.get("lookup").and_then(|l| l.get("unreadable")).map(|u| {
            eess_kernel::violation::Unreadable {
                before: u["before"].as_str().unwrap_or_default().to_string(),
                after: u["after"].as_str().unwrap_or_default().to_string(),
                remedy: u["remedy"].as_str().unwrap_or_default().to_string(),
            }
        });
        return Ok(eess_kernel::violation::WrittenMember {
            text: Ok(String::new()),
            json: Ok(None),
            held: Some(held),
            lookup,
            disk,
            // A `file` that is falsy (`0n`): `{"falsy": true}` (finding 5874).
            falsy: m["falsy"] == true,
            refused,
        });
    }
    let (text, json) = match given {
        None => ("undefined".to_string(), None),
        Some(Value::Null) => ("null".to_string(), Some(Value::Null)),
        Some(Value::Bool(b)) => (b.to_string(), given.cloned()),
        Some(Value::Number(n)) => (
            n.as_f64()
                .map_or_else(|| n.to_string(), eess_kernel::js::number),
            given.cloned(),
        ),
        Some(Value::String(t)) => (t.clone(), given.cloned()),
        Some(other) => {
            return Err(format!(
                "a finding whose `{key}` is {other}, which the host did not write as stock's readers write it (finding 5737)"
            ));
        }
    };
    Ok(eess_kernel::violation::WrittenMember {
        text: Ok(text),
        json: Ok(json),
        held: None,
        lookup: None,
        disk: false,
        falsy: false,
        refused: None,
    })
}

fn format_of(request: &Map<String, Value>) -> Result<OutputFormat, String> {
    // As stock's report reads the option: `auto` is the terminal report (finding 5967).
    match request.get("format").and_then(Value::as_str) {
        None => Ok(OutputFormat::Terminal),
        Some(text) => {
            OutputFormat::of_option(text).ok_or_else(|| format!("not a format: {text:?}"))
        }
    }
}

fn text(request: &Map<String, Value>, key: &str) -> Option<String> {
    request.get(key).and_then(Value::as_str).map(str::to_string)
}

/// What a rule says about its filters (`ExecuteRuleContext`): `{"id"?, "reason"?, "suggestion"?,
/// "docs"?, "describe"?, "exclusions": [{"text"} | {"regex", "flags"}…], "silent": [<index>…], "unstated":
/// [<index>…], "expectEmpty"?: true}` (the entries in `silent()` with a reason, and with none; and whether the rule
/// says it looks at nothing, which is said of an entry that matches none); what they find is said in the run's `words`. Its `"waiverFiles"?` are the source's ([`waiver_files`]).
fn context_of(rule: &Value, words: &Words) -> Result<RuleContext, String> {
    let rule = rule.as_object().ok_or("a terminal with no rule")?;
    let mut exclusions = Vec::new();
    for x in rule
        .get("exclusions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        exclusions.push(match (x.get("text"), x.get("regex")) {
            (Some(Value::String(t)), _) => Exclusion::Text(t.clone()),
            (_, Some(Value::String(source))) => {
                Exclusion::pattern(source, x.get("flags").and_then(Value::as_str).unwrap_or(""))
                    .map_err(|e| format!("excluding(): {e}"))?
            }
            _ => {
                return Err(format!(
                    "an exclusion that is neither text nor a pattern: {x}"
                ));
            }
        });
    }
    let places = |of: &str| {
        let listed = rule.get(of).and_then(Value::as_array);
        let listed = listed.into_iter().flatten().filter_map(Value::as_u64);
        listed.filter_map(|i| usize::try_from(i).ok()).collect()
    };
    Ok(RuleContext {
        words: words.clone(),
        reason: text(rule, "reason"),
        describe: text(rule, "describe"),
        id: text(rule, "id"),
        because: None,
        suggestion: text(rule, "suggestion"),
        docs: text(rule, "docs"),
        exclusions,
        expect_all_excluded: rule.get("expectAllExcluded") == Some(&Value::Bool(true)),
        expect_empty: rule.get("expectEmpty") == Some(&Value::Bool(true)),
        silent: places("silent"),
        unstated: places("unstated"),
    })
}

/// The waivers of a file the host's source-text registry claims come from what the host hands
/// over (`sources`: `{"<file>": {"text"} | {"cause", "remedy"}}`, ADR-024); every other file's from
/// the disk, as the kernel reads one.
/// A `file` that is no text (`undefined`, `null`, a number), looked up under a registry of this
/// kernel's shape: what `isAbsolute` throws for it (`"notAPath"`, Node's, which the host read) is
/// thrown before anything, as stock's scan looks it up first (finding 5850). `None` otherwise.
fn not_a_path(request: &Map<String, Value>) -> Result<Option<Value>, String> {
    let (Some(slot), Some(threw)) = (request.get("registry"), request.get("notAPath")) else {
        return Ok(None);
    };
    Ok(matches!(
        decided::slot_of(slot)?,
        eess_kernel::source_roots::Slot::Registry(_)
    )
    .then(|| json!({ "raise": threw })))
}

/// The files the findings name, none of them one the host holds: each once, in the order first named.
fn files_named(given: &[Violation]) -> Vec<&str> {
    let mut files: Vec<&str> = Vec::new();
    for v in given {
        let held = v
            .written
            .as_ref()
            .is_some_and(|w| w.member("file").is_some());
        if !held && !files.contains(&v.file.as_str()) {
            files.push(&v.file);
        }
    }
    files
}

/// What a terminal's scan of the waivers reads.
struct Sources {
    /// The claimed files' texts or refusals: from the realm's registry the request carries
    /// ([`claimed_sources`]), or as an older host handed them (`"sources"`).
    given: Map<String, Value>,
    /// The files the engine that judged the rule says hold a waiver of it ([`waiver_files`]).
    files: Option<Vec<String>>,
    /// Those of them in which the rule may have examined a subject ([`Sight`]).
    examined: Option<Arc<BTreeSet<String>>>,
}

impl Sources {
    /// Those of a terminal's `request` whose findings name the files `found`: the texts of these, and
    /// of the files that hold a waiver of the rule.
    fn of(
        request: &Map<String, Value>,
        found: Vec<&str>,
        host: Option<&mut HostFn<'_>>,
    ) -> Result<Self, String> {
        let held = waiver_files(request.get("rule").unwrap_or(&Value::Null))?;
        let examined = held.as_ref().map(|held| {
            let looked_in = held.iter().filter(|(_, examined)| *examined);
            Arc::new(looked_in.map(|(file, _)| file.clone()).collect())
        });
        let files: Option<Vec<String>> =
            held.map(|held| held.into_iter().map(|(file, _)| file).collect());
        let mut asked = found;
        for file in files.iter().flatten() {
            if !asked.contains(&file.as_str()) {
                asked.push(file);
            }
        }
        let given = match request.get("registry") {
            Some(slot) => claimed_sources(slot, asked, host)?,
            None => request
                .get("sources")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        };
        Ok(Self {
            given,
            files,
            examined,
        })
    }

    /// `evidence` with the files the rule may have examined a subject in, which the request says beside it.
    fn evidenced(&self, evidence: Option<Evidence>) -> Option<Evidence> {
        evidence.map(|evidence| Evidence {
            files: self.examined.clone(),
            ..evidence
        })
    }

    /// The source of waivers these are, every other file read from the disk in `folder`.
    fn waivers(&self, folder: &str) -> GivenWaivers<'_> {
        GivenWaivers {
            given: &self.given,
            disk: DiskWaivers::in_folder(folder),
            files: self.files.as_deref(),
        }
    }
}

/// The files of the receipt the realm's source-text registry claims (ADR-024; `"registry"`, the
/// realm's registry as the host read it, `decided::slot_of`), each with its registered text or why
/// it cannot be read, as [`GivenWaivers`] reads them: every other file's waivers are the disk's. A
/// `file` the host holds is looked up where the scan reads it ([`held_lookups`]). Where the host
/// keeps the texts (`{"claimed": [root…]}`), those the lookups need are asked for at once:
/// `{"call": "sourceTexts", "wanted": [[root, key]…]}` → `{"texts": [<text> | null…]}`.
fn claimed_sources(
    slot: &Value,
    files: Vec<&str>,
    host: Option<&mut HostFn<'_>>,
) -> Result<Map<String, Value>, String> {
    use eess_kernel::source_roots::{Lookup, SourceText};
    let registry = SourceText {
        slot: decided::slot_of(slot)?,
    };
    // Which texts the lookups read, then each read once: by the registry's own where it holds them.
    let mut wanted: Vec<(String, String)> = Vec::new();
    let held_texts = slot.get("claimed").is_some();
    if held_texts {
        for file in &files {
            registry.lookup_with(file, &mut |root, key| {
                let pair = (root.to_string(), key.to_string());
                if !wanted.contains(&pair) {
                    wanted.push(pair);
                }
                None
            });
        }
    }
    let texts: Vec<Option<String>> = if wanted.is_empty() {
        Vec::new()
    } else {
        let host = host.ok_or("a registry whose texts the host keeps, and no host to ask")?;
        let said = json_host(host)(json!({ "call": "sourceTexts", "wanted": wanted }))?;
        said["texts"]
            .as_array()
            .ok_or("the host's answer has no texts")?
            .iter()
            .map(|t| t.as_str().map(str::to_string))
            .collect()
    };
    let mut out = Map::new();
    for file in files {
        let found = if held_texts {
            registry.lookup_with(file, &mut |root, key| {
                let at = wanted.iter().position(|(r, k)| r == root && k == key)?;
                texts.get(at).cloned().flatten()
            })
        } else {
            registry.lookup(file)
        };
        match found {
            Lookup::Disk => {}
            Lookup::Text(text) => {
                out.insert(file.to_string(), json!({ "text": text }));
            }
            Lookup::Finding { cause, remedy } => {
                out.insert(
                    file.to_string(),
                    json!({ "cause": cause, "remedy": remedy }),
                );
            }
        }
    }
    Ok(out)
}

/// A relative path no file has (it holds a NUL): the registry's lookup of it reads no root, so
/// under a registry that cannot be read it is the refusal every file gets, around this text.
const PROBE: &str = "\u{0}eess-native: no file";

/// The request with each `file` the host holds looked up as `sourceLookup()(file)` looks it up
/// (findings 5850, 5864, 5874), under the realm's registry (`"registry"`): no registry, the disk;
/// one that cannot be read, its refusal around the file's text, which the host writes; else what
/// `isAbsolute(file)` throws for the caller's value, which the host read (`"isAbsolute"`). `None`
/// when no `file` is held.
fn held_lookups(request: &Map<String, Value>) -> Result<Option<Map<String, Value>>, String> {
    use eess_kernel::source_roots::{Lookup, Slot, SourceText};
    let held = |v: &Value| v["file"]["$member"].get("isAbsolute").is_some();
    if !request
        .get("receipt")
        .and_then(|r| r.get("violations"))
        .and_then(Value::as_array)
        .is_some_and(|l| l.iter().any(held))
    {
        return Ok(None);
    }
    let registry = SourceText {
        slot: decided::slot_of(request.get("registry").unwrap_or(&Value::Null))?,
    };
    let lookup = match (&registry.slot, registry.lookup(PROBE)) {
        (Slot::Unreadable(_), Lookup::Finding { cause, remedy }) => {
            let (before, after) = cause.split_once(PROBE).unwrap_or((cause.as_str(), ""));
            Some(json!({ "unreadable": { "before": before, "after": after, "remedy": remedy } }))
        }
        (Slot::Registry(_), _) => None,
        _ => Some(json!({ "disk": true })),
    };
    let mut out = request.clone();
    let found = out
        .get_mut("receipt")
        .and_then(|r| r.get_mut("violations"))
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten();
    for v in found {
        let Some(m) = v["file"].get_mut("$member").and_then(Value::as_object_mut) else {
            continue;
        };
        let Some(threw) = m.remove("isAbsolute") else {
            continue;
        };
        m.insert(
            "lookup".to_string(),
            lookup.clone().unwrap_or_else(|| json!({ "threw": threw })),
        );
    }
    Ok(Some(out))
}

struct GivenWaivers<'a> {
    given: &'a Map<String, Value>,
    disk: DiskWaivers<'static>,
    files: Option<&'a [String]>,
}

/// The files of the rule's project that hold a waiver of it (`"waiverFiles"`), as the engine that
/// judged it says them ([`RuleContext::said_with`]); `None` where it says none, as for a receipt that
/// the host's own code made. With each, whether the rule may have examined a subject there: an entry
/// that is no path but `{"file", "examined": false}` says that it did not.
fn waiver_files(rule: &Value) -> Result<Option<Vec<(String, bool)>>, String> {
    let Some(files) = rule.get("waiverFiles") else {
        return Ok(None);
    };
    let refused = || format!("a rule whose waiver files are no list of paths: {files}");
    let one = |entry: &Value| match entry {
        Value::String(file) => Some((file.clone(), true)),
        Value::Object(o) if o.get("examined") == Some(&Value::Bool(false)) => {
            text(o, "file").map(|file| (file, false))
        }
        _ => None,
    };
    let listed = files.as_array().ok_or_else(refused)?;
    let read: Option<Vec<_>> = listed.iter().map(one).collect();
    read.map(Some).ok_or_else(refused)
}

impl WaiverSource for GivenWaivers<'_> {
    fn waivers(&mut self, file: &str) -> Waivers {
        match self.given.get(file) {
            Some(Value::Object(claimed)) => match claimed.get("text").and_then(Value::as_str) {
                Some(text) => Waivers::Read(Arc::new(parse_exclusion_comments(text, file, None))),
                None => Waivers::Refused {
                    cause: text(claimed, "cause").unwrap_or_default(),
                    remedy: text(claimed, "remedy").unwrap_or_default(),
                },
            },
            _ => self.disk.waivers(file),
        }
    }

    fn read_files(&mut self) -> ReadFiles {
        match self.files {
            Some(files) => ReadFiles::Named(files.to_vec()),
            None => ReadFiles::NamesNone(NamesNone::HandedNoProject),
        }
    }
}

/// The check options a caller wrote, called back on the host (finding 5252). The first failure (no
/// host, a filter that threw, an answer that is not one) is kept, every later call answers what it
/// was given, and the terminal is refused by it after the filters ran.
struct Callers<'g, H: FnMut(Value) -> Result<Value, String>> {
    host: Option<std::cell::RefCell<H>>,
    given: Given<'g>,
    failed: std::cell::RefCell<Option<String>>,
    /// The writes the run made before a report that reads a member the host holds, and how many of
    /// each stream's (stderr, stdout) the host has made already, before it wrote one (finding 5759).
    before: std::cell::RefCell<Vec<(&'static str, String)>>,
    sent: std::cell::Cell<(usize, usize)>,
    /// The rule's `describe()` is the host's to call where the filters read it (`{"describe":
    /// {"ask": true}}`, finding 6202).
    describes: bool,
}

impl<H: FnMut(Value) -> Result<Value, String>> Callers<'_, H> {
    fn call(&self, name: &str, list: &[Violation], receipt: bool) -> (Vec<Violation>, bool) {
        let unchanged = || (list.to_vec(), false);
        if self.failed.borrow().is_some() {
            return unchanged();
        }
        let said = match &self.host {
            None => Err(format!(
                "a check option's `{name}` the caller wrote, and no host to call it on"
            )),
            // What the terminal wrote before it, made first (finding 5850).
            Some(host) => (host.borrow_mut())(json!({
                "call": name, "violations": refs(self.given, list), "receipt": receipt,
                "before": self.unsent(),
            }))
            .and_then(|said| kept_of(&said, list).map_err(|e| format!("`{name}`: {e}"))),
        };
        said.unwrap_or_else(|e| {
            self.failed.replace(Some(e));
            unchanged()
        })
    }
}

impl<'g, 'h> Callers<'g, Box<dyn FnMut(Value) -> Result<Value, String> + 'h>> {
    /// The host's callbacks for a terminal over the receipt `given`: the check options the caller
    /// wrote, and the members of its findings the host holds.
    fn writing(host: Option<&'h mut HostFn<'_>>, given: Given<'g>) -> Self {
        Callers {
            host: host.map(|h| {
                let called: Box<dyn FnMut(Value) -> Result<Value, String> + 'h> =
                    Box::new(json_host(h));
                std::cell::RefCell::new(called)
            }),
            given,
            failed: std::cell::RefCell::new(None),
            before: std::cell::RefCell::new(Vec::new()),
            sent: std::cell::Cell::new((0, 0)),
            describes: false,
        }
    }

    /// [`Callers::writing`] for a terminal over `request`, which says whether the host describes
    /// the rule.
    fn of_terminal(
        request: &Map<String, Value>,
        host: Option<&'h mut HostFn<'_>>,
        given: Given<'g>,
    ) -> Self {
        let mut callers = Self::writing(host, given);
        callers.describes = request["rule"]["describe"]["ask"] == true;
        callers
    }
}

impl<H: FnMut(Value) -> Result<Value, String>> Callers<'_, H> {
    /// The host's answer for one member it holds, written as `member` asks (finding 5758), or what
    /// JavaScript threw writing it. A host that cannot answer fails the terminal, as a filter does.
    fn written(&self, member: &Value) -> Result<Value, Thrown> {
        let failed = self.failed.borrow().clone();
        let said = match (&self.host, failed) {
            (_, Some(failed)) => Err(failed),
            (None, None) => {
                Err("a finding's member the host holds, and no host to write it".into())
            }
            (Some(host), None) => (host.borrow_mut())(
                json!({ "call": "write", "members": [member], "before": self.unsent() }),
            )
            .and_then(|said| {
                said["values"]
                    .get(0)
                    .cloned()
                    .ok_or_else(|| format!("a member's write with no value: {said}"))
            }),
        };
        match said {
            Ok(value) => match value.get("threw") {
                Some(t) => Err(Thrown {
                    name: t["name"].as_str().unwrap_or("Error").to_string(),
                    message: t["message"].as_str().unwrap_or("").to_string(),
                }),
                None => Ok(value),
            },
            Err(e) => Err(self.fail(e)),
        }
    }

    /// The writes made before the report that the host has not made yet; from now, made.
    fn unsent(&self) -> Vec<(&'static str, String)> {
        let (unsent, all) = unmade(&self.before.borrow(), self.sent.get());
        self.sent.set(all);
        unsent
    }

    /// The host's failure, if any, and how many writes of each stream it already made.
    fn ended(self) -> (Option<String>, (usize, usize)) {
        (self.failed.into_inner(), self.sent.get())
    }

    /// Keeps the first failure; a report reading on is thrown this meanwhile.
    fn fail(&self, why: String) -> Thrown {
        self.failed.borrow_mut().get_or_insert_with(|| why.clone());
        Thrown {
            name: "Error".into(),
            message: why,
        }
    }
}

impl<H: FnMut(Value) -> Result<Value, String>> Callers<'_, H> {
    /// The host's `describe()` of the rule, called now ([`MemberWriter::describe`]).
    fn described(&self) -> Result<Option<String>, Thrown> {
        let failed = self.failed.borrow().clone();
        let said = match (&self.host, failed) {
            (_, Some(failed)) => Err(failed),
            (None, None) => Err("a rule the host describes, and no host to ask".into()),
            (Some(host), None) => {
                (host.borrow_mut())(json!({ "call": "describe", "before": self.unsent() }))
            }
        };
        match said {
            // What `describeRule()` threw: the host throws its own error again where it ends.
            Ok(said) => match said.get("threw") {
                Some(t) => Err(Thrown {
                    name: "Error".to_string(),
                    message: t.as_str().unwrap_or_default().to_string(),
                }),
                None => Ok(said["value"].as_str().map(str::to_string)),
            },
            Err(e) => Err(self.fail(e)),
        }
    }
}

impl<H: FnMut(Value) -> Result<Value, String>> MemberWriter for Callers<'_, H> {
    fn text(&self, held: u64, how: Writing) -> Result<String, Thrown> {
        let value = self.written(&json!({ "held": held, "as": how.name() }))?;
        match value["text"].as_str() {
            Some(text) => Ok(text.to_string()),
            None => Err(self.fail(format!("a member's write with no text: {value}"))),
        }
    }

    fn json(&self, held: u64, key: &str) -> Result<Option<Value>, Thrown> {
        let value = self.written(&json!({ "held": held, "as": "json", "key": key }))?;
        match (value.get("json"), value["omitted"] == true) {
            (Some(json), _) => Ok(Some(json.clone())),
            (None, true) => Ok(None),
            (None, false) => Err(self.fail(format!("a member's write with no JSON: {value}"))),
        }
    }

    fn before(&self, writes: &[(&'static str, &str)]) {
        *self.before.borrow_mut() = writes.iter().map(|(s, t)| (*s, (*t).to_string())).collect();
    }

    fn describe(&self, before: &[(&'static str, &str)]) -> Option<Result<Option<String>, Thrown>> {
        if !self.describes {
            return None;
        }
        self.before(before);
        Some(self.described())
    }

    fn read(&self, held: u64) -> Result<Option<String>, Thrown> {
        let value = self.written(&json!({ "held": held, "as": "read" }))?;
        Ok(value["read"].as_str().map(str::to_string))
    }

    fn within(&self, held: u64, from: u32, to: u32) -> Result<bool, Thrown> {
        let value =
            self.written(&json!({ "held": held, "as": "within", "from": from, "to": to }))?;
        match value["within"].as_bool() {
            Some(within) => Ok(within),
            None => Err(self.fail(format!("a line's comparison with no answer: {value}"))),
        }
    }

    fn keep(&self, held: u64, kept: u64) -> Result<(), Thrown> {
        self.written(&json!({ "held": held, "as": "keep", "kept": kept }))
            .map(|_| ())
    }

    fn kept_text(&self, kept: u64, how: Writing) -> Result<String, Thrown> {
        let value = self.written(&json!({ "kept": kept, "as": how.name() }))?;
        match value["text"].as_str() {
            Some(text) => Ok(text.to_string()),
            None => Err(self.fail(format!("a kept file's write with no text: {value}"))),
        }
    }

    fn kept_json(&self, kept: u64, key: &str) -> Result<Option<Value>, Thrown> {
        let value = self.written(&json!({ "kept": kept, "as": "json", "key": key }))?;
        match (value.get("json"), value["omitted"] == true) {
            (Some(json), _) => Ok(Some(json.clone())),
            (None, true) => Ok(None),
            (None, false) => Err(self.fail(format!("a kept file's write with no JSON: {value}"))),
        }
    }
}

/// A caller's filter's answer: `{"kept": [<index> | {"violation"}…], "same"}`, or `{"threw"}`.
fn kept_of(said: &Value, list: &[Violation]) -> Result<(Vec<Violation>, bool), String> {
    if let Some(threw) = said.get("threw") {
        return Err(format!("the caller's filter threw: {threw}"));
    }
    let kept = said["kept"]
        .as_array()
        .ok_or("an answer with no kept list")?
        .iter()
        .map(|k| match k {
            Value::Number(n) => n
                .as_u64()
                .and_then(|i| list.get(usize::try_from(i).ok()?))
                .cloned()
                .ok_or_else(|| format!("no finding at {n}")),
            other => eess_kernel::violation::from_host(&other["violation"], None),
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok((kept, said["same"] == true))
}

/// `TerminalBuilder.violations()`, `.check(options)` or `.warn(options)` over an evidenced receipt.
/// `read`: the request's receipt, read already ([`plain_terminal`]).
fn terminal(
    request: &Map<String, Value>,
    read: Option<CollectResult>,
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
) -> Result<(Value, Option<(usize, usize)>), String> {
    if let Some(raised) = not_a_path(request)? {
        return Ok((raised, None));
    }
    let looked = held_lookups(request)?;
    let request = looked.as_ref().unwrap_or(request);
    let mut host = host;
    if read.is_none() && asks_columns(request) && by_rows(request) {
        return terminal_rows(request, session, host);
    }
    // The findings as they were handed, which the answer names the kept ones among: the columns the
    // host handed, or a copy of the receipt's findings.
    // The host's answer of the columns asked for, where their texts lie.
    let answered: String;
    let (receipt, given) = match read {
        Some(receipt) => {
            let given = Handed::Found(receipt.violations.clone());
            (receipt, given)
        }
        None if asks_columns(request) => {
            answered = columns_asked(request, host.as_deref_mut())?;
            let (receipt, columns) = asked_receipt(request, &answered)?;
            (receipt, Handed::Rows(Box::new(columns)))
        }
        None => {
            let receipt = receipt_of(request)?;
            let given = Handed::Found(receipt.violations.clone());
            (receipt, given)
        }
    };
    let given = given.given();
    let ctx = context_of(request.get("rule").unwrap_or(&Value::Null), &session.words)?;
    let found = files_named(&receipt.violations);
    let sources = Sources::of(request, found, host.as_deref_mut())?;
    let mut waivers = sources.waivers(&session.cwd);
    let receipt = CollectResult {
        evidence: sources.evidenced(receipt.evidence),
        ..receipt
    };
    let format = format_of(request)?;
    let by_caller = |key: &str| request.get(key).is_some_and(|v| v["caller"] == true);
    let (baseline, diff) = known_filters(request)?;
    let callers = Callers::of_terminal(request, host, given);
    let filter_new = |list: &[Violation], receipt: bool| callers.call("filterNew", list, receipt);
    let filter_to_changed =
        |list: &[Violation], receipt: bool| callers.call("filterToChanged", list, receipt);
    let options = CheckOptions {
        baseline: match &baseline {
            Some(b) => Some(KnownFilter::Baseline(b)),
            None if by_caller("baseline") => Some(KnownFilter::Caller(&filter_new)),
            None => None,
        },
        diff: match &diff {
            Some(d) => Some(ChangedFilter::Diff(d)),
            None if by_caller("diff") => Some(ChangedFilter::Caller(&filter_to_changed)),
            None => None,
        },
        format,
        writer: Some(&callers),
    };
    let ended = match request.get("terminal").and_then(Value::as_str) {
        Some("violations") => {
            if options.baseline.is_some() || options.diff.is_some() {
                return Err("`violations()` takes no check options".to_string());
            }
            let evidence = receipt.evidence;
            let sight = Sight::of(evidence.as_ref());
            let filtered = eess_kernel::filters::apply_filters_with(
                session,
                receipt.violations,
                &ctx,
                &mut waivers,
                (eess_kernel::filters::Flavor::KERNEL, &sight),
                Some(&callers),
            );
            Ok(CollectResult {
                violations: filtered.kept,
                evidence,
            })
        }
        Some("check") => execute_check(session, receipt, &ctx, &mut waivers, &options)
            .map(|()| CollectResult::default()),
        Some("warn") => execute_warn_receipt(session, receipt, &ctx, &mut waivers, &options)
            .map(|()| CollectResult::default()),
        other => return Err(format!("not a terminal: {other:?}")),
    };
    // Which throw a check made: `reportViolations`' own, for an emitter's finding, or the
    // terminal's, after its report. The host throws it where its JavaScript would.
    let from = match &ended {
        Err(error)
            if error
                .violations
                .iter()
                .any(|v| v.bypass_filters && is_emitter_finding(v)) =>
        {
            "report"
        }
        _ => "terminal",
    };
    let (mut line, made) = ended_line(session, given, ended, callers.ended())?;
    let check = request.get("terminal").and_then(Value::as_str) == Some("check");
    if let (true, Some(threw)) = (check, line["threw"].as_object_mut()) {
        threw.insert("from".to_string(), json!(from));
    }
    Ok((line, Some(made)))
}

/// The request's check options `baseline` and `diff` that eess made, as the host handed them; one
/// the caller wrote (`{"caller": true}`) is called back, and is none of these.
fn known_filters(
    request: &Map<String, Value>,
) -> Result<(Option<Baseline>, Option<DiffFilter>), String> {
    let by_caller = |key: &str| request.get(key).is_some_and(|v| v["caller"] == true);
    let baseline = match request.get("baseline") {
        None | Some(Value::Null) => None,
        Some(_) if by_caller("baseline") => None,
        Some(given) => Some(Baseline::from_host(given)?),
    };
    let diff = match request.get("diff") {
        None | Some(Value::Null) => None,
        Some(_) if by_caller("diff") => None,
        Some(given) => Some(DiffFilter::from_host(given)?),
    };
    Ok((baseline, diff))
}

/// `finishPreset(receipt, { report, expectEmpty, format, reason })`. The report mode is read by the
/// host (`readReportMode`), which refuses a mode that is not one before anything is judged.
fn preset(
    request: &Map<String, Value>,
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
) -> Result<Value, String> {
    let report = match request.get("report").and_then(Value::as_str) {
        None | Some("throw") => ReportMode::Throw,
        Some("return") => ReportMode::Return,
        Some("warn") => ReportMode::Warn,
        Some(other) => return Err(format!("not a report mode: {other:?}")),
    };
    let reason = text(request, "reason");
    let options = PresetReportOptions {
        report,
        expect_empty: request.get("expectEmpty").and_then(Value::as_bool) == Some(true),
        format: format_of(request)?,
        reason: reason.as_deref(),
    };
    reported(request, session, host, |s, receipt, writer| {
        finish_preset_with(s, receipt, &options, Some(writer))
    })
}

/// `reportViolations(receipt, { format, reason })`.
fn report(
    request: &Map<String, Value>,
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
) -> Result<Value, String> {
    let reason = text(request, "reason");
    let format = format_of(request)?;
    reported(request, session, host, |s, receipt, writer| {
        report_violations_with(s, receipt, format, reason.as_deref(), Some(writer))
    })
}

/// The request's receipt reported by `report`, each member of it the host holds written by the
/// host where the report reads it (finding 5758): the answer line.
fn reported(
    request: &Map<String, Value>,
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
    report: impl FnOnce(
        &mut Session,
        CollectResult,
        &dyn MemberWriter,
    ) -> Result<CollectResult, RuleError>,
) -> Result<Value, String> {
    let receipt = receipt_of(request)?;
    let given = receipt.violations.clone();
    let writer = Callers::writing(host, Given::Found(&given));
    let ended = report(session, receipt, &writer);
    let (mut line, made) = ended_line(session, Given::Found(&given), ended, writer.ended())?;
    line["writes"] = json!(unmade(&session.writes_in_order(), made).0);
    Ok(line)
}

/// Edge coverage as a host hands it over: `[{"rule", "subjects", "edges", "reason"}…]`.
fn coverage_of(given: Option<&Value>) -> Result<Vec<EdgeCoverage>, String> {
    let Some(given) = given.filter(|g| !g.is_null()) else {
        return Ok(Vec::new());
    };
    given
        .as_array()
        .ok_or("edge coverage that is not a list")?
        .iter()
        .map(|c| {
            Ok(EdgeCoverage {
                rule: c["rule"]
                    .as_str()
                    .ok_or("edge coverage with no rule")?
                    .to_string(),
                subjects: c["subjects"]
                    .as_u64()
                    .ok_or("edge coverage with no subjects")?,
                edges: c["edges"].as_u64().ok_or("edge coverage with no edges")?,
                reason: match c["reason"].as_str() {
                    None | Some("no-edges") => UntestedReason::NoEdges,
                    Some("all-filtered") => UntestedReason::AllFiltered,
                    Some("none-matched") => UntestedReason::NoneMatched,
                    Some(other) => return Err(format!("not a reason: {other:?}")),
                },
            })
        })
        .collect()
}

fn reason_name(reason: UntestedReason) -> &'static str {
    match reason {
        UntestedReason::NoEdges => "no-edges",
        UntestedReason::AllFiltered => "all-filtered",
        UntestedReason::NoneMatched => "none-matched",
    }
}

/// The run's state. `{"read": true}` answers it; `{"reset": "comment-suppression" |
/// "diff-disclosure"}` forgets one part; `{"record": [{"ruleId", "file"}…], "diffNoticed"?}` takes
/// in what a dialect's terminal did apart (eess-ts's, judged on its own handle); `{"coverage":
/// [{"rule", "subjects", "edges", "reason"}…]}` is `recordEdgeCoverage` for each;
/// `{"active": {"suppressed", "changedFiles"?, "baseBranch"?}}` is `activeNotice(…)` and
/// `{"suppression": {…}}` is `suppressionNotice(…)`, either answered as `notice`. Each answers the
/// state as it then stands, with the comment-suppression and edge-coverage notices. A `file` the
/// host keeps among the run's suppressions is written in the notice by `host` (finding 5887); what
/// writing it threw is answered as `raise`, which the host throws.
fn run_state(
    request: &Map<String, Value>,
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
) -> Result<Value, String> {
    let mut notice = None;
    if let Some(what) = request.get("reset") {
        match what.as_str() {
            Some("comment-suppression") => session.reset_comment_suppression(),
            Some("diff-disclosure") => session.set_diff_noticed(false),
            Some("edge-coverage") => session.reset_edge_coverage(),
            _ => return Err(format!("not a part of the run's state: {what}")),
        }
    }
    if let Some(recorded) = request.get("record") {
        for s in recorded.as_array().ok_or("a record that is not a list")? {
            // An entry of `.excluding()` a rule of the run used (ADR-028 clause 7), beside what comments waived.
            if let Some(entry) = s.get("excluded") {
                let used = s["ruleId"].as_str().zip(entry.as_str());
                let (rule_id, entry) =
                    used.ok_or_else(|| format!("an exclusion in use that is none: {s}"))?;
                session.exclusion_used(rule_id, entry);
                continue;
            }
            let (Some(rule_id), Some(file)) = (s["ruleId"].as_str(), s["file"].as_str()) else {
                return Err(format!("a suppression that is not one: {s}"));
            };
            // What opened the waiver's comment, where it was not `//` (plan 0686, task 43).
            let comment = match s.get("comment") {
                None => eess_kernel::exclusion_comments::SLASHES,
                Some(comment) => comment
                    .as_str()
                    .and_then(eess_kernel::words::comment_of)
                    .ok_or_else(|| format!("a suppression whose comment is none: {s}"))?,
            };
            let line = s.get("line").map(|line| {
                let line = line.as_u64().and_then(|line| u32::try_from(line).ok());
                line.ok_or_else(|| format!("a suppression whose line is none: {s}"))
            });
            let line = line.transpose()?.unwrap_or_default();
            session.record_comment_suppression_in(rule_id, file, (comment, line));
            // The waivers that made it, where the terminal said them (ADR-028): `[[<id>, <line>]…]`.
            if let Some(waivers) = s.get("waivers") {
                let read: Option<Vec<(String, u32)>> = serde_json::from_value(waivers.clone()).ok();
                session.spent_by(
                    read.ok_or_else(|| format!("a suppression whose waivers are none: {s}"))?,
                );
            }
        }
    }
    for c in coverage_of(request.get("coverage"))? {
        session.record_edge_coverage(&c.rule, c.subjects, c.edges, c.reason);
    }
    if request.get("diffNoticed").and_then(Value::as_bool) == Some(true) {
        session.set_diff_noticed(true);
    }
    if let Some((suppressed, changed, base)) = request.get("active").and_then(suppressed_of) {
        notice = session.active_notice(suppressed, changed, base);
    }
    if let Some((suppressed, changed, base)) = request.get("suppression").and_then(suppressed_of) {
        notice = eess_kernel::session::suppression_notice(suppressed, changed, base);
    }
    let suppressions: Vec<Value> = session
        .comment_suppressions()
        .iter()
        .map(|s| json!(s))
        .collect();
    let untested: Vec<Value> = session
        .untested_rules()
        .iter()
        .map(|c| json!({ "rule": c.rule, "subjects": c.subjects, "edges": c.edges, "reason": reason_name(c.reason) }))
        .collect();
    let (comment_notice, raise) = match host {
        None => (session.comment_suppression_notice(), None),
        Some(host) => {
            let writer = Callers::writing(Some(host), Given::Found(&[]));
            let made = session.comment_suppression_notice_with(Some(&writer));
            if let (Some(failed), _) = writer.ended() {
                return Err(failed);
            }
            match made {
                Ok(notice) => (notice, None),
                Err(thrown) => (
                    None,
                    Some(json!({ "name": thrown.name, "message": thrown.message })),
                ),
            }
        }
    };
    let mut said = json!({
        "suppressions": suppressions,
        "diffNoticed": session.diff_noticed(),
        "written": session.violations_written,
        "untested": untested,
        "commentNotice": comment_notice,
        "coverageNotice": session.edge_coverage_notice(),
        "notice": notice,
    });
    if let (Some(raise), Value::Object(o)) = (raise, &mut said) {
        o.insert("raise".to_string(), raise);
    }
    Ok(said)
}

/// `{"suppressed", "changedFiles"?, "baseBranch"?}`, as `activeNotice` and `suppressionNotice`
/// take it: how many findings diff-aware mode removed, how many files changed (`-1` when git could
/// not say) and the base. `None` when it removed none: a host writes each count as a whole number.
fn suppressed_of(given: &Value) -> Option<(usize, Option<i64>, Option<&str>)> {
    let suppressed = given["suppressed"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .filter(|n| *n > 0)?;
    Some((
        suppressed,
        given["changedFiles"].as_i64(),
        given["baseBranch"].as_str(),
    ))
}

/// What a terminal did, as the answer line says it ([`said`]), or the host's failure; what writing a
/// report's member threw ends it there (finding 5759): what was written before, and the error the
/// host throws after it writes them (`raise`).
fn ended_line(
    session: &mut Session,
    given: Given<'_>,
    ended: Result<CollectResult, RuleError>,
    (failed, made): (Option<String>, (usize, usize)),
) -> Result<(Value, (usize, usize)), String> {
    if let Some(failed) = failed {
        return Err(failed);
    }
    let raised = session.take_raised();
    let line = match &raised {
        Some(t) => json!({
            "writes": [], "result": null, "threw": null,
            "raise": { "name": t.name, "message": t.message },
        }),
        None => said(given, ended),
    };
    // Its writes are the session's but those the host made already, before it wrote a member
    // (finding 5759), which are not made again: written into the line where it is answered.
    Ok((line, made))
}

/// `writes` (`(stream, text)`, in order) but the first `made` of each stream (stderr, stdout), which
/// the host made already; and how many of each stream `writes` holds.
fn unmade<T: Clone>(
    writes: &[(&'static str, T)],
    made: (usize, usize),
) -> (Vec<(&'static str, T)>, (usize, usize)) {
    let mut left = not_made(made);
    let unmade = writes
        .iter()
        .filter(|(stream, _)| left(stream))
        .cloned()
        .collect();
    let of = |s: &str| writes.iter().filter(|(stream, _)| *stream == s).count();
    (unmade, (of("stderr"), of("stdout")))
}

/// Whether each write, asked in order by its stream, is past the first `made` of its stream (stderr,
/// stdout), which the host made already.
fn not_made(made: (usize, usize)) -> impl FnMut(&str) -> bool {
    let mut seen = (0, 0);
    move |stream| {
        let (n, of) = if stream == "stderr" {
            (&mut seen.0, made.0)
        } else {
            (&mut seen.1, made.1)
        };
        *n += 1;
        *n > of
    }
}

/// What a terminal did, as the answer line says it, its writes not yet in it.
fn said(given: Given<'_>, ended: Result<CollectResult, RuleError>) -> Value {
    let (result, threw) = match ended {
        Ok(result) => (
            json!({ "violations": refs(given, &result.violations), "evidence": result.evidence }),
            Value::Null,
        ),
        Err(error) => (
            Value::Null,
            json!({ "violations": refs(given, &error.violations), "reason": error.reason, "evidence": error.evidence }),
        ),
    };
    json!({ "writes": [], "result": result, "threw": threw })
}

/// Each violation of `out` as the receipt's own (`{"at", "set"?}`) or as one the kernel made. The
/// kernel's filters keep the receipt's violations in order and only append, so each is matched to
/// the next one of the receipt it equals but for the fields a filter stamps where they were absent.
/// A run of the receipt's own, one after another and stamped alike, is one (`{"at", "to", "set"?}`,
/// `at` to the one before `to`: finding 6184, where an object a finding took most of an answer).
fn refs(given: Given<'_>, out: &[Violation]) -> Vec<Value> {
    let mut next = 0;
    let mut refs: Vec<Value> = Vec::new();
    // The open run: its first place, the place after its last, and what was stamped on each.
    let mut run: Option<(usize, usize, Map<String, Value>)> = None;
    let close = |run: Option<(usize, usize, Map<String, Value>)>, refs: &mut Vec<Value>| {
        if let Some((at, to, set)) = run {
            refs.push(run_ref(at, to, set));
        }
    };
    for v in out {
        match (next..given.len()).find(|&k| given.is(k, v)) {
            Some(k) => {
                next = k + 1;
                let mut set = Map::new();
                let [rule_id, because, suggestion, docs] = given.stamps(k);
                for (key, was, is) in [
                    ("ruleId", rule_id, &v.rule_id),
                    ("because", because, &v.because),
                    ("suggestion", suggestion, &v.suggestion),
                    ("docs", docs, &v.docs),
                ] {
                    if let (None, Some(is)) = (was, is) {
                        set.insert(key.to_string(), json!(is));
                    }
                }
                run = match run {
                    Some((at, to, same)) if to == k && same == set => Some((at, to + 1, same)),
                    other => {
                        close(other, &mut refs);
                        Some((k, k + 1, set))
                    }
                };
            }
            // One the kernel made: its object, its keys in its constructor's order (finding 4357);
            // a `file` the host holds named by its place (a refusal's, finding 5874).
            None => {
                close(run.take(), &mut refs);
                refs.push(made_ref(v));
            }
        }
    }
    close(run, &mut refs);
    refs
}

/// A run of the receipt's own findings, `at` to the one before `to`, as an answer names it
/// (`{"at", "to"?, "set"?}`), with what the filters stamped on each.
fn run_ref(at: usize, to: usize, set: Map<String, Value>) -> Value {
    let mut r = Map::new();
    r.insert("at".to_string(), json!(at));
    if to > at + 1 {
        r.insert("to".to_string(), json!(to));
    }
    if !set.is_empty() {
        r.insert("set".to_string(), Value::Object(set));
    }
    Value::Object(r)
}

/// A finding the kernel made, as an answer names it: its object, its keys in its constructor's
/// order (finding 4357); a `file` the host holds named by its place (a refusal's, finding 5874).
fn made_ref(v: &Violation) -> Value {
    let mut made = eess_kernel::violation::host_answer(v);
    if let (Some(at), Some(o)) = (v.held("file"), made.as_object_mut()) {
        o.insert("file".to_string(), json!({ "$member": { "held": at } }));
    }
    json!({ "violation": made })
}

/// The rows of a terminal over a receipt's columns as the answer names them ([`refs`]): each run of
/// the receipt's own, one after another and stamped alike, as one, and each the kernel made as its
/// object. A given finding left by the filters is stamped where it has none of the rule's stamps.
fn row_refs(columns: &Columns, stamps: &Stamps, rows: &[Row]) -> Vec<Value> {
    const KEYS: [&str; 4] = ["ruleId", "because", "suggestion", "docs"];
    let rule = [
        &stamps.rule_id,
        &stamps.because,
        &stamps.suggestion,
        &stamps.docs,
    ];
    let mut refs = Vec::new();
    // The open run: its first place, the place after its last, and which stamps each took.
    let mut run: Option<(usize, usize, [bool; 4])> = None;
    let close = |run: Option<(usize, usize, [bool; 4])>, refs: &mut Vec<Value>| {
        if let Some((at, to, set)) = run {
            let mut stamped = Map::new();
            for (i, key) in KEYS.iter().enumerate() {
                if let (true, Some(value)) = (set[i], rule[i]) {
                    stamped.insert((*key).to_string(), json!(value));
                }
            }
            refs.push(run_ref(at, to, stamped));
        }
    };
    for row in rows {
        match row {
            Row::Given(k) => {
                let own = columns.stamps(*k);
                let set: [bool; 4] = std::array::from_fn(|i| own[i].is_none() && rule[i].is_some());
                run = match run {
                    Some((at, to, same)) if to == *k && same == set => Some((at, to + 1, same)),
                    other => {
                        close(other, &mut refs);
                        Some((*k, *k + 1, set))
                    }
                };
            }
            Row::Made(v) => {
                close(run.take(), &mut refs);
                refs.push(made_ref(v));
            }
        }
    }
    close(run, &mut refs);
    refs
}

/// Whether a terminal over a receipt's columns is judged on them where they lie (finding 6184):
/// `violations()`, and `check()` with the terminal format and no baseline or diff. Every other
/// terminal is judged over the findings made of them.
fn by_rows(request: &Map<String, Value>) -> bool {
    let none = |key: &str| request.get(key).is_none_or(Value::is_null);
    // A check option the caller wrote is called back over the findings made.
    let not_callers = |key: &str| request.get(key).is_none_or(|v| v["caller"] != true);
    // A format that is no format is refused where the findings are made, in its place.
    let format = format_of(request).is_ok();
    format
        && match request.get("terminal").and_then(Value::as_str) {
            Some("violations") => none("baseline") && none("diff"),
            Some("check" | "warn") => not_callers("baseline") && not_callers("diff"),
            _ => false,
        }
}

/// `violations()`, `check()` or `warn()` over a receipt whose findings the host handed as columns,
/// judged on the columns ([`eess_kernel::rows`]): the answer line [`terminal`] gives over the
/// findings made of them.
fn terminal_rows(
    request: &Map<String, Value>,
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
) -> Result<(Value, Option<(usize, usize)>), String> {
    let mut host = host;
    let answered = columns_asked(request, host.as_deref_mut())?;
    let (columns, evidence) = asked_columns(request, &answered)?;
    let ctx = context_of(request.get("rule").unwrap_or(&Value::Null), &session.words)?;
    let sources = Sources::of(request, columns.files(), host.as_deref_mut())?;
    let mut waivers = sources.waivers(&session.cwd);
    let evidence = sources.evidenced(evidence);
    // As over the findings made: the format, then eess's own check options, read in that order.
    let format = format_of(request)?;
    let (baseline, diff) = known_filters(request)?;
    let callers = Callers::of_terminal(request, host, Given::Rows(&columns));
    let options = RowsOptions {
        baseline: baseline.as_ref(),
        diff: diff.as_ref(),
        format,
        writer: Some(&callers),
    };
    let stamps = Stamps::of(&ctx);
    let terminal = request.get("terminal").and_then(Value::as_str);
    let ended = match terminal {
        Some("check") => {
            execute_check_rows(session, &columns, evidence, &ctx, &mut waivers, &options)
        }
        Some("warn") => {
            let evidence = evidence.as_ref();
            execute_warn_rows(session, &columns, evidence, &ctx, &mut waivers, &options)
        }
        _ => {
            let ruled = (&ctx, &Sight::of(evidence.as_ref()));
            let filtered =
                apply_filters_rows(session, &columns, ruled, &mut waivers, Some(&callers));
            let kept = row_refs(&columns, &stamps, &filtered.kept);
            let result = json!({ "violations": kept, "evidence": evidence });
            return rows_line(session, callers, &result, &Value::Null);
        }
    };
    let (result, threw) = match ended {
        Ok(()) => (json!({ "violations": [], "evidence": null }), Value::Null),
        Err(thrown) => {
            let mut threw = json!({
                "violations": row_refs(&columns, &stamps, &thrown.violations),
                "reason": thrown.reason,
                "evidence": thrown.evidence,
            });
            if terminal == Some("check") {
                threw["from"] = json!(if thrown.by_report {
                    "report"
                } else {
                    "terminal"
                });
            }
            (Value::Null, threw)
        }
    };
    rows_line(session, callers, &result, &threw)
}

/// A terminal over columns' answer line ([`terminal_rows`]), its writes not yet in it: what it
/// returned or threw, or what writing a member the host holds threw; or how the host failed.
fn rows_line<H: FnMut(Value) -> Result<Value, String>>(
    session: &mut Session,
    callers: Callers<'_, H>,
    result: &Value,
    threw: &Value,
) -> Result<(Value, Option<(usize, usize)>), String> {
    let (failed, made) = callers.ended();
    if let Some(failed) = failed {
        return Err(failed);
    }
    let line = match session.take_raised() {
        Some(t) => json!({
            "writes": [], "result": null, "threw": null,
            "raise": { "name": t.name, "message": t.message },
        }),
        None => json!({ "writes": [], "result": result, "threw": threw }),
    };
    Ok((line, Some(made)))
}

/// `is` is `was` with, at most, the fields the kernel stamps where they were absent.
fn stamped_from(was: &Violation, is: &Violation) -> bool {
    // Compared field by field, not on a copy of `is` (finding 6184): every field is named, so a
    // field added to `Violation` is a compile error here until it is compared.
    let Violation {
        rule,
        rule_id,
        element,
        file,
        line,
        related_files,
        message,
        identity,
        measured,
        measured_unit,
        because,
        code_frame,
        suggestion,
        docs,
        severity,
        bypass_filters,
        to_line,
        // The keys a stamp adds are how the object is written, not what the finding says.
        keys: _,
        written,
        fix,
    } = is;
    // A field the kernel stamps where it was absent.
    let stamped =
        |before: &Option<String>, after: &Option<String>| before.is_none() || before == after;
    *rule == was.rule
        && stamped(&was.rule_id, rule_id)
        && *element == was.element
        && *file == was.file
        && *line == was.line
        && *related_files == was.related_files
        && *message == was.message
        && *identity == was.identity
        && *measured == was.measured
        && *measured_unit == was.measured_unit
        && stamped(&was.because, because)
        && *code_frame == was.code_frame
        && stamped(&was.suggestion, suggestion)
        && stamped(&was.docs, docs)
        && *severity == was.severity
        && *bypass_filters == was.bypass_filters
        && *to_line == was.to_line
        && *written == was.written
        && *fix == was.fix
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `violations()` says over the members `more` of a terminal's request, `columns` the host's answer where it is
    /// asked for the receipt's.
    fn violations_of(more: Value, columns: &Value) -> Value {
        let mut request = json!({ "version": "eess-plan/1", "dialect": "eess", "op": "terminal", "terminal": "violations" });
        for (key, value) in more.as_object().into_iter().flatten() {
            request[key] = value.clone();
        }
        let mut host = |_: String| Ok(json!({ "columns": columns }).to_string());
        let said = crate::Engine::new().judge_with(&request.to_string(), &mut host);
        let said: Value = serde_json::from_str(&said).unwrap();
        serde_json::from_str(said["stdout"].as_str().unwrap_or("null")).unwrap()
    }

    /// A waiver of a finding whose file is a relative path is read from the request's `cwd`, wherever the
    /// process stands: from its own folder, a rule would be waived by a file of the same name there. So
    /// where the findings come as they are, and where they are asked for as columns.
    #[test]
    fn a_waiver_is_read_from_the_folder_the_request_names() {
        let base = std::env::temp_dir().join(format!("eess-seam-waiver-{}", std::process::id()));
        for (folder, text) in [
            ("bare", "# A\n"),
            ("waived", "<!-- eess-exclude r: why -->\n# A\n"),
        ] {
            std::fs::create_dir_all(base.join(folder)).unwrap();
            std::fs::write(base.join(folder).join("a.md"), text).unwrap();
        }
        let evidence = json!({ "examined": 1 });
        let finding =
            json!({ "rule": "r", "element": "e", "file": "a.md", "line": 2, "message": "m" });
        let columns = json!({ "n": 1, "rule": ["r"], "element": ["e"], "file": ["a.md"], "line": [2], "message": ["m"] });
        for receipt in [
            json!({ "violations": [finding], "evidence": evidence }),
            json!({ "columns": { "n": 1 }, "ask": true, "evidence": evidence }),
        ] {
            for (folder, kept) in [("bare", 1), ("waived", 0)] {
                let rule = json!({ "id": "r" });
                let said = violations_of(
                    json!({ "cwd": base.join(folder), "rule": rule, "receipt": receipt }),
                    &columns,
                );
                let left = said["result"]["violations"].as_array().map(Vec::len);
                assert_eq!(left, Some(kept), "{folder}, {receipt}: {said}");
            }
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// ADR-028 clause 2: the engine that judged a rule says which files hold a waiver of it (`"waiverFiles"`), and the
    /// terminal, which has the receipt and no project, finds each there that waives nothing: where the rule found nothing,
    /// beside its findings as they come and as columns, and in a registered text, which it asks for as a finding's. A rule
    /// whose every finding was excluded says none; one that names no file is read as before; what is no list is refused.
    #[test]
    fn a_terminal_reads_the_files_the_rule_says_hold_its_waivers() {
        let base =
            std::env::temp_dir().join(format!("eess-seam-waiver-files-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(base.join("a.md"), "# A\n").unwrap();
        std::fs::write(
            base.join("b.md"),
            "<!-- eess-exclude r: left over -->\n# B\n",
        )
        .unwrap();
        let evidence = json!({ "examined": 2 });
        let finding =
            json!({ "rule": "r", "element": "e", "file": "a.md", "line": 2, "message": "m" });
        let columns = json!({ "n": 1, "rule": ["r"], "element": ["e"], "file": ["a.md"], "line": [2], "message": ["m"] });
        let texts =
            json!({ "roots": [["/__t__", [["c.md", "\n<!-- eess-exclude r: left over -->\n"]]]] });
        let ended = |receipt: &Value, rule: &Value| {
            violations_of(
                json!({ "cwd": base, "rule": rule, "receipt": receipt, "registry": texts }),
                &columns,
            )
        };
        let stale = |said: &Value| -> Vec<String> {
            let made = said["result"]["violations"].as_array();
            let made = made.unwrap_or_else(|| panic!("{said}")).iter();
            made.map(|r| &r["violation"])
                .filter(|v| {
                    v["message"]
                        .as_str()
                        .is_some_and(|m| m.starts_with("This waiver waives nothing"))
                })
                .map(|v| format!("{}:{}", v["file"].as_str().unwrap_or(""), v["line"]))
                .collect()
        };
        let named = json!({ "id": "r", "waiverFiles": ["b.md", "/__t__/c.md"] });
        for receipt in [
            json!({ "violations": [], "evidence": evidence }),
            json!({ "violations": [finding], "evidence": evidence }),
            json!({ "columns": { "n": 1 }, "ask": true, "evidence": evidence }),
        ] {
            assert_eq!(
                stale(&ended(&receipt, &named)),
                ["b.md:1", "/__t__/c.md:2"],
                "{receipt}"
            );
            assert!(
                stale(&ended(&receipt, &json!({ "id": "r" }))).is_empty(),
                "{receipt}"
            );
            let refused = ended(&receipt, &json!({ "id": "r", "waiverFiles": "b.md" }));
            assert_ne!(refused["judged"], true, "{refused}");
        }
        let excluding =
            json!({ "id": "r", "exclusions": [{ "text": "e" }], "waiverFiles": ["b.md"] });
        let columned = json!({ "columns": { "n": 1 }, "ask": true, "evidence": evidence });
        assert!(stale(&ended(&columned, &excluding)).is_empty());
        // Clause 7: `check` and `warn` see the rule alone, which speaks of the files not said to hold no subject of it.
        let one_looked_at = json!({ "id": "r", "waiverFiles": ["b.md", { "file": "/__t__/c.md", "examined": false }] });
        let places = ["b.md:1", "/__t__/c.md:2"];
        for receipt in [
            json!({ "violations": [], "evidence": evidence }),
            json!({ "violations": [finding], "evidence": evidence }),
            columned,
        ] {
            let ruled = |rule: &Value, terminal: &str| {
                let asked = json!({ "cwd": base, "rule": rule, "receipt": receipt, "registry": texts, "terminal": terminal });
                violations_of(asked, &columns).to_string()
            };
            assert_eq!(stale(&ended(&receipt, &one_looked_at)), places, "{receipt}");
            for terminal in ["check", "warn"] {
                for (rule, every) in [(&named, true), (&one_looked_at, false)] {
                    let said = ruled(rule, terminal);
                    assert!(said.contains("b.md:1"), "{terminal} {said}");
                    assert_eq!(said.contains("c.md:2"), every, "{terminal} {said}");
                }
            }
        }
        for no_file in [
            json!([{ "examined": false }]),
            json!([7]),
            json!([{ "file": "b.md", "examined": "no" }]),
        ] {
            let refused = ended(
                &json!({ "violations": [], "evidence": evidence }),
                &json!({ "id": "r", "waiverFiles": no_file }),
            );
            assert_ne!(refused["judged"], true, "{refused}");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// ADR-028 clause 6 of a receipt handed as columns, as of one handed as findings: an entry of `.excluding()` that matches
    /// none is a finding, beside one that stays and where the rule found nothing; one another entry took the finding of is
    /// not, nor is one in `silent()` with its reason; and beside a list that takes every finding undeclared, that is said alone.
    #[test]
    fn an_exclusion_that_matches_nothing_is_a_finding_of_a_receipt_in_columns_too() {
        let evidence = json!({ "examined": 2 });
        let finding = |element: &str| json!({ "rule": "r", "element": element, "file": "a.md", "line": 2, "message": "m" });
        let two = json!([finding("one"), finding("two")]);
        let columns = json!({ "n": 2, "rule": ["r", "r"], "element": ["one", "two"], "file": ["a.md", "a.md"], "line": [2, 2], "message": ["m", "m"] });
        let made = |receipt: &Value, rule: Value| -> Vec<String> {
            let asked = json!({ "cwd": "/", "rule": rule, "receipt": receipt });
            let said = violations_of(asked, &columns);
            let left = said["result"]["violations"].as_array();
            let left = left.unwrap_or_else(|| panic!("{said}")).iter();
            left.filter_map(|v| v["violation"]["element"].as_str().map(str::to_owned))
                .collect()
        };
        for receipt in [
            json!({ "violations": two, "evidence": evidence }),
            json!({ "columns": { "n": 2 }, "ask": true, "evidence": evidence }),
        ] {
            let list = json!([{ "text": "one" }, { "regex": "^on", "flags": "" }, { "text": "gone" }, { "text": "far" }]);
            let rule = json!({ "id": "r", "exclusions": list, "silent": [3] });
            assert_eq!(made(&receipt, rule), ["'gone'"], "{receipt}");
            let list = json!([{ "regex": ".", "flags": "" }, { "text": "gone" }]);
            let all = json!({ "id": "r", "exclusions": list });
            assert_eq!(made(&receipt, all.clone()), ["r"], "{receipt}");
            let mut declared = all;
            declared["expectAllExcluded"] = json!(true);
            assert_eq!(made(&receipt, declared), ["'gone'"], "{receipt}");
        }
        let nothing = json!({ "violations": [], "evidence": evidence });
        let rule = json!({ "id": "r", "exclusions": [{ "text": "gone" }] });
        assert_eq!(made(&nothing, rule.clone()), ["'gone'"]);
        // In `silent()` with no reason (`unstated`) it declares nothing, and is told that.
        let told = |rule: &Value, what: &str| {
            let asked = json!({ "cwd": "/", "rule": rule, "receipt": nothing });
            violations_of(asked, &columns).to_string().contains(what)
        };
        let mut unstated = rule.clone();
        unstated["unstated"] = json!([0]);
        assert!(told(&unstated, "states no reason") && !told(&rule, "states no reason"));
        // Of a rule that says it looks at nothing, that is what is said.
        let mut empty = rule.clone();
        empty["expectEmpty"] = json!(true);
        assert!(told(&empty, "it looks at nothing") && !told(&rule, "it looks at nothing"));
    }

    /// A request of [`MANY_BYTES`] or more naming the kernel's terminal near its start, whose
    /// findings are plain, is read straight ([`plain_terminal`]); a small one, one whose findings
    /// a host holds members of or that bypass the filters, one nested deeper than [`SHALLOW`],
    /// another dialect's or another operation's, or one whose texts carry stand-ins, is not.
    #[test]
    fn only_a_large_terminal_of_plain_findings_is_read_straight() {
        let request = |findings: usize, finding: &str, extra: &str| {
            let list = vec![finding; findings].join(",");
            format!(
                r#"{{"version":"eess-plan/1","dialect":"eess","op":"terminal","cwd":"/",{extra}"terminal":"violations","receipt":{{"violations":[{list}],"evidence":{{"examined":1}}}}}}"#
            )
        };
        let plain = r#"{"rule":"r","element":"e","file":"","line":0,"message":"m"}"#;
        let read = request(2000, plain, "");
        assert!(read.len() >= MANY_BYTES);
        let (members, receipt) = plain_terminal(&read).unwrap();
        assert!(!members.contains_key("receipt"));
        assert_eq!(receipt.violations.len(), 2000);
        let deep = format!(
            r#""deep":{}0{},"#,
            "[".repeat(SHALLOW + 1),
            "]".repeat(SHALLOW + 1)
        );
        for (not, why) in [
            (request(10, plain, ""), "small"),
            (
                request(2000, r#"{"rule":"r","element":{"$member":{"held":0}}}"#, ""),
                "a held member",
            ),
            (
                request(2000, r#"{"rule":"r","bypassFilters":true}"#, ""),
                "bypasses the filters",
            ),
            (request(2000, plain, &deep), "deep"),
            (
                read.replace(r#""dialect":"eess","#, r#""dialect":"eess-ts","#),
                "another dialect",
            ),
            (
                read.replace(r#""op":"terminal""#, r#""op":"report""#),
                "another operation",
            ),
            (request(2000, plain, r#""lone":"\ud800","#), "a stand-in"),
        ] {
            assert!(plain_terminal(&not).is_none(), "read straight: {why}");
        }
        assert!(!deeper_than(r#"{"a":"[[[[[[","b":[[1]]}"#, 3));
        assert!(deeper_than(r#"{"a":"\"","b":[[[1]]]}"#, 3));
    }
}
