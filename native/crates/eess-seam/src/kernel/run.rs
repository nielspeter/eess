//! The end of a run (finding 5956, D2): what a command line, or `checkAll`, does with the receipts
//! its rules answered is the kernel's (`eess_kernel::cli`); the host loads the rule files, runs
//! each rule and writes the bytes this answers. `{"op":"run","run": <who>, …}`:
//!
//! - `"eess-ts"`, eess-ts's `check` command (`runCheckInner`): `{"ruleFiles": [{"file", "threw":
//!   <thrown>, "leaked"} | {"file", "builders": [{"receipt"} | {"threw": <thrown>}…]}…], "format",
//!   "started", "filters": {"baseline", "changed"}, "baseline"?, "diff"?}`, each rule file as the
//!   command found it (loading it threw, and whether it printed findings while it loaded; or each
//!   builder's receipt, or what running it threw: [`rule_files`]). Every builder's receipt gated
//!   and the rule file located on a finding about the rule itself, deduped, filtered, reported
//!   once, and the summary line said: `{"writes", "count", "written"}`, `count` what `runCheck`
//!   returns (the errors left).
//! - `"eess"`, the `eess check` command of eess's Python packages (plan 0686, task 57): as
//!   `"eess-ts"`, its summary said as `eess`, what it finds said in the words of the request's `host`,
//!   and each declaration a builder carries beside its receipt (`"declared"`) that the project's
//!   configuration contradicts said beside the summary.
//! - `"checkAll"`: `{"receipt", "format"?, "baseline"?, "diff"?, "aggregating"}`, the merged receipt
//!   of `checkAll(rules, options)`: gated, deduped, filtered and reported as `checkAll` reports it:
//!   `{"writes", "threw": {"violations": [<ref>…]} | null, "written"}`, the errors it throws.
//! - `"eess-mermaid"`, eess-mermaid's `check` command (`runCheck`), which reports each rule as it
//!   goes: `{"begin": true}` starts a run on the handle; `{"file", "finding"}` reports a rule file's
//!   own finding and `{"file", "receipt"}` one rule's receipt (gated, located, reported), each as it
//!   comes; `{"finish": {"files", "started"}}` says what was checked: `{"writes", "count"}`.
//!
//! - `"eess-ts-baseline"`, `"eess-ts-fix"`, `"eess-ts-doctor"`, `"eess-ts-explain"` and
//!   `"eess-mermaid-explain"`: the other commands' ends (finding 5988), each below; a rule file's
//!   throw is handed as what it threw, and the findings made of it are eess-ts's.
//!
//! `format` is the format the command line resolved (`auto` read with `detectFormat()` by the
//! host's command line, so here as `terminal`), or `checkAll`'s option as stock's report reads it.
//! `started` is the run's start, milliseconds since the epoch: the summary line says how long it
//! took. A `baseline` or `diff` is handed as a terminal's check option is (`{"caller": true}`: a
//! filter the host calls back; a `diff` the caller wrote names its `size` and `baseBranch` too, as
//! its notice reads them). A finding's member the host holds is written as a terminal's is.
use eess_kernel::baseline::Baseline;
use eess_kernel::cli::{Ending, RuleFile, RunChanged, RunFilters, Summary, collect, finish_run};
use eess_kernel::diff_aware::DiffFilter;
use eess_kernel::report::OutputFormat;
use eess_kernel::{CollectResult, Session, Violation};
use serde_json::{Map, Value, json};

use super::{Callers, Given, HostFn, format_of, receipt_of, refs, unmade};

/// One request of a run: its answer line.
pub(super) fn run(
    request: &Map<String, Value>,
    session: &mut Session,
    reporting: &mut Option<eess_kernel::cli::Reporting>,
    host: Option<&mut HostFn<'_>>,
) -> Result<Value, String> {
    match request.get("run").and_then(Value::as_str) {
        Some("eess-ts") => command(request, session, host),
        #[cfg(feature = "py")]
        Some("eess") => eess(request, session, host),
        #[cfg(feature = "ts")]
        Some("eess-ts-baseline") => baseline(request, session),
        #[cfg(feature = "ts")]
        Some("eess-ts-fix") => fix(request, session),
        #[cfg(feature = "ts")]
        Some("eess-ts-doctor") => doctor(request, session),
        #[cfg(feature = "ts")]
        Some("eess-ts-explain") => explain(request, session),
        #[cfg(feature = "mermaid")]
        Some("eess-mermaid-explain") => mermaid_explain(request, session),
        Some("checkAll") => check_all(request, session, host),
        Some("eess-mermaid") => reported(reporting, request, session, host),
        other => Err(format!("not a run: {other:?}")),
    }
}

/// A list of findings the host made, as a receipt with no evidence.
fn findings(given: &Value) -> Result<Vec<Violation>, String> {
    receipt(&json!({ "violations": given, "evidence": null })).map(|r| r.violations)
}

/// A receipt as a terminal's request carries it, each member the host holds by its place.
fn receipt(given: &Value) -> Result<CollectResult, String> {
    let mut request = Map::new();
    request.insert("receipt".to_string(), given.clone());
    receipt_of(&request)
}

/// The milliseconds since `started` (the host's `Date.now()` when the run began, a whole number).
fn elapsed_since(request: &Map<String, Value>) -> u128 {
    let started = request.get("started").and_then(Value::as_u64).unwrap_or(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    now.saturating_sub(u128::from(started))
}

/// eess-ts's `check` command over the rule files as it found them.
fn command(
    request: &Map<String, Value>,
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
) -> Result<Value, String> {
    command_of("eess-ts", Command::Check, request, session, host)
}

/// A dialect's `check` command over the rule files as it found them, its summary said as `tool`.
fn command_of(
    tool: &str,
    command: Command,
    request: &Map<String, Value>,
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
) -> Result<Value, String> {
    let elapsed_ms = elapsed_since(request);
    let format = format_of(request)?;
    let mut given = Vec::new();
    let found = rule_files(request, &mut given, command)?;
    let collected = collect(session, tool, found);
    let summary = Summary {
        tool,
        rules: collected.rules,
        files: collected.files,
        failed_rules: collected.failed_rules,
        elapsed_ms,
    };
    finished(
        request,
        session,
        host,
        &given,
        collected.violations,
        format,
        &Ending::Command(summary),
    )
}

/// The `eess check` command of eess's Python packages (plan 0686, task 57): eess-ts's `check` over the
/// rule files as the Python command found them, the same `ruleFiles`, its summary said as `eess`; and
/// on the terminal, beside it, each declaration a rule's receipt carries (a builder's `declared`) that
/// the project's configuration contradicts (task 97), so a green says what it rests on. What the run
/// finds of a rule's receipt is said as its host writes rules (task 43), as every request's is.
#[cfg(feature = "py")]
fn eess(
    request: &Map<String, Value>,
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
) -> Result<Value, String> {
    let format = format_of(request)?;
    let mut notes: Vec<String> = Vec::new();
    for file in request
        .get("ruleFiles")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        for builder in file["builders"].as_array().into_iter().flatten() {
            let note = builder
                .get("declared")
                .and_then(eess_py_native::request::contradicted);
            if let Some(note) = note.filter(|note| !notes.contains(note)) {
                notes.push(note);
            }
        }
    }
    let mut line = command_of("eess", Command::Python, request, session, host)?;
    if let (false, Some(writes)) = (notes.is_empty(), line["writes"].as_array_mut()) {
        said_beside(format, &notes, writes);
    }
    Ok(line)
}

/// What a green rests on, said in each format a run writes (the enforcement review of tasks 97, 56 and 57,
/// its F1): on the terminal a line beside the summary; in JSON a `notes` list, the document's first member;
/// on GitHub a warning annotation each, which a workflow's log and its summary show.
#[cfg(feature = "py")]
fn said_beside(format: OutputFormat, notes: &[String], writes: &mut Vec<Value>) {
    match format {
        OutputFormat::Terminal => {
            writes.extend(
                notes
                    .iter()
                    .map(|note| json!(["stderr", format!("  {note}\n")])),
            );
        }
        OutputFormat::Json => {
            let listed = serde_json::to_string(notes).unwrap_or_default();
            for write in writes.iter_mut() {
                let opened = write[1].as_str().and_then(|text| text.strip_prefix("{\n"));
                if let (Some("stdout"), Some(rest)) = (write[0].as_str(), opened) {
                    *write = json!(["stdout", format!("{{\n  \"notes\": {listed},\n{rest}")]);
                    return;
                }
            }
        }
        OutputFormat::Github => {
            let escaped = |note: &str| {
                note.replace('%', "%25")
                    .replace('\r', "%0D")
                    .replace('\n', "%0A")
            };
            writes.extend(notes.iter().map(|note| {
                json!([
                    "stdout",
                    format!("::warning title=eess::{}\n", escaped(note))
                ])
            }));
        }
    }
}

/// Which of eess-ts's commands reads the rule files: what each makes of a rule file whose load
/// threw differs (`check` says the file stopped there, and that its own printing escaped the
/// filters; `--fix` and `baseline` say neither).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Command {
    Check,
    Other,
    /// `eess check` of eess's Python packages: what a rule file threw is worded in Python
    /// (`eess_py_native::words::rule_file_findings`).
    #[cfg(feature = "py")]
    Python,
}

/// The rule files as the command found them (`"ruleFiles"`), each `{"file", "threw": <thrown>,
/// "leaked"?}` (its load threw) or `{"file", "builders": [{"receipt"} | {"threw": <thrown>}…]}`;
/// `given` gathers the host's own findings in the order handed (each receipt's, and those a rule
/// error carried). A `<thrown>` is what `failureOrViolations` tells apart: `{"rule": {"message",
/// "violations"}}` (`isArchRuleError`), `{"config": {"subject", "message", "cause"}}`
/// (`isArchConfigError`, the cause's message or `null`), `{"error": <message>}` or `{"value":
/// <String(error)>}`. The findings made of it are eess-ts's (`rule_file_findings`, finding 5988).
fn rule_files(
    request: &Map<String, Value>,
    given: &mut Vec<Violation>,
    command: Command,
) -> Result<Vec<(String, RuleFile)>, String> {
    let entries = request
        .get("ruleFiles")
        .and_then(Value::as_array)
        .ok_or("a run with no rule files")?;
    let total = entries.len();
    let filters = Filters {
        baseline: request
            .get("filters")
            .and_then(|f| f.get("baseline"))
            .and_then(Value::as_str),
        changed: request
            .get("filters")
            .and_then(|f| f.get("changed"))
            .and_then(Value::as_bool)
            == Some(true),
    };
    let mut found = Vec::new();
    for entry in entries {
        let file = entry["file"].as_str().ok_or("a rule file with no name")?;
        let one = if let Some(thrown) = entry.get("threw") {
            let leaked = entry.get("leaked").and_then(Value::as_bool) == Some(true);
            let at = Loaded {
                file,
                total,
                leaked: (command == Command::Check).then_some((leaked, &filters)),
            };
            RuleFile::Failed(thrown_of(command, thrown, given, &at)?)
        } else {
            let mut builders = Vec::new();
            for b in entry["builders"]
                .as_array()
                .ok_or("a rule file with neither builders nor a load that threw")?
            {
                builders.push(if let Some(thrown) = b.get("threw") {
                    let at = Loaded {
                        file,
                        total,
                        leaked: None,
                    };
                    Err(thrown_of(command, thrown, given, &at)?)
                } else {
                    let mut r = receipt(&b["receipt"])?;
                    for (v, data) in r.violations.iter_mut().zip(
                        b["receipt"]["violations"]
                            .as_array()
                            .map_or(&[][..], Vec::as_slice),
                    ) {
                        v.fix = data.get("fix").map(fix_of).transpose()?;
                    }
                    given.extend(r.violations.iter().cloned());
                    Ok(r)
                });
            }
            RuleFile::Loaded(builders)
        };
        found.push((file.to_string(), one));
    }
    Ok(found)
}

/// The filters a `check` run names (`--baseline <file>`, `--changed`), which a rule file that
/// printed its own findings while it loaded escaped.
struct Filters<'a> {
    baseline: Option<&'a str>,
    changed: bool,
}

/// Where a throw was met: the rule file, how many the run names, and for a `check` whose load threw,
/// whether the file wrote findings while it loaded, with the run's filters.
struct Loaded<'a> {
    file: &'a str,
    total: usize,
    leaked: Option<(bool, &'a Filters<'a>)>,
}

/// `ArchViolation.fix` as data (`ArchFix`); anything else is not one a fix can apply.
pub(super) fn fix_of(f: &Value) -> Result<eess_kernel::apply_fixes::Fix, String> {
    let offset = |k: &str| {
        f.get(k)
            .and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| format!("a fix whose {k} is not a whole number: {f}"))
    };
    let field = |k: &str| {
        f.get(k)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| format!("a fix whose {k} is not a string: {f}"))
    };
    Ok(eess_kernel::apply_fixes::Fix {
        file: field("file")?,
        start: offset("start")?,
        end: offset("end")?,
        replacement: field("replacement")?,
        describe: field("describe")?,
    })
}

/// The findings a rule error carried, which are the host's own (`given`).
fn carried(list: &Value, given: &mut Vec<Violation>) -> Result<Vec<Violation>, String> {
    let violations = findings(list)?;
    given.extend(violations.iter().cloned());
    Ok(violations)
}

/// The findings a command makes of what a rule file threw: eess-ts's, or, for `eess check`, Python's.
fn thrown_of(
    command: Command,
    thrown: &Value,
    given: &mut Vec<Violation>,
    at: &Loaded,
) -> Result<Vec<Violation>, String> {
    #[cfg(feature = "py")]
    if command == Command::Python {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a count of rule files, far below 2^52"
        )]
        let total = at.total as f64;
        return eess_py_native::words::rule_file_findings(at.file, thrown, total, |list| {
            carried(list, given)
        });
    }
    let _ = command;
    thrown_findings(thrown, given, at)
}

/// The findings eess-ts's command makes of what a rule file threw (`failureOrViolations`), and in
/// `check`, for a load that threw a rule error, that the file stopped there (`ruleFileTruncated`)
/// and, where the run filters and the file printed findings a filter would have read, that the
/// filters missed them (`baselineNotApplied`).
#[cfg(feature = "ts")]
fn thrown_findings(
    thrown: &Value,
    given: &mut Vec<Violation>,
    at: &Loaded,
) -> Result<Vec<Violation>, String> {
    use eess_ts_native::rule_file_findings::{
        Thrown, baseline_not_applied, failure_or_violations, rule_file_truncated,
    };
    let error = Thrown::from_host(thrown, |list| carried(list, given))?;
    #[expect(
        clippy::cast_precision_loss,
        reason = "a count of rule files, far below 2^52"
    )]
    let total = at.total as f64;
    let mut out = failure_or_violations(at.file, &error, total);
    if let (Thrown::RuleError { violations, .. }, Some((leaked, filters))) = (&error, at.leaked) {
        out.push(rule_file_truncated(at.file, total));
        let printed_unfiltered = violations.iter().any(|v| !v.bypass_filters);
        let filtering = filters.baseline.is_some() || filters.changed;
        if filtering && printed_unfiltered && leaked {
            out.push(baseline_not_applied(
                at.file,
                filters.baseline,
                filters.changed,
            ));
        }
    }
    Ok(out)
}

/// Without eess-ts's engine, what its command makes of a throw is not known here.
#[cfg(not(feature = "ts"))]
fn thrown_findings(
    _thrown: &Value,
    _given: &mut Vec<Violation>,
    _at: &Loaded,
) -> Result<Vec<Violation>, String> {
    Err("a rule file that threw, which only eess-ts's engine words; this library has none".into())
}

/// A finding whose member the host holds or wrote otherwise than as its kind: what `--fix` and
/// `baseline` write of it is a template of the caller's value, which this end does not make.
fn plain(given: &[Violation], command: &str) -> Result<(), String> {
    if given.iter().any(|v| v.written.is_some()) {
        return Err(format!(
            "value-not-data: {command} of a finding whose element, file, line or message is not text (a member the caller's object holds)"
        ));
    }
    Ok(())
}

/// What writing a file threw, as Node's `fs` throws it, with the writes made before it.
fn fs_error(session: &Session, e: &eess_kernel::apply_fixes::FsError) -> Value {
    let (errno, code, message) = e.node();
    let mut thrown = json!({ "message": message, "code": code, "syscall": e.syscall });
    if let Some(errno) = errno {
        thrown["errno"] = json!(errno);
    }
    if let Some(path) = &e.path {
        thrown["path"] = json!(path);
    }
    json!({ "fs": thrown, "writes": session.writes_in_order() })
}

/// eess-ts's `baseline` command (`runBaseline`, finding 5988): `{"ruleFiles", "output"}` →
/// `{"code", "writes"}`, or what writing the file threw (`{"fs", "writes"}`).
#[cfg(feature = "ts")]
fn baseline(request: &Map<String, Value>, session: &mut Session) -> Result<Value, String> {
    let mut given = Vec::new();
    let found = rule_files(request, &mut given, Command::Other)?;
    plain(&given, "baseline")?;
    let output = request
        .get("output")
        .and_then(Value::as_str)
        .ok_or("a baseline run with no output")?;
    Ok(
        match eess_kernel::cli::baseline_found(session, "eess-ts", found, output) {
            Ok(code) => json!({ "code": code, "writes": session.writes_in_order() }),
            Err(eess_kernel::baseline::dialect::GenerateError::Fs(e)) => fs_error(session, &e),
        },
    )
}

/// eess-ts's `check --fix [--apply]` (`runFix`, finding 5988): `{"ruleFiles", "write"}` → `{"count",
/// "writes"}`, or the file a fix could not read or write (`{"fs", "writes"}`).
#[cfg(feature = "ts")]
fn fix(request: &Map<String, Value>, session: &mut Session) -> Result<Value, String> {
    let mut given = Vec::new();
    let found = rule_files(request, &mut given, Command::Other)?;
    plain(&given, "--fix")?;
    let write = request.get("write").and_then(Value::as_bool) == Some(true);
    let cwd = std::path::PathBuf::from(&session.cwd);
    Ok(
        match eess_kernel::cli::run_fix_found(session, "eess-ts", found, write, &cwd) {
            Ok(count) => json!({ "count": count, "writes": session.writes_in_order() }),
            Err(e) => fs_error(session, &e),
        },
    )
}

/// eess-ts's `doctor` (`runDoctor`, finding 5988): `{"files": [{"file", "rules", "findings"} |
/// {"file", "rules", "threw": {"atImport", "message"}}…], "orphans", "format"}` → `{"code",
/// "writes"}`: what each rule file's `diagnose()` found and what could not be loaded, said, and the
/// report. Whether a rule file that could not be loaded imports a test runner is read here, of the
/// file at its path from the working directory (`importsTestRunner`, finding 6004).
#[cfg(feature = "ts")]
fn doctor(request: &Map<String, Value>, session: &mut Session) -> Result<Value, String> {
    use eess_ts_native::hosted::{Doctored, NotLoaded, doctor_end};
    let mut files = Vec::new();
    for f in request
        .get("files")
        .and_then(Value::as_array)
        .ok_or("a doctor run with no files")?
    {
        let found = match f.get("threw") {
            Some(t) => Err(NotLoaded {
                at_import: t["atImport"] == true,
                message: t["message"]
                    .as_str()
                    .ok_or("value-not-data: a load failure whose message is not text")?
                    .to_string(),
                test_runner: t["atImport"] != true && runner(&session.cwd, f)?,
            }),
            None => Ok(f["findings"]
                .as_array()
                .ok_or("a rule file with neither findings nor a load that threw")?
                .clone()),
        };
        files.push(Doctored {
            file: f["file"].as_str().ok_or("a rule file with no name")?.into(),
            rules: f["rules"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .unwrap_or(0),
            found,
        });
    }
    let orphans = request
        .get("orphans")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let json = request.get("format").and_then(Value::as_str) == Some("json");
    let said = doctor_end(files, orphans, json).map_err(|e| format!("value-not-data: {e}"))?;
    for (stderr, text) in [(true, &said.stderr), (false, &said.stdout)] {
        match (text.is_empty(), stderr) {
            (true, _) => {}
            (false, true) => session.write_stderr(text),
            (false, false) => session.write_stdout(text),
        }
    }
    Ok(json!({ "code": said.code, "writes": session.writes_in_order() }))
}

/// `importsTestRunner(file)` of a rule file the request names (`{"file"}`), read from the working
/// directory as Node's `fs` reads a relative path. `Err`: why it is not answered (finding 6049).
#[cfg(feature = "ts")]
fn runner(cwd: &str, f: &Value) -> Result<bool, String> {
    let file = f["file"].as_str().ok_or("a rule file with no name")?;
    eess_ts_native::runner_imports::file_imports_test_runner(&std::path::Path::new(cwd).join(file))
        .map_err(|reason| format!("{file}: {reason}"))
}

/// eess-ts's `explain` (`runExplain`, finding 5988): `{"descriptions", "format": "json" |
/// "markdown" | "agent"}` (what each describable builder's `describeRule()` answered), or `{"files",
/// "thrown"}` where loading them threw → `{"code", "writes"}`.
#[cfg(feature = "ts")]
fn explain(request: &Map<String, Value>, session: &mut Session) -> Result<Value, String> {
    use eess_ts_native::hosted;
    if let Some(thrown) = request.get("thrown") {
        let files: Vec<String> = request
            .get("files")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter_map(|f| f.as_str().map(str::to_string))
            .collect();
        let thrown = thrown
            .as_str()
            .ok_or("value-not-data: a load failure whose message is not text")?;
        session.write_stderr(&hosted::explain_not_loaded(&files, thrown));
        return Ok(json!({ "code": 1, "writes": session.writes_in_order() }));
    }
    let descriptions = request
        .get("descriptions")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let text = match request.get("format").and_then(Value::as_str) {
        Some("agent") => hosted::explain_agent(descriptions),
        Some("markdown") => hosted::explain_markdown(descriptions),
        _ => hosted::explain_json(descriptions, &eess_kernel::baseline::iso_now()),
    }
    .map_err(|e| format!("value-not-data: {e}"))?;
    session.write_stdout(&text);
    Ok(json!({ "code": 0, "writes": session.writes_in_order() }))
}

/// eess-mermaid's `explain` (`runExplain`, finding 5988): `{"descriptions", "markdown"}` (each
/// describable rule's `describeRule()` that is an object) → `{"code", "writes"}`.
#[cfg(feature = "mermaid")]
fn mermaid_explain(request: &Map<String, Value>, session: &mut Session) -> Result<Value, String> {
    let descriptions = request
        .get("descriptions")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let markdown = request.get("markdown").and_then(Value::as_bool) == Some(true);
    let text = eess_mermaid_native::cli::explain_text(descriptions, markdown)
        .map_err(|e| format!("value-not-data: {e}"))?;
    session.write_stdout(&text);
    Ok(json!({ "code": 0, "writes": session.writes_in_order() }))
}

/// `checkAll(rules, options)` over the merged receipt.
fn check_all(
    request: &Map<String, Value>,
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
) -> Result<Value, String> {
    let merged = receipt_of(request)?;
    let given = merged.violations.clone();
    let gated = eess_kernel::cli::gate(session, merged).violations;
    let aggregating = request.get("aggregating").and_then(Value::as_bool) == Some(true);
    let format = format_of(request)?;
    finished(
        request,
        session,
        host,
        &given,
        gated,
        format,
        &Ending::CheckAll { aggregating },
    )
}

/// The run's end over what it collected, `given` the host's own findings in the order it handed
/// them over: the answer line.
fn finished(
    request: &Map<String, Value>,
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
    given: &[Violation],
    collected: Vec<Violation>,
    format: OutputFormat,
    ending: &Ending,
) -> Result<Value, String> {
    let by_caller = |key: &str| request.get(key).is_some_and(|v| v["caller"] == true);
    let baseline = match request.get("baseline") {
        None | Some(Value::Null) => None,
        Some(_) if by_caller("baseline") => None,
        Some(held) => Some(Baseline::from_host(held)?),
    };
    let diff = match request.get("diff") {
        None | Some(Value::Null) => None,
        Some(_) if by_caller("diff") => None,
        Some(held) => Some(DiffFilter::from_host(held)?),
    };
    let callers = Callers::writing(host, Given::Found(given));
    let known = |list: Vec<Violation>| match &baseline {
        Some(b) => b.filter_new_with(list, Some(&callers)),
        None => Ok(callers.call("filterNew", &list, false).0),
    };
    let changed = |list: Vec<Violation>| match &diff {
        Some(d) => d.filter_to_changed(list),
        None => callers.call("filterToChanged", &list, false).0,
    };
    let caller_diff = request.get("diff").filter(|_| by_caller("diff"));
    let filters = RunFilters {
        known: request
            .get("baseline")
            .filter(|b| !b.is_null())
            .map(|_| &known as &dyn Fn(_) -> _),
        changed: match (&diff, caller_diff) {
            (Some(d), _) => Some(RunChanged {
                filter: &changed,
                size: Some(d.size()),
                base: Some(d.base_branch.as_str()),
            }),
            (None, Some(c)) => Some(RunChanged {
                filter: &changed,
                size: c["size"].as_i64(),
                base: c["baseBranch"].as_str(),
            }),
            (None, None) => None,
        },
    };
    let done = finish_run(session, collected, format, &filters, ending, Some(&callers));
    answered(session, callers.ended(), || match ending {
        Ending::Command(_) => json!({ "count": done.errors, "written": done.written }),
        Ending::CheckAll { .. } => {
            let errors: Vec<Violation> =
                done.left.into_iter().filter(Violation::is_error).collect();
            json!({
                "threw": if errors.is_empty() { Value::Null } else { json!({ "violations": refs(Given::Found(given), &errors) }) },
                "written": done.written,
            })
        }
    })
}

/// A run's answer line, once the host's callbacks `ended` (its failure, and the writes it made
/// already): the host's failure, or the `raise` of what writing a member threw, or `said`; and
/// the writes the host has still to make.
fn answered(
    session: &mut Session,
    (failed, made): (Option<String>, (usize, usize)),
    said: impl FnOnce() -> Value,
) -> Result<Value, String> {
    if let Some(failed) = failed {
        return Err(failed);
    }
    let mut line = match session.take_raised() {
        Some(t) => json!({ "raise": { "name": t.name, "message": t.message } }),
        None => said(),
    };
    line["writes"] = json!(unmade(&session.writes_in_order(), made).0);
    Ok(line)
}

/// eess-mermaid's run, one request at a time: begun, each rule file's finding and each rule
/// reported as it comes, and finished.
fn reported(
    reporting: &mut Option<eess_kernel::cli::Reporting>,
    request: &Map<String, Value>,
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
) -> Result<Value, String> {
    if request.get("begin").and_then(Value::as_bool) == Some(true) {
        *reporting = Some(eess_kernel::cli::Reporting::default());
        return Ok(json!({ "writes": [] }));
    }
    let tally = reporting.as_mut().ok_or("a run that was not begun")?;
    if let Some(finish) = request.get("finish").and_then(Value::as_object) {
        let files = finish["files"]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or("a finished run that names no count of rule files")?;
        let elapsed_ms = elapsed_since(finish);
        if format_of(request)? == OutputFormat::Terminal {
            let line = tally.line("eess-mermaid", files, elapsed_ms);
            session.write_stderr(&line);
        }
        let count = tally.count();
        *reporting = None;
        return Ok(json!({ "count": count, "writes": session.writes_in_order() }));
    }
    let file = request
        .get("file")
        .and_then(Value::as_str)
        .ok_or("a rule file with no name")?;
    let format = format_of(request)?;
    let (given, one) = if let Some(finding) = request.get("finding") {
        let found = findings(&json!([finding]))?;
        (found.clone(), Err(found))
    } else {
        let r = receipt(request.get("receipt").ok_or("a rule with no receipt")?)?;
        (r.violations.clone(), Ok(r))
    };
    let callers = Callers::writing(host, Given::Found(&given));
    match one {
        Err(found) => {
            for finding in found {
                tally.file_finding(session, finding, format, Some(&callers));
            }
        }
        Ok(r) => tally.rule(session, file, r, format, Some(&callers)),
    }
    answered(session, callers.ended(), || json!({}))
}
