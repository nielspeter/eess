//! An eess-py rule judged (spike 0695): the elements of its subject the filters select over the
//! project's facts, its conditions over them, and the receipt the kernel's terminal reads. Which
//! elements a rule selects is the kernel's three-valued membership (`eess_kernel::undecided`,
//! ADR-021): a file eess-py has no facts for is a subject no filter but a path's can judge.
use eess_kernel::collect_result::{CollectResult, Evidence};
use eess_kernel::glob::Glob;
use eess_kernel::recorded_rule::{RuleStep, Stopped, receipt_answer, stopped_answer};
use eess_kernel::terminal;
use eess_kernel::undecided::{Predicate, Undecided, partition};
use eess_kernel::violation::{Violation, written_keys};
use serde_json::{Value, json};

use crate::PyVersion;
use crate::facts::{Def, DefKind, Facts};
use crate::hints::{self, Hinted};
use crate::plan::{Kind, PyArgs, PyRule, PyStep, read};
use crate::project::{self, Project, ProjectCall, PyFile, Read};
use crate::resolve::Root;

/// One thing a rule's filters and conditions read: an element of its subject, or a file with no
/// facts, which holds an unknown number of them.
#[derive(Clone, Copy)]
struct Element<'p> {
    file: &'p PyFile,
    what: What<'p>,
}

#[derive(Clone, Copy)]
enum What<'p> {
    /// A file eess-py has no facts for.
    Unread,
    /// The file itself, as a module.
    Module,
    Function(&'p Def, &'p Facts),
}

/// A file with no facts cannot be judged, whatever the rule asks of what it holds.
struct Readable;

impl<'p> Predicate<Element<'p>> for Readable {
    fn test(&self, element: &Element<'p>) -> bool {
        !matches!(element.what, What::Unread)
    }

    fn undecided(&self, element: &Element<'p>) -> Vec<Undecided> {
        let file = element.file;
        let why = match &file.read {
            Read::Facts(_) => return Vec::new(),
            Read::Syntax { message, .. } => format!("a syntax error: {message}"),
            Read::Declined(code) => code.clone(),
        };
        vec![Undecided {
            file: file.file.clone(),
            line: 0,
            element: file.file.clone(),
            message: format!("`{}` has no facts ({why})", file.file),
        }]
    }
}

/// `resideIn` and `doNotResideIn`: the file's path from the project's root.
struct Path {
    glob: Glob,
    inside: bool,
}

impl<'p> Predicate<Element<'p>> for Path {
    fn test(&self, element: &Element<'p>) -> bool {
        self.glob.is_match(&element.file.path) == self.inside
    }

    fn undecided(&self, _: &Element<'p>) -> Vec<Undecided> {
        Vec::new()
    }
}

fn counted(n: usize) -> Result<i64, String> {
    i64::try_from(n).map_err(|error| error.to_string())
}

/// The keys of a condition's finding, in order.
const FOUND: [&str; 9] = [
    "rule",
    "ruleId?",
    "element",
    "file",
    "line",
    "message",
    "because?",
    "suggestion?",
    "docs?",
];

impl PyRule {
    /// The rule's filters as predicates, in the order written: a filter after `.should()` narrows
    /// the selection too, as `recordPredicate` does.
    fn predicates<'p>(&self) -> Result<Vec<Box<dyn Predicate<Element<'p>> + 'p>>, String> {
        let mut predicates: Vec<Box<dyn Predicate<Element<'p>> + 'p>> = vec![Box::new(Readable)];
        for step in self.of_kind(Kind::Filter) {
            predicates.push(match (step.name, &step.args) {
                ("resideIn" | "doNotResideIn", PyArgs::Glob(glob)) => Box::new(Path {
                    glob: Glob::negatable(glob, false)?,
                    inside: step.name == "resideIn",
                }),
                (name, _) => return Err(format!("{name}() is judged by no filter")),
            });
        }
        Ok(predicates)
    }

    /// The subject's elements over `project`, in the walk's order and each file's source order: a
    /// file with no facts as one element of its own.
    fn elements<'p>(&self, project: &'p Project) -> Vec<Element<'p>> {
        let mut elements = Vec::new();
        for file in &project.files {
            let mut add = |what| elements.push(Element { file, what });
            match (&file.read, self.subject) {
                (Read::Syntax { .. } | Read::Declined(_), _) => add(What::Unread),
                (Read::Facts(facts), "functions") => facts
                    .defs
                    .iter()
                    .filter(|def| matches!(def.kind, DefKind::Function { .. }))
                    .for_each(|def| add(What::Function(def, facts))),
                (Read::Facts(_), _) => add(What::Module),
            }
        }
        elements
    }

    /// A condition's finding about `element`.
    fn found(
        &self,
        name: &str,
        file: &PyFile,
        line: usize,
        message: String,
        fix: &str,
    ) -> Violation {
        let mut violation = Violation {
            rule: self.description(),
            rule_id: self.steps.id.clone(),
            element: name.to_owned(),
            file: file.file.clone(),
            line: u32::try_from(line).unwrap_or(u32::MAX),
            message,
            because: self.steps.because.clone(),
            suggestion: self
                .steps
                .suggestion
                .clone()
                .or_else(|| Some(fix.to_owned())),
            docs: self.steps.docs.clone(),
            ..Violation::default()
        };
        violation.keys = Some(written_keys(&FOUND, &violation));
        violation
    }

    /// What `condition` finds wrong with `element`; `None` where it does not judge it.
    fn evaluate(
        &self,
        condition: &PyStep,
        element: &Element<'_>,
    ) -> Result<Option<Vec<Violation>>, String> {
        let What::Function(def, facts) = element.what else {
            return Err(format!("{}() is judged on no such element", condition.name));
        };
        let (message, fix) = match condition.name {
            "haveTypeHints" => match hints::hinted_by(condition, def, facts) {
                Hinted::NotJudged => return Ok(None),
                Hinted::Yes => return Ok(Some(Vec::new())),
                Hinted::No(message) => (
                    message,
                    "Annotate each place named with its type; a function that returns nothing returns `None`.",
                ),
            },
            "notHaveTypeHints" => match hints::hinted(def) {
                Some(message) => (message, "Remove the annotations named."),
                None => return Ok(Some(Vec::new())),
            },
            name => return Err(format!("{name}() is judged by no condition")),
        };
        Ok(Some(vec![self.found(
            &def.qualname,
            element.file,
            def.first_line,
            message,
            fix,
        )]))
    }

    /// The kernel's finding for a rule that asserts nothing, where it does and declares nothing of
    /// its selection.
    fn asserts_nothing(&self) -> Option<Violation> {
        let misplaced = self.misplaced();
        let conditions = self.of_kind(Kind::Condition).count();
        if (conditions > 0 && misplaced.is_empty()) || self.steps.expect_empty.is_some() {
            return None;
        }
        let id = self.steps.id.clone().unwrap_or_else(|| self.description());
        let reached = self
            .steps
            .steps
            .iter()
            .any(|step| matches!(step, RuleStep::Should));
        Some(terminal::assertion_less_violation(
            &id,
            &terminal::assertion_advice(reached, &misplaced, conditions),
        ))
    }

    /// `RuleBuilder.collectViolations()` over `project`: the selected elements, `examined`, the
    /// kernel's assertion-less finding and the conditions' own; a file eess-py has no facts for, or
    /// a folder it cannot read, refuses the rule until task 37 reports each as a cause (fail closed).
    fn collect(&self, project: &Project) -> Result<CollectResult, String> {
        if let Some((path, error)) = project.unreadable.first() {
            return Err(format!(
                "the folder `{path}` cannot be read ({error}), which leaves the rule's subjects undecided; the rule is not judged yet: plan 0686's task 37 judges it, with each such folder a cause"
            ));
        }
        let predicates = self.predicates()?;
        let predicates: Vec<&dyn Predicate<Element<'_>>> =
            predicates.iter().map(|p| &**p as _).collect();
        let (selected, undecided) = partition(&self.elements(project), &predicates);
        if let Some(cause) = undecided.first() {
            return Err(format!(
                "{}, which leaves the rule's subjects undecided; the rule is not judged yet: plan 0686's task 37 judges it, with each such file a cause",
                cause.message
            ));
        }
        if selected.is_empty() {
            return Ok(CollectResult::new(
                Vec::new(),
                Evidence {
                    source_empty: project.source_empty(),
                    ..Evidence::default()
                },
            ));
        }
        if let Some(finding) = self.asserts_nothing() {
            return Ok(CollectResult::new(
                vec![finding],
                Evidence::examined(counted(selected.len())?),
            ));
        }
        // `examined` is the elements a condition judged (spike 0695, point 10): one every condition
        // passes over is evidence of nothing.
        let conditions: Vec<&PyStep> = self.of_kind(Kind::Condition).collect();
        let mut judged = vec![conditions.is_empty(); selected.len()];
        let mut violations = Vec::new();
        for condition in conditions {
            for (element, judged) in selected.iter().zip(&mut judged) {
                if let Some(found) = self.evaluate(condition, element)? {
                    *judged = true;
                    violations.extend(found);
                }
            }
        }
        let examined = counted(judged.into_iter().filter(|judged| *judged).count())?;
        Ok(CollectResult::new(violations, Evidence::examined(examined)))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::tests::{chain, step};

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
}
