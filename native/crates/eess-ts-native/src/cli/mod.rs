//! eess-ts's commands other than `check`'s report (`packages/ts/src/cli/index.ts` and
//! `commands/{explain,doctor,init}.ts`), native. `check` and `baseline` (with `check --fix`) are the
//! library's (`eess_ts_native::check`): this program reads their arguments and writes what they say.
//!
//! What this program cannot answer as eess-ts would (an option it does not know, a rule file it
//! cannot see, a config file it cannot load, a rule it cannot describe) it declines: nothing on
//! stdout, `eess-ts-native: <reason>` on stderr, exit 2, so that the caller runs eess-ts instead.
pub mod doctor;
pub mod explain;
pub mod init;
pub use eess_ts_native::json_text as json;
pub mod mocked;
pub mod watch;

use std::io::Write;

use serde_json::Value;

/// How a command ends: an exit code, or a decline by a named reason.
pub enum End {
    Exit(i32),
    Decline(String),
}

/// Write what was said, then end the process as `end` says.
pub fn finish(end: End, stdout: &str, stderr: &str) -> std::process::ExitCode {
    match end {
        End::Exit(code) => {
            let mut out = std::io::stdout().lock();
            let mut err = std::io::stderr().lock();
            // A closed pipe is the reader's choice, not this command's failure (eess-ts ignores EPIPE).
            let _ = out.write_all(stdout.as_bytes()).and_then(|()| out.flush());
            let _ = err.write_all(stderr.as_bytes()).and_then(|()| err.flush());
            std::process::ExitCode::from(u8::try_from(code).unwrap_or(1))
        }
        End::Decline(reason) => {
            let _ = writeln!(std::io::stderr().lock(), "eess-ts-native: {reason}");
            std::process::ExitCode::from(2)
        }
    }
}

pub use eess_ts_native::cli_args::Args;

/// `resolveConfig`: a config file this program cannot load. `None`: there is none.
pub fn config_file(args: &Args) -> Option<String> {
    if let Some(given) = args.string("config") {
        return Some(format!(
            "--config {given}: a config file is a module this program cannot load"
        ));
    }
    let cwd = std::env::current_dir().ok()?;
    ["eess-ts.config.ts", "eess-ts.config.js"]
        .iter()
        .find(|name| cwd.join(name).exists())
        .map(|name| format!("{name}: a config file is a module this program cannot load"))
}

/// `Error: --format '<f>' is not valid for '<command>'. Valid values: …`
pub fn invalid_format(command: &str, format: Option<&str>, allowed: &[&str]) -> Option<String> {
    let format = format?;
    (!allowed.contains(&format)).then(|| {
        format!(
            "Error: --format '{format}' is not valid for '{command}'. Valid values: {}.\n",
            allowed.join(", ")
        )
    })
}

pub use eess_ts_native::check::runs_at_import;

/// One rule file, as recorded: the name the CLI was given, and its default export's entries.
pub struct RuleFile {
    pub name: String,
    pub entries: Vec<Value>,
    /// What the presets it calls at import wrote while it loaded (finding 3703), when it calls one.
    pub at_import: Option<eess_kernel::Session>,
    /// What its import threw in such a call: its default export was never made.
    pub threw: Option<eess_ts_native::rule_file_findings::Thrown>,
}

/// The name a plan gives its rule file: `file`, or the plan's own name less `.plan.json`.
fn rule_file_name(path: &str, plan: &Value) -> String {
    match plan.get("file").and_then(Value::as_str) {
        Some(file) => file.to_string(),
        None if plan.is_object() => path.to_string(),
        None => {
            let source = path.trim_end_matches(".plan.json");
            std::path::Path::new(source)
                .file_name()
                .map_or(source.to_string(), |n| n.to_string_lossy().into_owned())
        }
    }
}

/// Read the plans given in place of rule files, loading each as eess-ts's `loadRuleFiles` does: the
/// presets a file calls at import run, non-aggregating, and the first import that throws ends the
/// loading (the files after it are named and nothing else). `Err`: one this program cannot see as
/// eess-ts would load it (a file that could not be recorded, a default export that is not an array).
pub fn rule_files(plans: &[String]) -> Result<Vec<RuleFile>, String> {
    let run = eess_kernel::Invocation::of_process();
    let mut files: Vec<RuleFile> = Vec::new();
    let mut discovered = std::collections::HashMap::new();
    for path in plans {
        let text = std::fs::read_to_string(path).map_err(|e| format!("the plan {path}: {e}"))?;
        let plan: Value =
            serde_json::from_str(&text).map_err(|e| format!("the plan {path}: {e}"))?;
        if files.iter().any(|f| f.threw.is_some()) {
            files.push(RuleFile {
                name: rule_file_name(path, &plan),
                entries: Vec::new(),
                at_import: None,
                threw: None,
            });
            continue;
        }
        let (name, entries) = match plan {
            Value::Array(entries) => {
                let source = path.trim_end_matches(".plan.json");
                let name = std::path::Path::new(source)
                    .file_name()
                    .map_or(source.to_string(), |n| n.to_string_lossy().into_owned());
                (name, entries)
            }
            Value::Object(mut o) => {
                let name = o
                    .get("file")
                    .and_then(Value::as_str)
                    .unwrap_or(path)
                    .to_string();
                if mocked::is_mocked(&o) && o.contains_key("rejected") {
                    return Err(format!(
                        "{name}: the test's mock of the rule loader rejected; what explain says then is not ported"
                    ));
                }
                if let Some(error) = o.get("error") {
                    return Err(format!(
                        "{name} could not be recorded ({}); what eess-ts says of a rule file it cannot load is not ported",
                        error.as_str().unwrap_or_default()
                    ));
                }
                let others = eess_ts_native::at_import::other_terminals(&o)
                    .map_err(|reason| format!("{name}: {reason}"))?;
                if let Some(reason) = runs_at_import(Some(&Value::Array(others))) {
                    return Err(format!("{name}: {reason}"));
                }
                // The presets it calls at import run first: a throw there ends the import before
                // the default export is read.
                let load = match eess_ts_native::at_import::calls(&o) {
                    None => None,
                    Some(_) => Some(
                        eess_ts_native::at_import::load(&o, false, &mut discovered, &run)
                            .map_err(|reason| format!("{name}: {reason}"))?,
                    ),
                };
                let threw = load.as_ref().is_some_and(|l| l.threw.is_some());
                if let Some(shape) = o.get("default").and_then(Value::as_str)
                    && shape != "array"
                    && !threw
                {
                    return Err(format!(
                        "{name}: its default export is a {shape}, not an array; the recording cannot see what it returns"
                    ));
                }
                if let Some(load) = load {
                    files.push(RuleFile {
                        name,
                        entries: load.entries,
                        at_import: Some(load.session),
                        threw: load.threw,
                    });
                    continue;
                }
                let entries = match o.remove("rules") {
                    Some(Value::Array(entries)) => entries,
                    _ => return Err(format!("the plan {path} has no rules")),
                };
                (name, entries)
            }
            _ => {
                return Err(format!(
                    "the plan {path}: neither an array nor {{ file, rules }}"
                ));
            }
        };
        files.push(RuleFile {
            name,
            entries,
            at_import: None,
            threw: None,
        });
    }
    Ok(files)
}

/// The matchers a rule file wrote as functions, supplied as data by description (`--matchers`),
/// numbered in sorted order as `check` numbers them.
pub fn sidecar(args: &Args) -> Result<std::collections::HashMap<String, usize>, String> {
    let Some(file) = args.string("matchers") else {
        return Ok(Default::default());
    };
    let text = std::fs::read_to_string(file).map_err(|e| format!("the matchers file: {e}"))?;
    let supplied: serde_json::Map<String, Value> =
        serde_json::from_str(&text).map_err(|e| format!("the matchers file: {e}"))?;
    let mut names: Vec<&String> = supplied.keys().collect();
    names.sort();
    Ok(names
        .into_iter()
        .enumerate()
        .map(|(i, n)| (n.clone(), i))
        .collect())
}

/// The version `eess-ts --version` prints: `packages/ts/package.json` of the eess commit this
/// program answers as (eess main 8595143).
const VERSION: &str = "0.16.0";

/// `HELP_TEXT` of `packages/ts/src/cli/index.ts`, verbatim.
const HELP_TEXT: &str = "
eess-ts — Architecture testing for TypeScript

Usage:
  eess-ts init                      Scaffold config + rules for a new project
  eess-ts check [files...]          Run architecture rules
  eess-ts baseline [files...]       Generate baseline file
  eess-ts explain [files...]        Dump all active rules as JSON
  eess-ts doctor [files...]         Report rules that cannot enforce anything

Options:
  --preset <name>       init: starter preset — recommended (default) | agent-guardrails
                        | layered | strict-boundaries | data-layer
  --tsconfig <path>     init: tsconfig path to wire in (default: tsconfig.json)
  --no-baseline         init: skip arch-baseline.json
  --fix                 Apply deterministic fixes; dry-run (preview) unless --apply
  --apply               With --fix, write the fixes to disk
  --force               init: overwrite existing files
  --dry-run             init: print what would be created; write nothing
  --baseline <path>     Baseline file for filtering known violations
  --output <path>       Output path for baseline file (default: arch-baseline.json)
  --changed             Only report violations in changed files (git diff)
  --base <branch>       Base branch for diff (default: main)
  --format <format>     check: terminal, json, github, auto (default: auto)
                        explain: json (default), markdown, agent
                        doctor: terminal (default), json
  --markdown            Output explain results as markdown table
  -w, --watch           Watch for changes and re-run (check command only)
  --config <path>       Path to config file
  -v, --version         Show version number
  -h, --help            Show this help message
";

/// The commands eess-ts's `run(argv)` dispatches to.
const COMMANDS: [&str; 5] = ["check", "baseline", "explain", "doctor", "init"];

/// What eess-ts's `run(argv)` (`packages/ts/src/cli/index.ts`) answers before a command runs:
/// `--version`, `--help`, no command, `--watch` with a command other than `check`, an unknown
/// command, and the parser's refusal (declined: eess-ts dies with Node's stack trace). `None`: the
/// command runs, as this program's dispatch reaches it. This program's own commands (`project`,
/// `serve`, …) are not eess-ts command lines and never reach here.
pub fn front(args: &[String]) -> Option<std::process::ExitCode> {
    let parsed = match Args::parse(args) {
        Ok(parsed) => parsed,
        Err(reason) => return Some(finish(End::Decline(reason), "", "")),
    };
    let mut stdout = String::new();
    let mut stderr = String::new();
    let mut watching = false;
    let end = (|| {
        if parsed.flag("version") {
            stdout.push_str(VERSION);
            stdout.push('\n');
            return Some(End::Exit(0));
        }
        if parsed.flag("help") {
            stdout.push_str(HELP_TEXT);
            stdout.push('\n');
            return Some(End::Exit(0));
        }
        let Some(command) = parsed.positionals.first() else {
            stderr.push_str("Error: No command specified. Use --help for usage.\n");
            return Some(End::Exit(1));
        };
        if parsed.flag("watch") && command != "check" {
            stderr.push_str("Error: --watch is only supported with the check command.\n");
            return Some(End::Exit(1));
        }
        if parsed.flag("watch") {
            watching = true;
            return None;
        }
        if COMMANDS.contains(&command.as_str()) {
            // This program dispatches on its first argument; eess-ts finds the command among them.
            return (args.first() != Some(command)).then(|| {
                End::Decline(format!(
                    "the command {command} is not the first argument, where this program reads it"
                ))
            });
        }
        // `init` aside, eess-ts loads the config before it finds the command unknown.
        if let Some(reason) = config_file(&parsed) {
            return Some(End::Decline(reason));
        }
        stderr.push_str(&format!(
            "Error: Unknown command \"{command}\". Use --help for usage.\n"
        ));
        Some(End::Exit(1))
    })();
    // `check --watch` (`watch.rs`): it writes as it goes, and ends when stopped.
    if watching {
        return Some(watch::run(&parsed));
    }
    Some(finish(end?, &stdout, &stderr))
}

/// `eess-ts-native <explain|doctor|init> …`
pub fn run(command: &str, args: &[String]) -> std::process::ExitCode {
    let parsed = match Args::parse(args) {
        Ok(parsed) => parsed,
        Err(reason) => return finish(End::Decline(reason), "", ""),
    };
    let mut stdout = String::new();
    let mut stderr = String::new();
    let end = (|| {
        if parsed.flag("watch") {
            stderr.push_str("Error: --watch is only supported with the check command.\n");
            return End::Exit(1);
        }
        if command == "init" {
            return init::run(&parsed, &mut stdout, &mut stderr);
        }
        if let Some(reason) = config_file(&parsed) {
            return End::Decline(reason);
        }
        match command {
            "explain" => explain::run(&parsed, &mut stdout, &mut stderr),
            _ => doctor::run(&parsed, &mut stdout, &mut stderr),
        }
    })();
    finish(end, &stdout, &stderr)
}
