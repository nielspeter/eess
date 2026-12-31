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
//!   The baseline it filters by is the file its `filters` name (`{"baseline": <path>}`), read here
//!   as the kernel's own `check` reads it; its summary says how many findings that held back (plan 1063).
//! - `"eess-baseline"`, the `eess baseline` command of eess's Python packages (plan 1063): as
//!   `"eess-ts-baseline"` below, what it finds of a rule file said as `eess`.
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
use eess_kernel::baseline::dialect::Baseline as NamedBaseline;
#[cfg(any(feature = "ts", feature = "py"))]
use eess_kernel::baseline::dialect::Identity;
use eess_kernel::cli::{Ending, RuleFile, RunChanged, RunFilters, Summary, collect, finish_run};
use eess_kernel::diff_aware::DiffFilter;
use eess_kernel::notes::Note;
use eess_kernel::report::OutputFormat;
use eess_kernel::rule_file::Filters;
use eess_kernel::words::Language;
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
        #[cfg(feature = "py")]
        Some("eess-baseline") => eess_baseline(request, session),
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
    command_of(("eess-ts", None), Command::Check, request, session, host)
}

/// A dialect's `check` command over the rule files as it found them, its summary said as `tool`.
fn command_of(
    (tool, loaded): (&str, Option<&NamedBaseline>),
    command: Command,
    request: &Map<String, Value>,
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
) -> Result<Value, String> {
    let elapsed_ms = elapsed_since(request);
    let format = format_of(request)?;
    let mut given = Vec::new();
    let found = rule_files(request, &mut given, (command, session.words.language()))?;
    let collected = collect(session, tool, found);
    let summary = Summary {
        tool,
        rules: collected.rules,
        files: collected.files,
        failed_rules: collected.failed_rules,
        rule_spans: &collected.rule_spans,
        elapsed_ms,
        says_held_back: loaded.is_some(),
    };
    finished(
        request,
        session,
        host,
        &given,
        collected.violations,
        format,
        (&Ending::Command(summary), loaded),
    )
}

/// The baseline file a run names (`"filters": {"baseline": <path>}`), read here as the kernel's own
/// `check` reads it (`eess_kernel::cli::Check::begin`): the dialect's baseline, with what it has to
/// say of a file that no longer matches, in the words of the host that wrote the rules. `eess check
/// --baseline` of eess's Python packages hands no baseline of its own (plan 1063): its reporting
/// handle is asked with data only, never a function to call back as eess-ts's command is.
#[cfg(feature = "py")]
fn baseline_named(
    request: &Map<String, Value>,
    session: &mut Session,
    tool: &str,
) -> Result<Option<NamedBaseline>, String> {
    let named = request
        .get("filters")
        .and_then(|f| f.get("baseline"))
        .and_then(Value::as_str);
    let Some(path) = named else {
        return Ok(None);
    };
    let language = session.words.language();
    NamedBaseline::load(session, tool, path)
        .map(|baseline| Some(baseline.said_in(language).known_by_file()))
        .map_err(|error| {
            format!("baseline-not-read: the baseline `{path}` could not be read: {error}")
        })
}

/// The `eess check` command of eess's Python packages (plan 0686, task 57): eess-ts's `check` over the
/// rule files as the Python command found them, the same `ruleFiles`, its summary said as `eess`, and
/// what the run finds of a rule's receipt said as its host writes rules (task 43), as every request's is.
#[cfg(feature = "py")]
fn eess(
    request: &Map<String, Value>,
    session: &mut Session,
    host: Option<&mut HostFn<'_>>,
) -> Result<Value, String> {
    let loaded = baseline_named(request, session, "eess")?;
    command_of(
        ("eess", loaded.as_ref()),
        Command::Python,
        request,
        session,
        host,
    )
}

/// Which of eess-ts's commands reads the rule files: what each makes of a rule file whose load
/// threw differs (`check` says the file stopped there, and that its own printing escaped the
/// filters; `--fix` and `baseline` say neither).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Command {
    Check,
    Other,
    /// `eess check` of eess's Python packages: a `check`, said as `eess`.
    #[cfg(feature = "py")]
    Python,
    /// `eess baseline` of eess's Python packages (plan 1063): as [`Command::Other`], said as `eess`.
    #[cfg(feature = "py")]
    PythonOther,
}

impl Command {
    /// The command a rule file's findings are filed under.
    fn tool(self) -> &'static str {
        match self {
            Command::Check | Command::Other => "eess-ts",
            #[cfg(feature = "py")]
            Command::Python | Command::PythonOther => "eess",
        }
    }

    /// Whether the command is a `check`, which says of a rule file whose load threw that it stopped
    /// there, and that what it printed escaped the run's filters.
    fn checks(self) -> bool {
        match self {
            Command::Check => true,
            Command::Other => false,
            #[cfg(feature = "py")]
            Command::Python => true,
            #[cfg(feature = "py")]
            Command::PythonOther => false,
        }
    }
}

/// The rule files as the command found them (`"ruleFiles"`), each `{"file", "threw": <thrown>,
/// "leaked"?}` (its load threw) or `{"file", "builders": [{"receipt"} | {"threw": <thrown>}…]}`;
/// `given` gathers the host's own findings in the order handed (each receipt's, and those a rule
/// error carried). A `<thrown>` is what `failureOrViolations` tells apart: `{"rule": {"message",
/// "violations"}}` (`isArchRuleError`), `{"config": {"subject", "message", "cause"}}`
/// (`isArchConfigError`, the cause's message or `null`), `{"error": <message>}` or `{"value":
/// <String(error)>}`. The findings made of it are the kernel's (`eess_kernel::rule_file`, finding
/// 5988), in the host's words.
fn rule_files(
    request: &Map<String, Value>,
    given: &mut Vec<Violation>,
    (command, language): (Command, Language),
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
    let said = eess_kernel::rule_file::Command {
        tool: command.tool(),
        language,
    };
    let mut found = Vec::new();
    for entry in entries {
        let file = entry["file"].as_str().ok_or("a rule file with no name")?;
        let one = if let Some(thrown) = entry.get("threw") {
            let leaked = entry.get("leaked").and_then(Value::as_bool) == Some(true);
            let at = Loaded {
                file,
                total,
                leaked: command.checks().then_some((leaked, &filters)),
            };
            RuleFile::Failed(thrown_of(&said, thrown, given, &at)?)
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
                    Err(thrown_of(&said, thrown, given, &at)?)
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
    eess_kernel::rule_file::said_once(&mut found);
    Ok(found)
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

/// The findings a command makes of what a rule file threw (`failureOrViolations`), and in a `check`,
/// for a load that threw a rule error, that the file stopped there (`ruleFileTruncated`) and, where
/// the run filters and the file printed findings a filter would have read, that the filters missed
/// them (`baselineNotApplied`). They are the kernel's (`eess_kernel::rule_file`; plan 0686, task
/// 101), said as the command's and in the words of the request's `host`, at the line of the rule
/// file a host says its throw is about (eess's Python command says one), else its first.
fn thrown_of(
    said: &eess_kernel::rule_file::Command,
    thrown: &Value,
    given: &mut Vec<Violation>,
    at: &Loaded,
) -> Result<Vec<Violation>, String> {
    use eess_kernel::rule_file::{Met, Thrown, line_of};
    let error = Thrown::from_host(thrown, |list| carried(list, given))?;
    #[expect(
        clippy::cast_precision_loss,
        reason = "a count of rule files, far below 2^52"
    )]
    let met = Met {
        file: at.file,
        line: line_of(thrown),
        rule_files: at.total as f64,
    };
    Ok(match at.leaked {
        Some((leaked, filters)) => said.load_threw(&met, &error, leaked, filters),
        None => said.failure_or_violations(&met, &error),
    })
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
    baseline_of(
        ("eess-ts", Identity::Subject),
        Command::Other,
        request,
        session,
    )
}

/// `eess baseline` of eess's Python packages (plan 1063): eess-ts's `baseline` command over the rule
/// files as the Python command found them, what it finds of a rule file said as `eess`: `{"ruleFiles",
/// "output"}` → `{"code", "writes"}`, or what writing the file threw (`{"fs", "writes"}`).
#[cfg(feature = "py")]
fn eess_baseline(request: &Map<String, Value>, session: &mut Session) -> Result<Value, String> {
    let known_by = ("eess", Identity::FileAndCount);
    baseline_of(known_by, Command::PythonOther, request, session)
}

/// A `baseline` command's end, said as `tool`: every receipt gated, the file written, its delta said,
/// and what could not be baselined listed (`eess_kernel::cli::baseline_found`).
#[cfg(any(feature = "ts", feature = "py"))]
fn baseline_of(
    (tool, identity): (&str, Identity),
    command: Command,
    request: &Map<String, Value>,
    session: &mut Session,
) -> Result<Value, String> {
    let found = found_plainly(request, session, (command, "baseline"))?;
    let output = request
        .get("output")
        .and_then(Value::as_str)
        .ok_or("a baseline run with no output")?;
    Ok(
        match eess_kernel::cli::baseline_found_as(session, tool, found, output, identity) {
            Ok(code) => json!({ "code": code, "writes": session.writes_in_order() }),
            Err(eess_kernel::baseline::dialect::GenerateError::Fs(e)) => fs_error(session, &e),
            // Refused by its name, and nothing written (bug 1087).
            Err(refused) => return Err(refused.to_string()),
        },
    )
}

/// The rule files of a command that reports no finding of the host's own (`what`: `baseline`,
/// `--fix`), as it found them, in the words of the session's host.
#[cfg(any(feature = "ts", feature = "py"))]
fn found_plainly(
    request: &Map<String, Value>,
    session: &Session,
    (command, what): (Command, &str),
) -> Result<Vec<(String, RuleFile)>, String> {
    let mut given = Vec::new();
    let language = session.words.language();
    let found = rule_files(request, &mut given, (command, language))?;
    plain(&given, what)?;
    Ok(found)
}

/// eess-ts's `check --fix [--apply]` (`runFix`, finding 5988): `{"ruleFiles", "write"}` → `{"count",
/// "writes"}`, or the file a fix could not read or write (`{"fs", "writes"}`).
#[cfg(feature = "ts")]
fn fix(request: &Map<String, Value>, session: &mut Session) -> Result<Value, String> {
    let found = found_plainly(request, session, (Command::Other, "--fix"))?;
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
            targets: f["targets"].as_array().cloned().unwrap_or_default(),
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
        (&Ending::CheckAll { aggregating }, None),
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
    (ending, loaded): (&Ending, Option<&NamedBaseline>),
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
    let known = |list: Vec<Violation>| match (loaded, &baseline) {
        // The file the run named, read here: what it says of itself, then what it does not know.
        (Some(named), _) => Ok(named.filter_new(list)),
        (None, Some(b)) => b.filter_new_with(list, Some(&callers)),
        (None, None) => Ok(callers.call("filterNew", &list, false).0),
    };
    let changed = |list: Vec<Violation>| match &diff {
        Some(d) => d.filter_to_changed(list),
        None => callers.call("filterToChanged", &list, false).0,
    };
    let caller_diff = request.get("diff").filter(|_| by_caller("diff"));
    let filters = RunFilters {
        known: (loaded.is_some() || request.get("baseline").is_some_and(|b| !b.is_null()))
            .then_some(&known as &dyn Fn(_) -> _),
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
    // What the verdict rests on, as each rule's answer said it (task 42).
    for note in request
        .get("notes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        session.note_of_host(Note::of_host(note)?);
    }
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
        // A run of its own, as the other commands begin theirs: under `--watch` the process outlives it, and what an earlier
        // run's rules used, a comment or an entry of `.excluding()`, would be taken for in use (ADR-028 clause 7).
        session.reset_comment_suppression();
        *reporting = Some(eess_kernel::cli::Reporting::of_command());
        return Ok(json!({ "writes": [] }));
    }
    let tally = reporting.as_mut().ok_or("a run that was not begun")?;
    if let Some(finish) = request.get("finish").and_then(Value::as_object) {
        let files = finish["files"]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or("a finished run that names no count of rule files")?;
        let elapsed_ms = elapsed_since(finish);
        let format = format_of(request)?;
        tally.end(session, format);
        if format == OutputFormat::Terminal {
            let line = tally.line("eess-mermaid", files, elapsed_ms);
            session.write_stderr(&line);
        }
        tally.say_notes(session, format);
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
