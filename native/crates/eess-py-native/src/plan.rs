//! An eess-py rule as the host's builder records it (`eess-plan/1`; spike 0695): the chain
//! `<subject>(project({ root, scriptDirs, ignore }))` and every step after it, read into the rule
//! this crate judges, and the answers the seam gives for it. The steps every builder shares are the
//! kernel's to read (`eess_kernel::recorded_rule::read_rule_steps`); eess-py's own are in [`STEPS`],
//! the one table of which subject reads which step. A subject, step, option or value this crate
//! does not read, a step on a subject that does not read it, and one not judged yet are each refused
//! by name (ADR-025 clause 5), saying what to write or which task judges it.
use serde::Serialize;
use serde_json::{Value, json};

use eess_kernel::collect_result::{CollectResult, Evidence};
use eess_kernel::glob::Glob;
use eess_kernel::recorded_rule::{
    RuleStep, RuleSteps, Stopped, described_answer, read_rule_steps, receipt_answer, stopped_answer,
};
use eess_kernel::terminal::{self, TerminalRule};

use crate::PyVersion;
use crate::project::{self, Project, ProjectCall, Read};
use crate::resolve::Root;

/// The subjects, as a plan names them, with the task of plan 0686 that judges each (`None`: judged).
pub const SUBJECTS: &[(&str, Option<u32>)] = &[
    ("functions", Some(33)),
    ("modules", None),
    ("calls", Some(39)),
    ("references", Some(39)),
    ("exceptHandlers", Some(40)),
    ("variables", Some(41)),
    ("comments", Some(41)),
];

/// Whether a step selects (before `.should()`) or asserts (after it), or declares something of the
/// rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Filter,
    Condition,
    Declaration,
}

/// What a step takes, as the plan writes it: the step table's one statement of a step's
/// arguments, which the reader reads them by (the architecture review of tasks 30 to 32; ADR-027
/// clause 2's typed parameter list).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Args {
    /// Nothing.
    None,
    /// One glob, matched against a path from the project's root (`!` negates it).
    Glob,
    /// One or more names, as texts (`notCall('os.getenv')`, `expectMissing('x')`).
    Names,
    /// One made value: `files(…)`, `modulesNamed(…)`, `stdlib()`, `thirdParty()`.
    MadeValue,
    /// At most one options object, each key absent when not given.
    Options,
}

/// One of eess-py's own steps: its name as the plan writes it (TypeScript's spelling, ADR-027
/// clause 2), its kind, the subjects that read it, what it takes, and the subjects it is judged on
/// now, beside the task of plan 0686 that judges it on the rest. The first four are eess-py's API,
/// which task 81's description must equal; the last two are the build's progress, which it does
/// not (`steps.json` writes them apart).
#[derive(Clone, Copy, Debug)]
pub struct StepDef {
    pub name: &'static str,
    pub kind: Kind,
    pub subjects: &'static [&'static str],
    pub args: Args,
    pub judged_on: &'static [&'static str],
    pub task: u32,
}

const ALL: &[&str] = &[
    "functions",
    "modules",
    "calls",
    "references",
    "exceptHandlers",
    "variables",
    "comments",
];

/// eess-py's steps (spike 0695, point 5): the one table of which subject reads which step. A test
/// writes it out as data (`steps.json`), which task 81's description must equal.
pub const STEPS: &[StepDef] = &[
    StepDef {
        name: "resideIn",
        kind: Kind::Filter,
        subjects: ALL,
        args: Args::Glob,
        judged_on: &["modules"],
        task: 35,
    },
    StepDef {
        name: "doNotResideIn",
        kind: Kind::Filter,
        subjects: ALL,
        args: Args::Glob,
        judged_on: &["modules"],
        task: 35,
    },
    StepDef {
        name: "arePublic",
        kind: Kind::Filter,
        subjects: &["functions", "variables"],
        args: Args::None,
        judged_on: &[],
        task: 35,
    },
    StepDef {
        name: "areMethods",
        kind: Kind::Filter,
        subjects: &["functions"],
        args: Args::None,
        judged_on: &[],
        task: 35,
    },
    StepDef {
        name: "areAsync",
        kind: Kind::Filter,
        subjects: &["functions"],
        args: Args::None,
        judged_on: &[],
        task: 35,
    },
    StepDef {
        name: "haveDecorator",
        kind: Kind::Filter,
        subjects: &["functions"],
        args: Args::Names,
        judged_on: &[],
        task: 35,
    },
    StepDef {
        name: "areClassFields",
        kind: Kind::Filter,
        subjects: &["variables"],
        args: Args::None,
        judged_on: &[],
        task: 35,
    },
    StepDef {
        name: "catchBroadly",
        kind: Kind::Filter,
        subjects: &["exceptHandlers"],
        args: Args::None,
        judged_on: &[],
        task: 40,
    },
    StepDef {
        name: "areTypeIgnores",
        kind: Kind::Filter,
        subjects: &["comments"],
        args: Args::None,
        judged_on: &[],
        task: 41,
    },
    StepDef {
        name: "haveTypeHints",
        kind: Kind::Condition,
        subjects: &["functions", "variables"],
        args: Args::Options,
        judged_on: &[],
        task: 33,
    },
    StepDef {
        name: "notHaveTypeHints",
        kind: Kind::Condition,
        subjects: &["functions", "variables"],
        args: Args::Options,
        judged_on: &[],
        task: 33,
    },
    StepDef {
        name: "notImport",
        kind: Kind::Condition,
        subjects: &["modules"],
        args: Args::MadeValue,
        judged_on: &[],
        task: 36,
    },
    StepDef {
        name: "onlyImport",
        kind: Kind::Condition,
        subjects: &["modules"],
        args: Args::MadeValue,
        judged_on: &[],
        task: 36,
    },
    StepDef {
        name: "beFreeOfCycles",
        kind: Kind::Condition,
        subjects: &["modules"],
        args: Args::Options,
        judged_on: &[],
        task: 38,
    },
    StepDef {
        name: "notCall",
        kind: Kind::Condition,
        subjects: &["calls"],
        args: Args::Names,
        judged_on: &[],
        task: 39,
    },
    StepDef {
        name: "notRead",
        kind: Kind::Condition,
        subjects: &["references"],
        args: Args::Names,
        judged_on: &[],
        task: 39,
    },
    StepDef {
        name: "notBeSilent",
        kind: Kind::Condition,
        subjects: &["exceptHandlers"],
        args: Args::None,
        judged_on: &[],
        task: 40,
    },
    StepDef {
        name: "haveAReason",
        kind: Kind::Condition,
        subjects: &["comments"],
        args: Args::None,
        judged_on: &[],
        task: 41,
    },
    StepDef {
        name: "expectMissing",
        kind: Kind::Declaration,
        subjects: &["modules"],
        args: Args::Names,
        judged_on: &[],
        task: 36,
    },
];

/// A step's arguments, read by its [`Args`].
#[derive(Clone, Debug, PartialEq)]
pub enum PyArgs {
    None,
    Glob(String),
    Names(Vec<String>),
    MadeValue(Value),
    Options(Option<serde_json::Map<String, Value>>),
}

/// A step of eess-py's own, as read: its definition and its arguments.
#[derive(Clone, Debug, PartialEq)]
pub struct PyStep {
    pub name: &'static str,
    pub kind: Kind,
    pub args: PyArgs,
}

/// A rule read off its plan: the subject, the project it reads, and its steps.
#[derive(Clone, Debug, PartialEq)]
pub struct PyRule {
    pub subject: &'static str,
    pub project: ProjectCall,
    pub steps: RuleSteps<PyStep>,
}

/// `camelCase` as the words a rule's sentence reads: `doNotResideIn` is `do not reside in`.
fn words(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push(' ');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

impl PyStep {
    fn describe(&self) -> String {
        match &self.args {
            PyArgs::Glob(glob) => format!("{} '{glob}'", words(self.name)),
            PyArgs::Names(names) => format!(
                "{} {}",
                words(self.name),
                names
                    .iter()
                    .map(|n| format!("'{n}'"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            PyArgs::None | PyArgs::MadeValue(_) | PyArgs::Options(_) => words(self.name),
        }
    }
}

/// A step's arguments read by what the table says it takes, or refused by name.
fn read_args(name: &str, takes: Args, args: &[Value]) -> Result<PyArgs, String> {
    let given = || Value::from(args.to_vec());
    match (takes, args) {
        (Args::None, []) => Ok(PyArgs::None),
        (Args::None, _) => Err(format!("{name}() takes nothing; it was given {}", given())),
        (Args::Glob, [Value::String(glob)]) => {
            Glob::negatable(glob, false).map_err(|e| format!("{name}({glob:?}): {e}"))?;
            Ok(PyArgs::Glob(glob.clone()))
        }
        (Args::Glob, _) => Err(format!(
            "{name}() takes one glob, a text; it was given {}",
            given()
        )),
        (Args::Names, [_, ..]) => args
            .iter()
            .map(|a| a.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .map(PyArgs::Names)
            .ok_or_else(|| format!("{name}() takes names, as texts; it was given {}", given())),
        (Args::Names, []) => Err(format!("{name}() takes at least one name")),
        (Args::MadeValue, [value]) if value["chain"].is_array() => {
            Ok(PyArgs::MadeValue(value.clone()))
        }
        (Args::MadeValue, _) => Err(format!(
            "{name}() takes one of files(), modulesNamed(), stdlib() or thirdParty(); it was given {}",
            given()
        )),
        (Args::Options, []) => Ok(PyArgs::Options(None)),
        (Args::Options, [Value::Object(options)]) => Ok(PyArgs::Options(Some(options.clone()))),
        (Args::Options, _) => Err(format!(
            "{name}() takes at most one options object; it was given {}",
            given()
        )),
    }
}

/// One of eess-py's steps on `subject`, read or refused by name.
fn read_step(subject: &'static str, name: &str, args: &[Value]) -> Result<PyStep, String> {
    if name == "satisfy" {
        return Err(
            "satisfy() hands eess-py a function the caller wrote, which is not judged yet: a hand-written function over a Python element is plan 0686's task 58".to_owned(),
        );
    }
    let Some(def) = STEPS.iter().find(|d| d.name == name) else {
        return Err(format!("the builder step `{name}()` is not eess-py's"));
    };
    if !def.subjects.contains(&subject) {
        let readers = def
            .subjects
            .iter()
            .map(|s| format!("{s}()"))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!("{name}() reads on {readers}, not on {subject}()"));
    }
    // What the step takes is read before whether it is judged, so a step written wrong is refused
    // for what it was given whether or not it is judged yet.
    let args = read_args(name, def.args, args)?;
    if !def.judged_on.contains(&subject) {
        return Err(format!(
            "{name}() on {subject}() is not judged yet: plan 0686's task {} judges it",
            def.task
        ));
    }
    Ok(PyStep {
        name: def.name,
        kind: def.kind,
        args,
    })
}

/// eess-py's `.excluding()` takes texts until plan 0686's task 80 settles how a plan writes a
/// pattern (ADR-027 clause 4): a pattern (an object) is refused here, naming that task, before the
/// kernel's reader sees it; any other value that is not a text, `null` among them, is the kernel's
/// to refuse, as a never rather than a not-yet.
fn excluding_texts(steps: &[Value]) -> Result<(), String> {
    for step in steps.iter().filter(|s| s["name"] == "excluding") {
        if let Some(pattern) = step["args"]
            .as_array()
            .and_then(|args| args.iter().find(|a| a.is_object()))
        {
            return Err(format!(
                "excluding() was given {pattern}, which is not a text: eess-py waives by text until plan 0686's task 80 settles how a plan writes a pattern (ADR-027 clause 4)"
            ));
        }
    }
    Ok(())
}

/// The rule a chain writes: its subject, the `project()` it reads, and every step after it.
pub fn read(chain: &[Value]) -> Result<PyRule, String> {
    let (head, steps) = chain.split_first().ok_or("an empty chain")?;
    let name = head["name"].as_str().unwrap_or_default();
    let Some(&(subject, task)) = SUBJECTS.iter().find(|(s, _)| *s == name) else {
        let subjects = SUBJECTS
            .iter()
            .map(|(s, _)| format!("{s}()"))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "a rule that starts with `{name}()`, which is no subject of eess-py's: {subjects}"
        ));
    };
    let project = match head["args"].as_array().map(Vec::as_slice) {
        Some([value]) => project::project_call(value)?,
        _ => {
            return Err(format!(
                "{subject}() takes one project(), as `{subject}(project(…))`"
            ));
        }
    };
    if let Some(task) = task {
        return Err(format!(
            "{subject}() is not judged yet: plan 0686's task {task} judges it"
        ));
    }
    excluding_texts(steps)?;
    let steps = read_rule_steps(steps, &mut |name, args| read_step(subject, name, args))?;
    Ok(PyRule {
        subject,
        project,
        steps,
    })
}

impl PyRule {
    /// `describeRule().rule`: the subject, its filters after "that", its conditions after
    /// "should".
    pub fn description(&self) -> String {
        let (filters, conditions) = self.phases();
        let mut parts = vec![self.subject.to_owned()];
        if !filters.is_empty() {
            parts.push(format!("that {}", filters.join(" and ")));
        }
        if !conditions.is_empty() {
            parts.push(format!("should {}", conditions.join(" and ")));
        }
        parts.join(" ")
    }

    /// The steps' words, in the phase each was written in.
    fn phases(&self) -> (Vec<String>, Vec<String>) {
        let (mut filters, mut conditions, mut asserting) = (Vec::new(), Vec::new(), false);
        for step in &self.steps.steps {
            match step {
                RuleStep::Should => asserting = true,
                RuleStep::That => asserting = false,
                RuleStep::Dialect(s) if asserting => conditions.push(s.describe()),
                RuleStep::Dialect(s) => filters.push(s.describe()),
            }
        }
        (filters, conditions)
    }

    /// The filters written after a `.should()` (`_misplaced`): they narrow the selection the
    /// conditions run over, so the rule asserts nothing (the kernel's advice says so).
    fn misplaced(&self) -> Vec<String> {
        let mut asserting = false;
        let mut misplaced = Vec::new();
        for step in &self.steps.steps {
            match step {
                RuleStep::Should => asserting = true,
                RuleStep::That => asserting = false,
                RuleStep::Dialect(s) if asserting && s.kind == Kind::Filter => {
                    misplaced.push(s.describe())
                }
                RuleStep::Dialect(_) => {}
            }
        }
        misplaced
    }

    fn conditions(&self) -> usize {
        self.steps
            .steps
            .iter()
            .filter(|s| matches!(s, RuleStep::Dialect(p) if p.kind == Kind::Condition))
            .count()
    }

    /// `describeRule()`: the sentence, and each of the rule's metadata and reason that is given.
    pub fn describe(&self) -> Value {
        let mut out = serde_json::Map::new();
        out.insert("rule".into(), self.description().into());
        for (key, value) in [
            ("id", &self.steps.id),
            ("because", &self.steps.because),
            ("suggestion", &self.steps.suggestion),
            ("docs", &self.steps.docs),
            ("imperative", &self.steps.imperative),
        ] {
            if let Some(value) = value {
                out.insert(key.into(), value.clone().into());
            }
        }
        Value::Object(out)
    }

    /// What the kernel's terminal reads of the rule.
    pub fn terminal(&self) -> TerminalRule {
        TerminalRule {
            description: self.description(),
            id: self.steps.id.clone(),
            reason: self.steps.because.clone(),
            suggestion: self.steps.suggestion.clone(),
            docs: self.steps.docs.clone(),
            expect_empty: self.steps.expect_empty,
            asserts_cardinality: false,
            expect_all_excluded: self.steps.expect_all_excluded,
        }
    }

    /// Whether `path` (from the project's root) passes every filter, in whichever phase it was
    /// written: a filter after `.should()` narrows the selection too, as `recordPredicate` does.
    fn admits(&self, path: &str) -> Result<bool, String> {
        for step in &self.steps.steps {
            // The two path filters by name: another step that takes a glob is no path filter.
            let RuleStep::Dialect(PyStep {
                name: name @ ("resideIn" | "doNotResideIn"),
                args: PyArgs::Glob(glob),
                ..
            }) = step
            else {
                continue;
            };
            let matched = Glob::negatable(glob, false)?.is_match(path);
            if matched != (*name == "resideIn") {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `RuleBuilder.collectViolations()` over `project`: the selected modules, `examined` and the
    /// kernel's assertion-less finding; a file eess-py has no facts for, or a folder it cannot read,
    /// refuses the rule until task 37 reports each as a cause (fail closed).
    fn collect(&self, project: &Project) -> Result<CollectResult, String> {
        if let Some((path, error)) = project.unreadable.first() {
            return Err(format!(
                "the folder `{path}` cannot be read ({error}), which leaves the rule's subjects undecided; until plan 0686's task 37 reports it as a cause, the rule is not judged"
            ));
        }
        let mut selected = 0usize;
        for file in &project.files {
            if !self.admits(&file.path)? {
                continue;
            }
            if let Read::Facts(_) = file.read {
                selected += 1;
            } else {
                return Err(format!(
                    "`{}` has no facts ({}), which leaves the rule's subjects undecided; until plan 0686's task 37 reports it as a cause, the rule is not judged",
                    file.file,
                    match &file.read {
                        Read::Syntax { message, .. } => format!("a syntax error: {message}"),
                        Read::Declined(code) => code.clone(),
                        Read::Facts(_) => String::new(),
                    }
                ));
            }
        }
        let examined = i64::try_from(selected).map_err(|e| e.to_string())?;
        if selected == 0 {
            return Ok(CollectResult::new(
                Vec::new(),
                Evidence {
                    source_empty: project.source_empty(),
                    ..Evidence::default()
                },
            ));
        }
        let asserts = self.conditions() > 0 && self.misplaced().is_empty();
        if !asserts && self.steps.expect_empty.is_none() {
            let description = self.description();
            let id = self.steps.id.clone().unwrap_or(description);
            let advice = terminal::assertion_advice(
                self.steps
                    .steps
                    .iter()
                    .any(|s| matches!(s, RuleStep::Should)),
                &self.misplaced(),
                self.conditions(),
            );
            return Ok(CollectResult::new(
                vec![terminal::assertion_less_violation(&id, &advice)],
                Evidence::examined(examined),
            ));
        }
        Ok(CollectResult::new(Vec::new(), Evidence::examined(examined)))
    }
}

/// Whether every `scriptDirs` entry of `call` is among the request's `roots` (spike 0695, point 2):
/// the host derived the roots from the call, so the two must agree.
fn script_dirs_in_roots(call: &ProjectCall, roots: &[Root], cwd: &str) -> Result<(), String> {
    // Compared as `project::load` compares a folder the rule names: `.` and `..` applied.
    let normal = crate::project::normal;
    for dir in &call.script_dirs {
        let wanted = normal(&std::path::Path::new(cwd).join(&call.root).join(dir));
        if !roots.iter().any(|root| normal(&root.path) == wanted) {
            return Err(format!(
                "project({{ scriptDirs }}) names `{dir}`, which is not among the request's roots: the host derives the roots from project(), so the two must agree"
            ));
        }
    }
    Ok(())
}

/// A plan judged in `cwd` as Python `version` reads it, the request's `roots` beside it: the rule read
/// off the plan, its receipt as collected (before the kernel's `evidenced`, which the terminal and the
/// seam's answer each apply), and the project it read; or why it is refused. The recorded rule cases
/// replay plans through it and hand the receipt to the kernel's terminal for the verdict.
pub fn judge(
    plan: &Value,
    cwd: &str,
    version: PyVersion,
    roots: &[Root],
) -> Result<(PyRule, CollectResult, Project), String> {
    let chain = plan["chain"].as_array().ok_or("a plan with no chain")?;
    let rule = read(chain)?;
    script_dirs_in_roots(&rule.project, roots, cwd)?;
    let project = project::load(cwd, &rule.project, roots, version)?;
    let collected = rule.collect(&project)?;
    Ok((rule, collected, project))
}

/// What the seam answers for an eess-py rule, and, where it judged the rule, the rule and its receipt
/// as collected: the rule cases hand those to the kernel's terminal for the verdict, so they replay
/// the request the seam reads and rebuild nothing of its answer.
#[derive(Debug)]
pub struct RuleAnswer {
    /// The answer line: `eess-dialect-rule-said`, or `{"judged": false, "reason"}`.
    pub said: Value,
    pub judged: Option<(PyRule, CollectResult)>,
}

/// The seam's answer to `{"op": "rule", "plan": {"chain"}, "environment", "roots"}` in the working
/// directory `cwd`: the environment, its Python and the roots read as `request` reads them, then the
/// plan judged. `Err`: a request whose environment or roots are not one, which the seam turns away
/// for its shape; a Python eess-py does not read is an answer, refused by name.
pub fn rule_request(
    request: &serde_json::Map<String, Value>,
    select: bool,
    cwd: &str,
) -> Result<RuleAnswer, String> {
    crate::request::environment(request.get("environment"), cwd)?;
    let roots = crate::request::roots(request.get("roots"), std::path::Path::new(cwd))?;
    let plan = request.get("plan").unwrap_or(&Value::Null);
    Ok(match crate::request::version(request.get("environment"))? {
        Ok(version) => answered(plan, select, cwd, version, &roots),
        Err(refused) => RuleAnswer {
            said: stopped_answer(Stopped::Refused(refused)),
            judged: None,
        },
    })
}

/// The answer to a plan judged in `cwd` as Python `version` reads it, the request's `roots` beside
/// it: `{"judged": true, …}`, the evidenced receipt before the filters with `leftOut` beside it, or
/// `{"judged": false, "reason"}` for a rule it does not read. `select` is refused: it cannot yet
/// refuse a subject left undecided (ADR-021 clause 6).
fn answered(
    plan: &Value,
    select: bool,
    cwd: &str,
    version: PyVersion,
    roots: &[Root],
) -> RuleAnswer {
    let judged = || -> Result<(Value, PyRule, CollectResult), String> {
        if select {
            return Err("select() is not judged for eess-py yet: it cannot yet refuse a subject left undecided (ADR-021 clause 6); plan 0686's task 37 judges it, with the causes that leave a subject undecided".to_owned());
        }
        let (rule, collected, project) = judge(plan, cwd, version, roots)?;
        let receipt = terminal::evidenced(&rule.terminal(), collected.clone());
        let mut said = receipt_answer(&receipt);
        if !project.left_out.is_empty() {
            said["leftOut"] = json!(project.left_out);
        }
        Ok((said, rule, collected))
    };
    match judged() {
        Ok((said, rule, collected)) => RuleAnswer {
            said,
            judged: Some((rule, collected)),
        },
        Err(reason) => RuleAnswer {
            said: stopped_answer(Stopped::Refused(reason)),
            judged: None,
        },
    }
}

/// [`answered`]'s answer line alone.
pub fn answer(plan: &Value, select: bool, cwd: &str, version: PyVersion, roots: &[Root]) -> Value {
    answered(plan, select, cwd, version, roots).said
}

/// The seam's answer to `{"op": "rule", "plan": {"chain"}, "describe": true}`: `describeRule()`
/// read off the plan, loading nothing.
pub fn describe_answer(plan: &Value) -> Value {
    described_answer(plan, |chain| read(chain).map(|rule| rule.describe()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain(subject: &str, steps: Value) -> Vec<Value> {
        let mut chain = vec![json!({ "name": subject, "args": [
            { "chain": [{ "name": "project", "args": [{}] }] }
        ] })];
        chain.extend(steps.as_array().cloned().unwrap_or_default());
        chain
    }

    fn step(name: &str, args: Value) -> Value {
        json!({ "name": name, "args": args })
    }

    /// Every refusal of ADR-025 clause 5 that reading a plan can give, each by name.
    #[test]
    fn what_eess_py_does_not_read_is_refused_by_name() {
        let refused = |c: Vec<Value>| read(&c).unwrap_err();
        assert!(refused(chain("classes", json!([]))).contains("no subject of eess-py's"));
        assert!(refused(chain("functions", json!([]))).contains("task 33"));
        assert!(
            refused(chain(
                "modules",
                json!([step("haveDecorator", json!(["x"]))])
            ))
            .contains("reads on functions(), not on modules()")
        );
        assert!(
            refused(chain(
                "modules",
                json!([
                    step("should", json!([])),
                    step(
                        "notImport",
                        json!([{ "chain": [{ "name": "modulesNamed", "args": ["os"] }] }])
                    )
                ])
            ))
            .contains("task 36")
        );
        assert!(
            refused(chain("modules", json!([step("frobnicate", json!([]))])))
                .contains("`frobnicate()` is not eess-py's")
        );
        assert!(
            refused(chain(
                "modules",
                json!([step("satisfy", json!([{ "host": 0 }]))])
            ))
            .contains("task 58")
        );
        assert!(
            refused(chain("modules", json!([step("resideIn", json!([1]))]))).contains("one glob")
        );
        // A step not judged yet is still refused for what it was given, by the table's shape.
        assert!(
            refused(chain(
                "modules",
                json!([step("should", json!([])), step("notImport", json!(["os"]))])
            ))
            .contains("takes one of files(), modulesNamed()")
        );
        assert!(
            refused(chain("modules", json!([step("expectMissing", json!([]))])))
                .contains("at least one name")
        );
        assert!(
            refused(chain("modules", json!([step("because", json!([null]))]))).contains("null")
        );
        assert!(refused(vec![json!({ "name": "modules", "args": [] })]).contains("one project()"));
        assert!(
            refused(chain(
                "modules",
                json!([step("excluding", json!([{ "regex": "x", "flags": "" }]))])
            ))
            .contains("task 80")
        );
        assert!(
            refused(chain("modules", json!([step("excluding", json!([null]))])))
                .contains("by leaving it out")
        );
    }

    /// A folder the walk cannot read refuses the rule, naming the folder and task 37, wherever the
    /// filters point: here the selection is `app/**` and the folder `locked`. Run as root, a folder
    /// of mode 000 can be read, so the test fails rather than pass unseen.
    #[cfg(unix)]
    #[test]
    fn a_folder_the_walk_cannot_read_refuses_the_rule() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("eess-py-unreadable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for file in ["app/a.py", "locked/b.py"] {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), "").unwrap();
        }
        let locked = dir.join("locked");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let readable_anyway = std::fs::read_dir(&locked).is_ok();
        let plan = json!({ "chain": chain(
            "modules",
            json!([step("resideIn", json!(["app/**"])), step("should", json!([]))])
        ) });
        let roots = [Root {
            path: dir.clone(),
            reason: "the test's".to_owned(),
        }];
        let judged = judge(&plan, &dir.to_string_lossy(), PyVersion::Py312, &roots);
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            !readable_anyway,
            "a folder of mode 000 can be read here (run as root?): this test cannot see the refusal"
        );
        let reason = judged.err().unwrap_or_default();
        assert!(
            reason.contains("the folder `locked` cannot be read") && reason.contains("task 37"),
            "{reason}"
        );
    }

    /// The table of which subject reads which step, and what each takes, is written out as data
    /// (spike 0695, point 5): `subjects` and `steps` are eess-py's API, which task 81's description
    /// must equal; `progress` is the build's, which it does not. A change to the table is a change to
    /// this file.
    #[test]
    fn the_step_table_is_the_committed_one() {
        let table = json!({
            "subjects": SUBJECTS.iter().map(|(s, _)| s).collect::<Vec<_>>(),
            "steps": STEPS.iter().map(|d| json!({
                "name": d.name, "kind": d.kind, "subjects": d.subjects, "args": d.args,
            })).collect::<Vec<_>>(),
            "progress": {
                "subjects": SUBJECTS.iter().map(|(s, task)| json!({ "name": s, "task": task })).collect::<Vec<_>>(),
                "steps": STEPS.iter().map(|d| json!({
                    "name": d.name, "judgedOn": d.judged_on, "task": d.task,
                })).collect::<Vec<_>>(),
            },
        });
        let written = format!("{}\n", serde_json::to_string_pretty(&table).unwrap());
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("steps.json");
        // `EESS_PY_WRITE_STEPS=1` writes it, on purpose, after a change to the table.
        if std::env::var_os("EESS_PY_WRITE_STEPS").is_some() {
            std::fs::write(&path, &written).unwrap();
        }
        let committed = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            committed, written,
            "steps.json is not the table: run with EESS_PY_WRITE_STEPS=1 after changing it on purpose"
        );
        // `ALL`, which a step every subject reads names, is the subjects' list.
        assert_eq!(ALL, SUBJECTS.iter().map(|(s, _)| *s).collect::<Vec<_>>());
    }

    /// A step's arguments are read by what the table says it takes, and refused by name otherwise.
    #[test]
    fn a_steps_arguments_are_read_by_the_table() {
        assert_eq!(
            read_args("resideIn", Args::Glob, &[json!("app/**")]),
            Ok(PyArgs::Glob("app/**".to_owned()))
        );
        assert!(
            read_args("areAsync", Args::None, &[json!(1)])
                .unwrap_err()
                .contains("takes nothing")
        );
        assert!(
            read_args("notCall", Args::Names, &[])
                .unwrap_err()
                .contains("at least one name")
        );
        assert!(
            read_args("notCall", Args::Names, &[json!(1)])
                .unwrap_err()
                .contains("as texts")
        );
        assert_eq!(
            read_args("notImport", Args::MadeValue, &[json!({ "chain": [] })]),
            Ok(PyArgs::MadeValue(json!({ "chain": [] })))
        );
        assert!(
            read_args("notImport", Args::MadeValue, &[json!("os")])
                .unwrap_err()
                .contains("modulesNamed()")
        );
        assert_eq!(
            read_args("haveTypeHints", Args::Options, &[]),
            Ok(PyArgs::Options(None))
        );
        assert!(
            read_args("haveTypeHints", Args::Options, &[json!(1), json!(2)])
                .unwrap_err()
                .contains("at most one")
        );
    }

    #[test]
    fn a_rule_reads_as_a_sentence_of_its_steps() {
        let rule = read(&chain(
            "modules",
            json!([
                step("resideIn", json!(["app/**"])),
                step("and", json!([])),
                step("doNotResideIn", json!(["app/db.py"])),
                step("rule", json!([{ "id": "r1" }]))
            ]),
        ))
        .unwrap();
        assert_eq!(
            rule.description(),
            "modules that reside in 'app/**' and do not reside in 'app/db.py'"
        );
        assert_eq!(rule.describe()["id"], "r1");
    }
}
