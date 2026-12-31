//! `eess-ts-native check` and `baseline` (finding 4152): the command's whole request handling, from
//! its arguments to what it writes and the code it ends with. The command line reads its
//! arguments, runs [`command`], writes what it said and exits; a binding runs the same function.
//! Nothing here writes to a stream, exits, or reads the process (finding 4153): the working
//! directory and the environment are the [`Invocation`]'s, and the files named as arguments (the
//! plans and `--matchers`) are read through the reader the caller hands over.
//!
//!   check [--matchers file] <plan.json>...  →  the engine's findings as JSON (the harness reads this)
//!   check --format terminal|json|github|auto [--baseline file] [--changed] [--base branch]
//!         [--matchers file] <plan.json>...  →  what `eess-ts check` prints, and its exit code
//!   baseline [--output file] [--matchers file] <plan.json>...  →  what `eess-ts baseline` prints and writes
//!   check --fix [--apply] [--matchers file] <plan.json>...  →  what `eess-ts check --fix` prints, and its exit code
pub mod checker;
pub mod fix;
pub mod mocked;

use std::collections::HashMap;
use std::time::Instant;

use eess_kernel::Invocation;
use eess_kernel::fail::{Context, Fail};
use serde_json::Value;

use crate::loading::{Unused, key_value, load_held, unused_by_file};
use crate::{at_import, eval, presets, project, reader, rest};

/// Set on each check a `check --watch` runs (the command line's `cli/watch.rs`): a run that stops
/// on an error declines (exit 2), so that the watch ends with it instead of printing what eess-ts
/// would not.
pub const WATCH_RUN: &str = "EESS_TS_NATIVE_WATCH_RUN";

/// One write of the command, in the order it was made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    /// To stdout. A command line passes a failed write up as an error.
    Out(String),
    /// To stdout, from the run's report (what eess-ts writes through `process.stdout.write`, whose
    /// failure eess-ts ignores).
    Report(String),
    /// To stderr.
    Err(String),
}

/// What a run said, in order, and how it ended: its exit code, or the error it stopped on (which a
/// command line prints as `eess-ts-native: <error>` with exit 1).
pub struct Ran {
    pub said: Vec<Said>,
    pub end: Result<i32, Fail>,
}

impl Ran {
    /// Everything said to stdout, in order.
    pub fn stdout(&self) -> String {
        self.said
            .iter()
            .filter_map(|s| match s {
                Said::Out(t) | Said::Report(t) => Some(t.as_str()),
                Said::Err(_) => None,
            })
            .collect()
    }

    /// Everything said to stderr, in order.
    pub fn stderr(&self) -> String {
        self.said
            .iter()
            .filter_map(|s| match s {
                Said::Err(t) => Some(t.as_str()),
                _ => None,
            })
            .collect()
    }
}

/// What runs on one handle keep between them: the projects read, by working directory, what they
/// were read with and project key, each with its unused exports once a rule asked; and the projects
/// a preset discovered its rules in. A command line's run has its own.
#[derive(Default)]
pub struct Held {
    projects: HashMap<String, (project::Project, Option<Unused>)>,
    /// What each project's read depended on: a later run reads it again once it no longer holds
    /// (bug 0720).
    holdings: HashMap<String, crate::loading::Holding<()>>,
    discovered: HashMap<String, crate::loading::Holding<project::Project>>,
    /// The order in which each map's entries arrived, for [`Held::trim`].
    arrivals: [eess_kernel::bounded::Arrivals; 2],
    /// The command line's TypeScript checker, where the process names one ([`checker::CHECKER`]):
    /// the command line alone has it; a host answers type reads itself (`judgeWith`).
    pub checker: Option<String>,
}

impl Held {
    /// Keeps at most `cap` projects in each map, the earliest-read going first, and never one the
    /// last run read (finding 4164). A host's handle calls it between runs.
    pub fn trim(&mut self, cap: usize) {
        let [projects, discovered] = &mut self.arrivals;
        projects.trim(&mut self.projects, cap, |_| 1);
        discovered.trim(&mut self.discovered, cap, |_| 1);
        let kept = &self.projects;
        self.holdings.retain(|key, _| kept.contains_key(key));
    }
}

/// One entry of a rule file's default export.
enum Entry {
    Rule(usize),
    Fixed(eess_kernel::CollectResult),
    /// What its `violations()` threw (an entry a test's mock of the rule loader gave).
    Threw(crate::rule_file_findings::Thrown),
}

/// A rule file that calls a terminal while it loads (`….check()` at module scope), as its plan's
/// `terminalsAtImport` lists them: eess-ts runs that rule at import, and what it says then (the file
/// threw, or a finding of the rule run) a recording that does not run it cannot see (finding 2703).
/// `Some(reason)` for such a plan (`terminals`: its field); a plan that does not say is taken as one
/// that runs none.
pub fn runs_at_import(terminals: Option<&Value>) -> Option<String> {
    let called = terminals?.as_array()?;
    (!called.is_empty()).then(|| {
        let names: Vec<&str> = called.iter().filter_map(Value::as_str).collect();
        format!(
            "the rule file calls {} terminal(s) while it loads ({}), which eess-ts runs at import and the recording does not",
            called.len(),
            names.join(", ")
        )
    })
}

/// `eess-ts-native <name> <args>…` for `name` `check` or `baseline`, run as `run` says, the files its
/// arguments name read by `read`, with what `held` keeps.
pub fn command(
    name: &str,
    args: &[String],
    run: &Invocation,
    read: &dyn Fn(&str) -> std::io::Result<String>,
    held: &mut Held,
) -> Ran {
    let mut said = Vec::new();
    let end = judge(name, args, run, read, held, &mut said);
    Ran { said, end }
}

/// The session's writes, in its order (stdout, then stderr), taken out of it.
fn flush(session: &mut eess_kernel::Session, said: &mut Vec<Said>) {
    let (out, err) = session.take_streams();
    said.push(Said::Report(out));
    said.push(Said::Err(err));
}

/// The command's arguments, as eess-ts reads them; anything that is not an option is a plan file.
struct Options<'a> {
    plans: Vec<&'a String>,
    /// `--matchers`: the matchers a rule file wrote as functions, supplied as data.
    matchers: Option<&'a String>,
    format: Option<String>,
    baseline: Option<String>,
    changed: bool,
    base: String,
    output: String,
    fix: bool,
    apply: bool,
}

impl<'a> Options<'a> {
    fn of(args: &'a [String]) -> Options<'a> {
        let mut options = Options {
            plans: Vec::new(),
            matchers: None,
            format: None,
            baseline: None,
            changed: false,
            base: "main".to_string(),
            output: "arch-baseline.json".to_string(),
            fix: false,
            apply: false,
        };
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            match arg.as_str() {
                "--matchers" => options.matchers = rest.next(),
                "--format" => options.format = rest.next().cloned(),
                "--baseline" => options.baseline = rest.next().cloned(),
                "--changed" => options.changed = true,
                "--base" => options.base = rest.next().cloned().unwrap_or(options.base),
                "--output" => options.output = rest.next().cloned().unwrap_or(options.output),
                "--fix" => options.fix = true,
                "--apply" => options.apply = true,
                _ => options.plans.push(arg),
            }
        }
        options
    }
}

/// What the plans give: each rule file the command was given, in order, with its entries; the rules
/// this engine reads; and what it does not judge, with why.
#[derive(Default)]
struct Plans {
    /// The rule files in the order given, each as the real CLI was given it.
    rule_files: Vec<String>,
    /// Each rule file's default-export entries in order: a recorded rule (its index in `rules`), or
    /// a hand-written builder whose receipt is known from its text.
    entries_of: HashMap<String, Vec<Entry>>,
    /// A rule file whose loading threw (a test's mock of the rule loader rejected): what it threw.
    rejected_of: HashMap<String, crate::rule_file_findings::Thrown>,
    /// What each rule file wrote and recorded while it loaded (`validateOverrides`' lines, the
    /// presets it ran at import), taken into the run's session where the file is loaded.
    loading: HashMap<String, eess_kernel::Session>,
    /// A rule file whose import threw in a preset's call (finding 3703): what it threw.
    threw_at_import: HashMap<String, crate::rule_file_findings::Thrown>,
    /// A rule whose builder eess-ts's run throws judging, by its index in `rules`: what it threw,
    /// reported as eess-ts's command line reports it (finding 5859).
    threw_judging: HashMap<usize, crate::rule_file_findings::Thrown>,
    rules: Vec<eval::Rule>,
    /// `{ id, reason }` of each rule (or rule file) this engine does not judge.
    skipped: Vec<Value>,
}

impl Plans {
    /// A rule file accounted for with no entry of its own to judge.
    fn without_entries(&mut self, named: &str) {
        self.rule_files.push(named.to_string());
        self.entries_of.insert(named.to_string(), Vec::new());
    }

    /// A rule this engine reads, as the next entry of `entries`.
    fn rule(&mut self, entries: &mut Vec<Entry>, rule: eval::Rule) {
        entries.push(Entry::Rule(self.rules.len()));
        self.rules.push(rule);
    }

    fn skip(&mut self, id: &str, reason: String) {
        let mut skipped = serde_json::Map::new();
        skipped.insert("id".into(), id.into());
        skipped.insert("reason".into(), reason.into());
        self.skipped.push(Value::Object(skipped));
    }

    /// `id: reason` of each rule not judged, as the declining run lists them.
    fn skipped_lines(&self) -> Vec<String> {
        self.skipped
            .iter()
            .map(|s| {
                format!(
                    "{}: {}",
                    s["id"].as_str().unwrap_or_default(),
                    s["reason"].as_str().unwrap_or_default()
                )
            })
            .collect()
    }

    /// Each rule this engine cannot judge over its project (`cannot`, by rule), as not judged; `id:
    /// reason` of each, in order, as [`Plans::skipped_lines`] lists an early one (finding 5650).
    fn skip_late(&mut self, cannot: Vec<Option<String>>) -> Vec<String> {
        let mut late = Vec::new();
        for (i, reason) in cannot.into_iter().enumerate() {
            if let Some(reason) = reason {
                let id = self.rules[i].id.clone();
                late.push(format!("{id}: {reason}"));
                self.skip(&id, reason);
            }
        }
        late
    }

    /// Each rule file whose loading or a builder of which threw, as not judged.
    fn skip_throws(&mut self) {
        let threw: Vec<String> = self
            .entries_of
            .iter()
            .filter(|(_, entries)| entries.iter().any(|e| matches!(e, Entry::Threw(_))))
            .map(|(name, _)| name)
            .chain(self.rejected_of.keys())
            .cloned()
            .collect();
        for name in threw {
            self.skip(&name, "what the test's mock of the rule loader threw, outside check's and baseline's report, is not ported".to_string());
        }
    }
}

/// `--matchers`: the matchers a rule file wrote as functions, supplied as data by description.
struct Supplied {
    /// The file's text, which a held project is keyed by.
    text: Option<String>,
    /// Each description's number, in the order of the sorted descriptions.
    numbers: HashMap<String, usize>,
    /// Each matcher's clauses, by number.
    clauses: Vec<Vec<reader::Clause>>,
}

impl Supplied {
    fn read(
        file: Option<&String>,
        read: &dyn Fn(&str) -> std::io::Result<String>,
    ) -> Result<Supplied, Fail> {
        let text: Option<String> = file.map(|f| read(f).context("matchers file")).transpose()?;
        let supplied: HashMap<String, Vec<reader::Clause>> = text
            .as_deref()
            .map(|text| serde_json::from_str(text).context("matchers json"))
            .transpose()?
            .unwrap_or_default();
        let (numbers, clauses) = reader::numbered(supplied);
        Ok(Supplied {
            text,
            numbers,
            clauses,
        })
    }
}

/// What reading the plans needs beyond them.
struct Reading<'r> {
    run: &'r Invocation,
    /// Each matcher supplied as data, by its description: its number.
    sidecar: &'r HashMap<String, usize>,
    registry: &'r mut eval::Registry,
    /// The projects a preset discovered its rules in.
    discovered: &'r mut HashMap<String, crate::loading::Holding<project::Project>>,
    /// Whether the command prints eess-ts's report (`baseline`, a `--format`, `--fix`).
    cli: bool,
    /// `callerAggregates()`: `check` reports once for every rule file; `--fix` and `baseline` do not.
    aggregating: bool,
    said: &'r mut Vec<Said>,
}

/// Whether a plan's entries are still to be read after what it says of itself.
enum Seen {
    /// Read them: the default export's entries when a preset ran at import, else the plan's own.
    Entries(Option<Vec<Value>>),
    /// The rule file is accounted for.
    Done,
}

impl Reading<'_> {
    /// One plan file (`file`), the rule file it records.
    fn plan(&mut self, plans: &mut Plans, file: &str, plan: Value) -> Result<(), Fail> {
        // A rule file the recording could not load, that runs a rule while it loads, or whose
        // default export it could not see as an array (ts-cli-commands.mjs and ts-cli-tests.mjs
        // write these), is not one this engine judges.
        if let Value::Object(o) = &plan
            && mocked::is_mocked(o)
        {
            mocked_file(plans, file, o);
            return Ok(());
        }
        let at_import_entries = match &plan {
            Value::Object(o) => match self.seen(plans, file, o) {
                Seen::Entries(entries) => entries,
                Seen::Done => return Ok(()),
            },
            _ => None,
        };
        let ran_at_import = at_import_entries.is_some();
        // A plan is the rule file's entries, or `{ file, rules }`: the rule file as the CLI was
        // given it, and its entries.
        let (given, recorded) = match plan {
            Value::Array(entries) => (None, entries),
            Value::Object(mut o) => (
                o.get("file").and_then(Value::as_str).map(str::to_string),
                match at_import_entries {
                    Some(entries) => entries,
                    None => o
                        .remove("rules")
                        .and_then(|r| r.as_array().cloned())
                        .context("plan rules")?,
                },
            ),
            _ => return Err(Fail::new("plan json: neither an array nor { file, rules }")),
        };
        // The rule file is the plan's name without its suffix, as seen from here.
        let source = file.trim_end_matches(".plan.json");
        let name = given.unwrap_or_else(|| {
            std::path::Path::new(source)
                .file_name()
                .map_or(source.to_string(), |n| n.to_string_lossy().into_owned())
        });
        plans.rule_files.push(name.clone());
        let mut entries = Vec::new();
        for entry in &recorded {
            self.entry(plans, &mut entries, &name, entry, ran_at_import);
        }
        plans.entries_of.insert(name, entries);
        Ok(())
    }

    /// What a plan object says of its rule file before its entries: that it could not be recorded,
    /// that it runs terminals while it loads, that its default export is no array, or (a preset
    /// called without `report: 'builders'`) what its import did.
    fn seen(&mut self, plans: &mut Plans, file: &str, o: &serde_json::Map<String, Value>) -> Seen {
        let named = o.get("file").and_then(Value::as_str).unwrap_or(file);
        let mut at_import_entries = None;
        let mut unseen = match o.get("error") {
            Some(error) => Some(format!(
                "the rule file could not be recorded ({})",
                error.as_str().unwrap_or_default()
            )),
            None => match at_import::other_terminals(o) {
                Err(reason) => Some(reason),
                Ok(others) => runs_at_import(Some(&Value::Array(others))),
            },
        };
        // A preset called without `report: 'builders'` runs its rules while eess-ts imports the
        // file (finding 3703): run here as the import runs it. What the import then threw is said
        // by a report alone, not by the harness's findings.
        if unseen.is_none() && at_import::calls(o).is_some() {
            let loaded = if self.cli {
                at_import::load(o, self.aggregating, self.discovered, self.run)
            } else {
                Err("the rule file calls a preset without report: 'builders', which runs its rules while eess-ts imports the file; the findings per rule do not say what the import did".to_string())
            };
            match loaded {
                Err(reason) => unseen = Some(reason),
                Ok(load) => {
                    plans.loading.insert(named.to_string(), load.session);
                    if let Some(thrown) = load.threw {
                        plans.threw_at_import.insert(named.to_string(), thrown);
                        plans.without_entries(named);
                        return Seen::Done;
                    }
                    at_import_entries = Some(load.entries);
                }
            }
        }
        let unseen = unseen.or_else(|| {
            o.get("default").and_then(Value::as_str).filter(|s| *s != "array").map(|shape| format!(
                "the rule file's default export is a {shape}, not an array, which the recording cannot see into"
            ))
        });
        if let Some(reason) = unseen {
            plans.skip(named, reason);
            plans.without_entries(named);
            return Seen::Done;
        }
        Seen::Entries(at_import_entries)
    }

    /// One entry of rule file `name`'s default export: a builder written by hand, a preset's call,
    /// or a recorded rule.
    fn entry(
        &mut self,
        plans: &mut Plans,
        entries: &mut Vec<Entry>,
        name: &str,
        entry: &Value,
        ran_at_import: bool,
    ) {
        let id = entry["id"].as_str().unwrap_or(eval::NO_ID);
        let plan = &entry["plan"];
        // Where the recording says the entry came from, else the rule file.
        let rule_file = || entry["file"].as_str().unwrap_or(name).to_string();
        if plan["opaque"] == "object with functions" && plan["chain"].is_null() {
            // `{ violations: () => … }`: the CLI calls violations() and gates what it returns.
            let text = plan["sources"]["violations"].as_str();
            let known = match text {
                None => Err("an entry that is an object with functions but no violations() (not a rule builder); its loader error is not ported".to_string()),
                Some(text) => eess_kernel::hand_written::receipt(text, std::fs::read_to_string(self.run.path(name)).ok().as_deref()),
            };
            match known {
                Ok(receipt) => entries.push(Entry::Fixed(receipt)),
                Err(reason) => plans.skip(id, format!("a hand-written builder: {reason}")),
            }
            return;
        }
        // A preset's call (`...recommended(p, { report: 'builders' })`): the rules and findings
        // eess-ts builds from the same options, each an entry (finding 3700).
        if let Some(call) = presets::call_of(plan) {
            let expansion =
                call.and_then(|c| presets::expand_loading(&c, self.discovered, self.run));
            match expansion {
                Err(reason) => plans.skip(id, reason),
                Ok(x) if x.delivery != presets::Delivery::Builders => plans.skip(id, format!("{}() without report: 'builders' runs its rules while the rule file loads, which eess-ts does at import and this engine does not", x.preset.name())),
                // Which of two presets wrote first is not recorded.
                Ok(x) if ran_at_import && !x.warnings.is_empty() => plans.skip(id, format!("{}() writes while the rule file loads, as a preset it runs at import does, in an order the recording does not keep", x.preset.name())),
                Ok(x) => self.expanded(plans, entries, name, x, &rule_file()),
            }
            return;
        }
        match eval::rule_of(id, plan, self.sidecar, self.registry) {
            Ok(mut rule) => {
                rule.rule_file = rule_file();
                plans.rule(entries, rule);
            }
            Err(reason) => plans.skip(id, reason),
        }
    }

    /// A preset's expansion: what it wrote while the rule file loaded, then each rule or finding it
    /// built, as an entry of rule file `name` (the rules attributed to `rule_file`).
    fn expanded(
        &mut self,
        plans: &mut Plans,
        entries: &mut Vec<Entry>,
        name: &str,
        x: presets::Expansion,
        rule_file: &str,
    ) {
        // `validateOverrides` writes while the rule file loads.
        for line in &x.warnings {
            if self.cli {
                plans
                    .loading
                    .entry(name.to_string())
                    .or_insert_with(|| eess_kernel::Session::for_invocation(self.run))
                    .write_stderr(line);
            } else {
                self.said.push(Said::Err(format!("{line}\n")));
            }
        }
        for built in x.built {
            let plan = match built {
                presets::Built::Configuration(receipt) => {
                    entries.push(Entry::Fixed(receipt));
                    continue;
                }
                presets::Built::Rule(plan) => plan,
            };
            let id = presets::rule_id(&plan);
            match eval::rule_of(&id, &plan, self.sidecar, self.registry) {
                Ok(mut rule) => {
                    rule.rule_file = rule_file.to_string();
                    plans.rule(entries, rule);
                }
                Err(reason) => plans.skip(&id, reason),
            }
        }
    }
}

/// What a test's mock of the rule loader answered for a plan's rule file: what its loading threw,
/// or each entry's receipt or throw.
fn mocked_file(plans: &mut Plans, file: &str, o: &serde_json::Map<String, Value>) {
    let named = o
        .get("file")
        .and_then(Value::as_str)
        .unwrap_or(file)
        .to_string();
    plans.rule_files.push(named.clone());
    let mut entries = Vec::new();
    let found = match o.get("rejected") {
        Some(t) => mocked::thrown(t).map(|t| {
            plans.rejected_of.insert(named.clone(), t);
        }),
        None => o
            .get("rules")
            .and_then(Value::as_array)
            .ok_or("a mocked rule file with no entries".to_string())
            .and_then(|list| {
                for entry in list {
                    entries.push(match mocked::violations(&entry["mocked"])? {
                        mocked::Ran::Returned(receipt) => Entry::Fixed(receipt),
                        mocked::Ran::Threw(thrown) => Entry::Threw(thrown),
                    });
                }
                Ok(())
            }),
    };
    if let Err(reason) = found {
        plans.skip(
            &named,
            format!("the test's mock of the rule loader: {reason}"),
        );
    }
    plans.entries_of.insert(named, entries);
}

/// The report's format: `--format`'s, else what the run's environment detects; `None` (with the
/// error said) for a format `check` does not have.
fn output_format(
    given: Option<&str>,
    run: &Invocation,
    said: &mut Vec<Said>,
) -> Option<eess_kernel::report::OutputFormat> {
    let Some(given) = given else {
        return Some(eess_kernel::report::OutputFormat::detect(run));
    };
    let format = eess_kernel::report::OutputFormat::parse(given, run);
    if format.is_none() {
        said.push(Said::Err(format!(
            "Error: --format '{given}' is not valid for 'check'. Valid values: terminal, json, github, auto.\n"
        )));
    }
    format
}

/// `eess-ts-native: N rule(s) this engine does not judge, so no report is printed:`, then a line for
/// each: a report that leaves rules out is not the report.
fn not_judged(said: &mut Vec<Said>, lines: &[String]) {
    said.push(Said::Err(format!(
        "eess-ts-native: {} rule(s) this engine does not judge, so no report is printed:\n",
        lines.len()
    )));
    for line in lines {
        said.push(Said::Err(format!("  - {line}\n")));
    }
}

fn judge(
    command: &str,
    args: &[String],
    run: &Invocation,
    read: &dyn Fn(&str) -> std::io::Result<String>,
    held: &mut Held,
    said: &mut Vec<Said>,
) -> Result<i32, Fail> {
    let started = Instant::now();
    let options = Options::of(args);
    // `--fix` is a command line's alone; `--apply` without it changes nothing.
    let fix = options.fix && command == "check";
    let cli = command == "baseline" || options.format.is_some() || fix;
    let Some(format) = output_format(options.format.as_deref(), run, said) else {
        return Ok(1);
    };
    // eess-ts's `requireRuleFiles`, also when no --format asks for its report.
    if options.plans.is_empty() {
        said.push(Said::Err(format!(
            "{}\n",
            eess_kernel::cli::no_rule_files("eess-ts.config.ts")
        )));
        return Ok(1);
    }
    let supplied = Supplied::read(options.matchers, read)?;
    let mut registry = eval::Registry::new(supplied.clauses.len());
    // A TypeScript checker the run names answers the types a rule reads (`checker::CHECKER`).
    let mut checker = checker::Checker::of(held.checker.as_deref(), &run.cwd);
    registry.functions.checker = checker.is_some();
    // What the projects are read with: the matchers and the rules that number them (a handle reads
    // a project again for another run's).
    let mut reading = format!(
        "{}\u{0}{}",
        run.cwd,
        supplied.text.as_deref().unwrap_or_default()
    );
    let mut plans = Plans::default();
    let mut plan_reader = Reading {
        run,
        sidecar: &supplied.numbers,
        registry: &mut registry,
        discovered: &mut held.discovered,
        cli,
        aggregating: command == "check" && !fix,
        said: &mut *said,
    };
    for file in &options.plans {
        let text = read(file).context("plan file")?;
        let plan: Value = serde_json::from_str(&text).context("plan json")?;
        reading.push('\u{0}');
        reading.push_str(&text);
        plan_reader.plan(&mut plans, file, plan)?;
    }
    // What a rule file's loading or a builder threw is said by check's and baseline's report
    // alone: `--fix` (runFix) and the harness's findings are not ported over it.
    if !cli || fix {
        plans.skip_throws();
    }
    if cli && !plans.skipped.is_empty() {
        not_judged(said, &plans.skipped_lines());
        return Ok(2);
    }
    let mut matchers = reader::Matchers::with(&supplied.clauses, registry.builtins)?;
    matchers.2 = registry.functions.list;
    let read_rules = started.elapsed();
    // Each rule's project, by its key, as held: read once with this run's matchers.
    let held_key = |rule: &eval::Rule| format!("{reading}\u{0}{}", eval::project_key(rule));
    let keys = load_projects(
        &plans.rules,
        &held_key,
        (&mut held.projects, &mut held.holdings),
        &matchers,
        run,
    )?;
    let loaded = started.elapsed();
    let projects = &held.projects;
    let none = HashMap::new();
    let worlds: HashMap<&str, rest::World> = keys
        .iter()
        .filter_map(|key| {
            let (project, _) = projects.get(key)?;
            Some((key.as_str(), rest::World::new(project)))
        })
        .collect();
    let judged_on = |rule: &eval::Rule| -> Result<_, Fail> {
        let key = held_key(rule);
        let (project, exports) = projects
            .get(&key)
            .context("a project that was not loaded")?;
        let world = worlds
            .get(key.as_str())
            .context("a project that was not loaded")?;
        Ok((project, exports, world))
    };
    // A rule whose answer turns on a function, now that its project is known: not judged.
    let mut cannot: Vec<Option<String>> = Vec::new();
    let mut threw_judging = Vec::new();
    for (i, rule) in plans.rules.iter().enumerate() {
        let (project, exports, world) = judged_on(rule)?;
        let mut why = eval::cannot_judge(rule, project, world);
        // What the rule reads of types, asked of the checker before it is judged.
        if why.is_none()
            && eval::needs_host(rule)
            && let Some(checker) = checker.as_mut()
        {
            why = checker
                .answer(rule, project, world, exports.as_ref().unwrap_or(&none))
                .err();
        }
        // A rule the engine refuses by name when judged (finding 5560): judged ahead on a world
        // and a session of its own; reported as a rule file that could not be evaluated, its
        // other builders judged, as a thrown `ArchConfigError` is; `--fix` is not ported over it.
        if why.is_none() && eval::may_throw(rule) {
            let own = rest::World::new(project);
            let mut scratch = eess_kernel::Session::for_invocation(run);
            let warned = eval::broad_warned(rule);
            eval::evaluate(
                rule,
                project,
                &own,
                exports.as_ref().unwrap_or(&none),
                &mut scratch,
            );
            eval::set_broad_warned(rule, &warned);
            why = match own.thrown.get() {
                Some(crate::rest::Thrown {
                    message,
                    subject: Some(subject),
                    ..
                }) if !fix => {
                    threw_judging.push((
                        i,
                        crate::rule_file_findings::Thrown::ConfigError {
                            subject: (*subject).to_string(),
                            message: (*message).to_string(),
                            cause: None,
                        },
                    ));
                    None
                }
                thrown => thrown.map(eval::thrown_by_stock),
            };
        }
        cannot.push(why);
    }
    drop(checker);
    plans.threw_judging.extend(threw_judging);
    let is_late: Vec<bool> = cannot.iter().map(Option::is_some).collect();
    let late = plans.skip_late(cannot);
    if cli && !late.is_empty() {
        not_judged(said, &late);
        return Ok(2);
    }
    let mut session = eess_kernel::Session::for_invocation(run);
    let mut evaluate =
        |rule: &eval::Rule, session: &mut eess_kernel::Session| -> Result<eval::Outcome, Fail> {
            let (project, exports, world) = judged_on(rule)?;
            let judged = eval::evaluate(
                rule,
                project,
                world,
                exports.as_ref().unwrap_or(&none),
                session,
            );
            Ok(world.followed_all(Ok(judged))?)
        };
    if cli {
        let ending = Ending {
            command,
            options: &options,
            format,
            fix,
            watched: run.var(WATCH_RUN).is_some(),
            started,
            run,
        };
        return report(&ending, &mut plans, &mut session, &mut evaluate, said);
    }
    // What the harness reads: each finding of the rules judged, as JSON.
    let rules: Vec<&eval::Rule> = plans
        .rules
        .iter()
        .zip(&is_late)
        .filter(|(_, l)| !**l)
        .map(|(r, _)| r)
        .collect();
    let findings = findings_of(&rules, &plans, &mut session, &mut evaluate)?;
    let suppressed: Vec<Value> = session
        .comment_suppressions()
        .iter()
        .map(|s| serde_json::json!({ "ruleId": s.rule_id, "file": s.file }))
        .collect();
    let judged = started.elapsed();
    let files: usize = keys
        .iter()
        .filter_map(|key| projects.get(key))
        .map(|(p, _)| p.files.len())
        .sum();
    let answer = serde_json::json!({
        "findings": findings,
        "commentSuppressed": suppressed,
        "judged": rules.iter().map(|r| r.id.clone()).collect::<Vec<_>>(),
        "skipped": plans.skipped,
        "files": files,
        "ms": { "rules": read_rules.as_secs_f64() * 1e3, "projects": (loaded - read_rules).as_secs_f64() * 1e3, "judging": (judged - loaded).as_secs_f64() * 1e3 },
    });
    said.push(Said::Out(answer.to_string()));
    Ok(0)
}

/// Each finding of the rules, as `check --format json` writes one, attributed to its rule file.
fn findings_of(
    rules: &[&eval::Rule],
    plans: &Plans,
    session: &mut eess_kernel::Session,
    evaluate: &mut Evaluate,
) -> Result<Vec<Value>, Fail> {
    let mut findings: Vec<Value> = Vec::new();
    for rule in rules {
        // A builder that throws judging is what eess-ts's command line makes of it (finding 5859).
        let threw = plans
            .rules
            .iter()
            .position(|r| std::ptr::eq(r, *rule))
            .and_then(|i| plans.threw_judging.get(&i));
        let outcome = evaluate(rule, session)?;
        let violations = match threw {
            Some(thrown) => crate::rule_file_findings::failure_or_violations(
                &rule.rule_file,
                thrown,
                plans.rule_files.len() as f64,
            ),
            None => outcome.receipt.violations,
        };
        let attributed = eess_kernel::cli::attribute_to_rule_file(violations, &rule.rule_file);
        findings.extend(
            attributed
                .iter()
                .map(eess_kernel::format_json::json_violation),
        );
    }
    Ok(findings)
}

/// A run's projects by key, each with its unused exports once a rule asked.
type HeldProjects = HashMap<String, (project::Project, Option<Unused>)>;

/// What each of a run's projects depended on, by key.
type Holdings = HashMap<String, crate::loading::Holding<()>>;

/// Each rule's project read once with this run's matchers, kept in `held` by its key (`held_key`),
/// with its unused exports where a rule asks; the keys, in the rules' order. A project an earlier
/// run read is used only while its read holds, checked once a run (bug 0720).
fn load_projects(
    rules: &[eval::Rule],
    held_key: &dyn Fn(&eval::Rule) -> String,
    (held, holdings): (&mut HeldProjects, &mut Holdings),
    matchers: &reader::Matchers,
    run: &Invocation,
) -> Result<Vec<String>, Fail> {
    let mut keys: Vec<String> = Vec::new();
    for rule in rules {
        let key = held_key(rule);
        if !keys.contains(&key) {
            if held.contains_key(&key)
                && !holdings
                    .get(&key)
                    .is_none_or(crate::loading::Holding::holds)
            {
                held.remove(&key);
                holdings.remove(&key);
            }
            if !held.contains_key(&key) {
                let value = key_value(eval::project_key(rule));
                let (project, holding) = load_held(&value, matchers, &run.cwd)?.split();
                held.insert(key.clone(), (project, None));
                holdings.insert(key.clone(), holding);
            }
            keys.push(key);
        }
    }
    // The unused exports of a project, worked out once, for the rules that ask.
    for rule in rules {
        if eval::needs_exports(rule)
            && let Some((project, exports)) = held.get_mut(&held_key(rule))
            && exports.is_none()
        {
            *exports = Some(unused_by_file(project));
        }
    }
    Ok(keys)
}

/// How a command that prints eess-ts's report ends: which command, with what options.
struct Ending<'a> {
    command: &'a str,
    options: &'a Options<'a>,
    format: eess_kernel::report::OutputFormat,
    fix: bool,
    /// Run by `check --watch`.
    watched: bool,
    started: Instant,
    run: &'a Invocation,
}

/// A rule judged, its outcome.
type Evaluate<'e> =
    dyn FnMut(&eval::Rule, &mut eess_kernel::Session) -> Result<eval::Outcome, Fail> + 'e;

/// `check --format`, `check --fix` and `baseline`: eess-ts's report of the rule files, and the code
/// it ends with.
fn report(
    ending: &Ending,
    plans: &mut Plans,
    session: &mut eess_kernel::Session,
    evaluate: &mut Evaluate,
    said: &mut Vec<Said>,
) -> Result<i32, Fail> {
    use eess_kernel::cli::RuleFile;
    let command = ending.command;
    let options = ending.options;
    // A baseline knows a finding by its identity: a run that writes or applies one, over a body
    // match this engine cannot name as eess-ts does, is declined before anything is written
    // (finding 3925).
    if command == "baseline" || options.baseline.is_some() {
        let count = unnamed_matches(plans, evaluate, ending.run)?;
        if count > 0 {
            said.push(Said::Err(format!(
                "eess-ts-native: {count} finding(s) of a body match this engine cannot name as eess-ts does (finding 3925): a baseline keys them by that name, so this run, which {} a baseline, is declined\n",
                if command == "baseline" {
                    "writes"
                } else {
                    "applies"
                }
            )));
            return Ok(2);
        }
    }
    let code = if ending.fix {
        // No builder threw (declined above): every builder has its receipt. A file whose import
        // threw is what that made of it.
        let mut files: fix::Files = Vec::new();
        for name in &plans.rule_files {
            let loaded = plans.loading.remove(name);
            let found = match per_file(plans, session, evaluate, name, false, loaded)? {
                RuleFile::Loaded(builders) => {
                    Ok(builders.into_iter().filter_map(Result::ok).collect())
                }
                RuleFile::Failed(found) => Err(found),
            };
            files.push((name.clone(), found));
        }
        fix::run(session, files, options.apply)
    } else if command == "baseline" {
        let mut files: Vec<(String, RuleFile)> = Vec::new();
        for name in &plans.rule_files {
            let loaded = plans.loading.remove(name);
            files.push((
                name.clone(),
                per_file(plans, session, evaluate, name, false, loaded)?,
            ));
        }
        eess_kernel::cli::run_baseline_found(session, "eess-ts", files, &options.output)
    } else {
        match eess_kernel::cli::Check::begin(
            session,
            "eess-ts",
            ending.format,
            options.baseline.as_deref(),
            options.changed.then_some(options.base.as_str()),
        ) {
            // Under `check --watch` eess-ts swallows this on the first run and prints the message
            // alone after: not ported, so the watch declines.
            Err(error) if ending.watched => {
                said.push(Said::Err(format!(
                    "eess-ts-native: under --watch, a check that stops before its report ({error}) is not ported\n"
                )));
                return Ok(2);
            }
            Err(error) => {
                flush(session, said);
                said.push(Said::Err(format!("{error}\n")));
                return Ok(1);
            }
            Ok(mut check) => {
                for name in &plans.rule_files {
                    let loaded = plans.loading.remove(name);
                    let found = per_file(plans, session, evaluate, name, true, loaded)?;
                    check.found(session, name, found);
                }
                check.finish(session, ending.started.elapsed().as_millis())
            }
        }
    };
    flush(session, said);
    Ok(code)
}

/// How many findings of a body match this engine cannot name as eess-ts does, over a scratch run
/// of every rule; what that run writes is thrown away, so a matcher's warning it wrote is still to
/// be written by the run that counts.
fn unnamed_matches(
    plans: &Plans,
    evaluate: &mut Evaluate,
    run: &Invocation,
) -> Result<usize, Fail> {
    use std::sync::atomic::Ordering;
    let rules = &plans.rules;
    let unnamed = &crate::match_identity::UNNAMED;
    unnamed.store(0, Ordering::Relaxed);
    let mut scratch = eess_kernel::Session::for_invocation(run);
    let warned: Vec<Vec<bool>> = rules.iter().map(eval::broad_warned).collect();
    // A builder that throws judging has no finding to name: it is not judged (finding 5859).
    for (i, rule) in rules.iter().enumerate() {
        if !plans.threw_judging.contains_key(&i) {
            evaluate(rule, &mut scratch)?;
        }
    }
    for (rule, was) in rules.iter().zip(&warned) {
        eval::set_broad_warned(rule, was);
    }
    Ok(unnamed.load(Ordering::Relaxed))
}

/// The entries of one rule file, in the file's order; every entry is one builder. A file whose
/// loading threw is that (`failureOrViolations`, and in `check` for a thrown terminal
/// `ruleFileTruncated`); a builder that threw is what it threw. What the file wrote and recorded
/// while it loaded (`loaded`) comes first.
fn per_file(
    plans: &Plans,
    session: &mut eess_kernel::Session,
    evaluate: &mut Evaluate,
    name: &str,
    truncated: bool,
    loaded: Option<eess_kernel::Session>,
) -> Result<eess_kernel::cli::RuleFile, Fail> {
    use crate::rule_file_findings::{EESS_TS, failure_or_violations};
    use eess_kernel::cli::RuleFile;
    use eess_kernel::rule_file::{Filters, Met};
    let total = plans.rule_files.len() as f64;
    if let Some(loaded) = loaded {
        session.append(loaded);
    }
    if let Some(thrown) = plans
        .rejected_of
        .get(name)
        .or_else(|| plans.threw_at_import.get(name))
    {
        // A `check` says that the file stopped there: the kernel's composition of a load that
        // threw, of a file that printed nothing a filter of this run would have read.
        let found = if truncated {
            let met = Met::at_first_line(name, total);
            EESS_TS.load_threw(&met, thrown, false, &Filters::default())
        } else {
            failure_or_violations(name, thrown, total)
        };
        return Ok(RuleFile::Failed(found));
    }
    let mut builders = Vec::new();
    for e in plans
        .entries_of
        .get(name)
        .context("a rule file that was not read")?
    {
        builders.push(match e {
            Entry::Rule(i) => match plans.threw_judging.get(i) {
                // What the builder wrote before it threw (a matcher's warning) is written.
                Some(thrown) => {
                    evaluate(&plans.rules[*i], session)?;
                    Err(failure_or_violations(name, thrown, total))
                }
                None => Ok(evaluate(&plans.rules[*i], session)?.receipt),
            },
            Entry::Fixed(receipt) => Ok(receipt.clone()),
            Entry::Threw(thrown) => Err(failure_or_violations(name, thrown, total)),
        });
    }
    Ok(RuleFile::Loaded(builders))
}
