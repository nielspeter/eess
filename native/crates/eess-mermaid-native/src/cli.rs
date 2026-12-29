//! `src/cli/`: the `check` and `explain` commands over recorded rule files, and the kernel's
//! receipt gate and report formats (`packages/core/src/report.ts`, `format*.ts`).
use crate::rules::{Project, Refused, Rule, load_diagram};
use eess_kernel::cli::Reporting;
use eess_kernel::collect_result::CollectResult;
use eess_kernel::jsre::why_refused;
use eess_kernel::paths::basename;
use eess_kernel::report::OutputFormat;
use eess_kernel::words::TYPESCRIPT;
use eess_kernel::{Invocation, Session, Violation};
use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};

const VERSION: &str = "0.10.0";
const HELP_TEXT: &str = "\neess-mermaid — Architecture testing for Mermaid diagrams (the Mermaid dialect of eess)\n\nUsage:\n  eess-mermaid check [files...]      Run architecture rules\n  eess-mermaid explain [files...]    Dump all active rules as JSON\n\nOptions:\n  --format <format>     Output format: terminal, json, github, auto (default: auto)\n  --markdown            Output explain results as markdown table\n  -w, --watch           Watch for changes and re-run (check command only)\n  --config <path>       Path to config file\n  -v, --version         Show version number\n  -h, --help            Show this help message\n";
const CONFIG_FILENAMES: [&str; 2] = ["eess-mermaid.config.ts", "eess-mermaid.config.js"];

type Format = OutputFormat;

fn refuse(message: &str) -> ! {
    eprintln!("eess-mermaid-native: not ported: {message}");
    std::process::exit(3);
}

fn file_finding(
    file: &str,
    rule: &str,
    id: &str,
    message: String,
    because: &str,
    suggestion: String,
) -> Violation {
    Violation {
        rule: rule.into(),
        rule_id: Some(id.into()),
        element: basename(file).to_string(),
        file: file.into(),
        line: 1,
        message,
        because: Some(because.into()),
        suggestion: Some(suggestion),
        bypass_filters: true,
        ..Default::default()
    }
}

struct Loaded {
    projects: Vec<(Value, Project)>,
    rules: Vec<Builder>,
}

/// One entry of the default export: a recorded rule, or a hand-written builder whose receipt is
/// known from the text of its `violations()` (the kernel's `hand_written`).
enum Builder {
    Rule(Box<Rule>),
    Fixed(CollectResult),
}

enum Load {
    Rules(Loaded),
    /// The loader's `ArchConfigError`, as its message.
    Misconfigured(String),
}

/// What the real process does on an error nobody catches, as far as it is reproduced: the
/// error's own lines on stderr and exit code 1. Node's source excerpt, stack frames and its
/// dump of the error object are not written.
fn crash(lines: &str) -> ! {
    eprintln!("{lines}");
    std::process::exit(1);
}

/// The loader's error for a default export that is not an array, named by what it is.
fn not_an_array(default: &Value, resolved: &str) -> Load {
    // a recorded call chain stands for what the call returns: a builder or a project is an object
    let got = match default["chain"].as_array().map(Vec::as_slice) {
        None => default["got"].as_str().unwrap_or_else(|| {
            refuse("the recorded plan's default export has no entries, chain or type")
        }),
        Some([first, ..])
            if first.get("args").is_some()
                && (first["name"] == "classes" || first["name"] == "diagram") =>
        {
            "object"
        }
        Some(_) => refuse(
            "the default export is a value of the eess packages whose type the recording does not carry",
        ),
    };
    Load::Misconfigured(format!(
        "Rule file \"{resolved}\": default export must be an array of rule builders, or a function returning one (got {got}). Add `export default [ …builders ]`."
    ))
}

fn load(file: &str, plans: &Path) -> Load {
    let plan_path = plans.join(format!("{}.plan.json", basename(file)));
    let plan: Value = match std::fs::read_to_string(&plan_path) {
        Ok(t) => serde_json::from_str(&t).unwrap_or_else(|e| {
            refuse(&format!(
                "the recorded plan for {file} at {} is not JSON: {e}",
                plan_path.display()
            ))
        }),
        Err(_) => refuse(&format!(
            "no recorded plan for {file} at {}; record it with harness/record.mjs",
            plan_path.display()
        )),
    };
    if let Some(message) = plan["crash"].as_str() {
        crash(message);
    }
    // every `diagram()` call, in the order the rule file makes them
    let mut projects: Vec<(Value, Project)> = Vec::new();
    let Some(diagrams) = plan["diagrams"].as_array() else {
        refuse("the recorded plan has no list of diagram() calls")
    };
    for call in diagrams {
        let Some(input) = call[0].as_str() else {
            refuse("diagram() was given something other than a string")
        };
        match load_diagram(input) {
            Ok(p) => projects.push((call.clone(), p)),
            Err(errors) => crash(&format!(
                "MermaidParseError: eess-mermaid parse failed:\n{}",
                errors.join("\n")
            )),
        }
    }
    let Some(resolved) = plan["resolved"].as_str() else {
        refuse("the recorded plan does not name the rule file it resolved")
    };
    let default = &plan["default"];
    let Some(entries) = default["entries"].as_array() else {
        return not_an_array(default, resolved);
    };
    let mut used = vec![false; projects.len()];
    let mut rules = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let not_builder = |got: &str| {
            Load::Misconfigured(format!(
                "Rule file \"{resolved}\": default export entry [{index}] is not a rule builder (got {got}). Every entry must be a builder that can report what it examined — e.g. `classes(diagram(…)).should()…`. An object with only a `check()` method cannot say what it examined, so it cannot be gated."
            ))
        };
        if let Some(got) = entry["got"].as_str() {
            return not_builder(got);
        }
        if entry["handRolled"] == true {
            // The CLI calls violations() and gates what it returns; the text says what that is, or not.
            let Some(text) = entry["sources"]["violations"].as_str() else {
                refuse(
                    "an entry of the default export is a hand-written object with a violations() function, and its text was not recorded",
                );
            };
            match eess_kernel::hand_written::receipt(
                text,
                std::fs::read_to_string(resolved).ok().as_deref(),
            ) {
                Ok(receipt) => rules.push(Builder::Fixed(receipt)),
                Err(why) => refuse(&format!(
                    "an entry of the default export is a hand-written builder: {why}"
                )),
            }
            continue;
        }
        let Some(chain) = entry["chain"].as_array() else {
            refuse("an entry of the default export was recorded with no call chain")
        };
        if chain.len() == 1 && chain[0]["name"] == "diagram" && chain[0].get("args").is_some() {
            return not_builder("object");
        }
        // which `diagram()` call a builder's project is: the same arguments; all calls with the
        // same arguments load the same text
        let project_of = |arg: &Value| -> Result<usize, Refused> {
            let c = arg["chain"]
                .as_array()
                .filter(|c| c.len() == 1 && c[0]["name"] == "diagram")
                .ok_or_else(|| {
                    Refused("classes() was given something other than diagram(…)".into())
                })?;
            projects
                .iter()
                .position(|p| p.0 == c[0]["args"])
                .ok_or_else(|| {
                    Refused("classes() names a diagram() call that was not recorded".into())
                })
        };
        match Rule::from_chain(chain, &project_of) {
            Ok(r) => {
                used[r.project] = true;
                rules.push(Builder::Rule(Box::new(r)));
            }
            Err(Refused(m)) => refuse(&why_refused(&json!(chain), &TYPESCRIPT, m)),
        }
    }
    Load::Rules(Loaded { projects, rules })
}

fn run_check(files: &[String], format: Format, plans: &Path, run: &Invocation) -> usize {
    let started = std::time::Instant::now();
    let mut session = Session::for_invocation(run);
    let mut tally = Reporting::default();
    for file in files {
        let loaded = match load(file, plans) {
            Load::Misconfigured(detail) => {
                let name = basename(file);
                let finding = file_finding(
                    file,
                    "rule file: misconfigured",
                    "cli/rule-file-misconfigured",
                    format!(
                        "{name} could not be loaded, so its rules enforced nothing in this run."
                    ),
                    "a rule file that cannot be loaded enforces nothing, and a silent skip is a green gate over an absent rule",
                    detail,
                );
                tally.file_finding(&mut session, finding, format, None);
                session.flush();
                continue;
            }
            Load::Rules(l) => l,
        };
        if loaded.rules.is_empty() {
            let name = basename(file);
            tally.file_finding(&mut session, file_finding(file, "rule file: contributed no rules", "cli/rule-file-contributed-no-rules", format!("{name} loaded but contributed no rules, so this run enforced nothing from it."), "a rule file that contributes no rules cannot fail, and a gate that cannot fail is worth less than no gate", "Export the builders you meant to check: `export default [ …builders ]`, or a function returning that array. A single un-arrayed builder is not accepted. If the file is deliberately empty, delete it rather than leaving a rule file that enforces nothing.".into()), format, None);
            session.flush();
            continue;
        }
        for builder in &loaded.rules {
            let receipt = match builder {
                Builder::Fixed(receipt) => receipt.clone(),
                Builder::Rule(rule) => {
                    match rule.violations(&loaded.projects[rule.project].1, &mut session) {
                        Ok(r) => r,
                        Err(Refused(m)) => refuse(&m),
                    }
                }
            };
            // What the kernel said on stderr while the rule ran.
            session.flush();
            tally.rule(&mut session, file, receipt, format, None);
            session.flush();
        }
    }
    tally.end(&mut session, format);
    session.flush();
    if format == Format::Terminal {
        let line = tally.line("eess-mermaid", files.len(), started.elapsed().as_millis());
        eprint!("{line}");
    }
    tally.count()
}

fn run_explain(files: &[String], markdown: bool, plans: &Path) {
    let mut rules: Vec<Value> = Vec::new();
    for file in files {
        match load(file, plans) {
            Load::Rules(l) => {
                for builder in &l.rules {
                    match builder {
                        Builder::Rule(rule) => rules.push(rule.describe()),
                        Builder::Fixed(_) => refuse(
                            "explain over a hand-written builder (its describe() is the rule file's own)",
                        ),
                    }
                }
            }
            Load::Misconfigured(m) => crash(&format!("ArchConfigError: {m}")),
        }
    }
    match explain_text(&rules, markdown) {
        Ok(text) => print!("{text}"),
        Err(reason) => refuse(&reason),
    }
}

/// eess-mermaid's `explain` over the descriptions its rules gave (`runExplain`), shared with
/// eess-mermaid's host (finding 5988): the table (`| ${r.id ?? ''} | …`), or `JSON.stringify({
/// rules }, null, 2)`, each with its line end. `Err`: a member the table writes that is not text.
pub fn explain_text(rules: &[Value], markdown: bool) -> Result<String, String> {
    if !markdown {
        let document = json!({ "rules": rules });
        return Ok(format!(
            "{}\n",
            eess_kernel::js_json::stringify(&document, "  ")?
        ));
    }
    let mut rows: Vec<String> = Vec::new();
    for r in rules {
        let mut cells: Vec<&str> = Vec::new();
        for key in ["id", "rule", "because", "suggestion"] {
            cells.push(match r.get(key) {
                None | Some(Value::Null) => "",
                Some(Value::String(s)) => s,
                Some(other) => {
                    return Err(format!(
                        "a description whose `{key}` is {other}, which explain does not write as text"
                    ));
                }
            });
        }
        rows.push(format!("| {} |", cells.join(" | ")));
    }
    Ok(format!(
        "| ID | Rule | Because | Suggestion |\n|---|---|---|---|\n{}\n",
        rows.join("\n")
    ))
}

/// The value of a string option given as its own argument. `parseArgs` throws when there is none
/// or when it starts with a dash (finding 5003); that error is not reproduced, so it is refused.
fn option_value(option: &str, value: Option<&String>) -> String {
    match value {
        Some(v) if !v.starts_with('-') => v.clone(),
        Some(v) => refuse(&format!(
            "{option} {v}: node's parseArgs throws on an option value that starts with a dash"
        )),
        None => refuse(&format!(
            "{option} without a value (node's parseArgs throws on it)"
        )),
    }
}

/// `eess-mermaid-native <args>…`, invoked as `run` says (its environment's `EESS_MERMAID_PLANS`
/// names the plans' folder).
pub fn run(args: &[String], run: &Invocation) -> i32 {
    let mut positionals: Vec<String> = Vec::new();
    let (mut format, mut plans, mut help, mut version, mut markdown, mut watch) = (
        None::<String>,
        run.var("EESS_MERMAID_PLANS").map(str::to_string),
        false,
        false,
        false,
        false,
    );
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        match a.as_str() {
            "--format" => {
                i += 1;
                format = Some(option_value("--format", args.get(i)));
            }
            "--plans" => {
                i += 1;
                plans = Some(option_value("--plans", args.get(i)));
            }
            "-h" | "--help" => help = true,
            "-v" | "--version" => version = true,
            "--markdown" => markdown = true,
            "-w" | "--watch" => watch = true,
            "--config" => refuse("--config: a config file is a module, read with JavaScript"),
            s if s.starts_with("--format=") => format = Some(s["--format=".len()..].to_string()),
            s if s.starts_with('-') && s.len() > 1 => refuse(&format!(
                "the option {s} (node's parseArgs throws on an unknown option)"
            )),
            _ => positionals.push(a.clone()),
        }
        i += 1;
    }
    let _ = std::io::stdout().flush();
    if version {
        println!("{VERSION}");
        return 0;
    }
    if help {
        println!("{HELP_TEXT}");
        return 0;
    }
    let Some(command) = positionals.first() else {
        eprintln!("Error: No command specified. Use --help for usage.");
        return 1;
    };
    if watch && command != "check" {
        eprintln!("Error: --watch is only supported with the check command.");
        return 1;
    }
    if watch {
        refuse("--watch: watching the files and running again is not ported");
    }
    if CONFIG_FILENAMES.iter().any(|n| Path::new(n).exists()) {
        refuse("a config file in the working directory: it is a module, read with JavaScript");
    }
    let files = &positionals[1..];
    let format = match format.as_deref().unwrap_or("auto") {
        "terminal" => Format::Terminal,
        "json" => Format::Json,
        "github" => Format::Github,
        _ => Format::detect(run),
    };
    let no_files = || {
        eprintln!(
            "Error: No rule files specified. Pass rule files as arguments or set them in eess-mermaid.config.ts."
        );
        1
    };
    let plans_dir = || {
        PathBuf::from(plans.clone().unwrap_or_else(|| {
            refuse("no plans directory: pass --plans <dir> or set EESS_MERMAID_PLANS")
        }))
    };
    match command.as_str() {
        "check" => {
            if files.is_empty() {
                return no_files();
            }
            if run_check(files, format, &plans_dir(), run) > 0 {
                1
            } else {
                0
            }
        }
        "explain" => {
            if files.is_empty() {
                return no_files();
            }
            run_explain(files, markdown, &plans_dir());
            0
        }
        other => {
            eprintln!("Error: Unknown command \"{other}\". Use --help for usage.");
            1
        }
    }
}
