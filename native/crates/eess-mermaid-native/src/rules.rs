//! A recorded rule, judged: the dialect's builder (`src/builders`, `src/predicates`,
//! `src/conditions`) and the kernel's part of a rule's run (`packages/core/src/rule-builder.ts`,
//! `terminal-builder.ts`, `execute-rule.ts`, `vacuity-findings.ts`).
use crate::model::{
    ArchClass, Diagram, ancestor_paths, collect_classes, inherits_between, parse_class,
};
use serde_json::Value;

use eess_kernel::code_frame::generate_code_frame;
use eess_kernel::collect_result::{CollectResult, Evidence};
use eess_kernel::filters::{
    Exclusion, Flavor, RuleContext, Sight, Silence, WaiverSource, Waivers, apply_filters_with,
};
use eess_kernel::recorded_rule::{self, ConditionContext, Host, Stopped, read_exclusion};
use eess_kernel::terminal::{
    TerminalRule, assertion_advice, assertion_less_violation_in, evidenced, filter_context,
};
use eess_kernel::words::{TYPESCRIPT, Words};
use eess_kernel::{Session, Violation};

/// Something the judge cannot do without JavaScript, or a crash of the real CLI it does not
/// reproduce: named, never guessed at.
pub struct Refused(pub String);

pub struct Project {
    pub source: String,
    pub file_path: Option<String>,
    pub diagram: Diagram,
    pub classes: Vec<ArchClass>,
}

/// `diagram(input)`: a path that exists is read, anything else is the diagram's own text.
pub fn load_diagram(input: &str) -> Result<Project, Vec<String>> {
    load_diagram_in(input, ".")
}

/// [`load_diagram`] run in the working directory `cwd` (finding 4153): a relative path is read
/// from there, and kept as it was given, as the file the findings name.
pub fn load_diagram_in(input: &str, cwd: &str) -> Result<Project, Vec<String>> {
    let header = {
        let t = input.trim_start_matches(crate::kind::is_js_space);
        t.strip_prefix("classDiagram").is_some_and(|rest| {
            !rest
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        })
    };
    let at = std::path::Path::new(cwd).join(input);
    let (source, file_path) = if !header && at.exists() {
        (
            String::from_utf8_lossy(&std::fs::read(&at).map_err(|e| vec![format!("read: {e}")])?)
                .into_owned(),
            Some(input.to_string()),
        )
    } else {
        (input.to_string(), None)
    };
    let diagram = parse_class(&source)?;
    let classes = collect_classes(&diagram);
    Ok(Project {
        source,
        file_path,
        diagram,
        classes,
    })
}

/// A JavaScript pattern as a rule file wrote it: the kernel's matcher, and the source and flags
/// `String(pattern)` shows.
pub struct JsRegex {
    regex: eess_kernel::jsre::JsRegex,
    pub source: String,
    pub flags: String,
}

impl JsRegex {
    pub fn new(source: &str, flags: &str) -> Result<Self, Refused> {
        Ok(JsRegex {
            regex: eess_kernel::jsre::JsRegex::new(source, flags).map_err(Refused)?,
            source: source.to_string(),
            flags: flags.to_string(),
        })
    }
    pub fn to_js(&self) -> String {
        eess_kernel::jsre::JsRegex::display(&self.source, &self.flags)
    }
    /// `pattern.test(text)`
    pub fn test(&self, text: &str) -> bool {
        self.regex.test(text)
    }
}

enum Pred {
    Stereotype(String),
    NameMatching(JsRegex),
    NameStarts(String),
    NameEnds(String),
    Member(String),
    Method(String),
    Abstract,
    AtLeastOneMethod,
    NoMembers,
    Extends(String),
    /// A predicate the adopter wrote, called back on the host by its id (ADR-025 clause 6).
    Host(u64),
}

enum Cond {
    NotExtendStereotype(String),
    Extend(String),
    NotExist,
    HaveStereotype(String),
    NotHaveStereotype(String),
    DependOn(String),
    NotDependOn(String),
    NotDependOnStereotype(String),
    /// A condition the adopter wrote, called back on the host by its id (ADR-025 clause 6).
    Host(u64),
}

#[derive(Default)]
struct Metadata {
    id: Option<String>,
    because: Option<String>,
    suggestion: Option<String>,
    docs: Option<String>,
    imperative: Option<String>,
}

pub struct Rule {
    pub project: usize,
    predicates: Vec<(String, Pred)>,
    conditions: Vec<(String, Cond)>,
    condition_phase: bool,
    reached_should: bool,
    misplaced: Vec<String>,
    reason: Option<String>,
    metadata: Option<Metadata>,
    exclusions: Vec<(Exclusion, Silence)>,
    expect_empty: Option<bool>,
    /// `.expectAllExcluded()` (eess bug 0233).
    expect_all_excluded: bool,
    /// The words of the host that wrote the rule (plan 0686, task 43): how what is said of it names a
    /// step or a waiver.
    words: Words,
}

/// A recorded argument that must be a string; the name is used both in the sentence and in a
/// strict comparison, which a non-string never passes.
fn text(step: &Value, at: usize, method: &str) -> Result<String, Refused> {
    match step["args"].get(at) {
        Some(Value::String(s)) => Ok(s.clone()),
        other => Err(Refused(format!(
            "{method}() was given {} where a string is expected; what the real builder does with it is not ported",
            other.map_or_else(|| "nothing".into(), ToString::to_string)
        ))),
    }
}

fn optional_text(v: &Value, key: &str, method: &str) -> Result<Option<String>, Refused> {
    match &v[key] {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some(s.clone())),
        Value::Object(o) if o.contains_key("undefined") => Ok(None),
        other => Err(Refused(format!(
            "{method}({{ {key} }}) is {other}, not a string"
        ))),
    }
}

fn pattern(v: &Value) -> Result<JsRegex, Refused> {
    match (v["regex"].as_str(), v["flags"].as_str()) {
        (Some(source), Some(flags)) => JsRegex::new(source, flags),
        _ => Err(Refused(format!("a pattern was expected, got {v}"))),
    }
}

/// A predicate-only method of the builder (`src/predicates/class.ts`): its description and test;
/// `None` for a method that is not one.
fn predicate(name: &str, step: &Value) -> Result<Option<(String, Pred)>, Refused> {
    let n = || text(step, 0, name);
    Ok(Some(match name {
        "haveNameMatching" => {
            let p = pattern(&step["args"][0])?;
            (
                format!("have name matching {}", p.to_js()),
                Pred::NameMatching(p),
            )
        }
        "haveNameStartingWith" => {
            let n = n()?;
            (
                format!("have name starting with '{n}'"),
                Pred::NameStarts(n),
            )
        }
        "haveNameEndingWith" => {
            let n = n()?;
            (format!("have name ending with '{n}'"), Pred::NameEnds(n))
        }
        "haveMemberNamed" => {
            let n = n()?;
            (format!("have member named '{n}'"), Pred::Member(n))
        }
        "haveMethodNamed" => {
            let n = n()?;
            (format!("have method named '{n}'"), Pred::Method(n))
        }
        "areAbstract" => ("are abstract".into(), Pred::Abstract),
        "haveAtLeastOneMethod" => ("have at least one method".into(), Pred::AtLeastOneMethod),
        "haveNoMembers" => ("have no members".into(), Pred::NoMembers),
        "extendName" => {
            let n = n()?;
            (format!("extend {n}"), Pred::Extends(n))
        }
        _ => return Ok(None),
    }))
}

/// A condition-only method of the builder (`src/conditions/class.ts`): its description and check;
/// `None` for a method that is not one.
fn condition(name: &str, step: &Value) -> Result<Option<(String, Cond)>, Refused> {
    let n = || text(step, 0, name);
    Ok(Some(match name {
        "notExtendStereotype" => {
            let n = n()?;
            (
                format!("not extend a class with stereotype <<{n}>>"),
                Cond::NotExtendStereotype(n),
            )
        }
        "extend" => {
            let n = n()?;
            (format!("extend {n}"), Cond::Extend(n))
        }
        "notExist" => ("not exist".into(), Cond::NotExist),
        "notHaveStereotype" => {
            let n = n()?;
            (
                format!("not have stereotype <<{n}>>"),
                Cond::NotHaveStereotype(n),
            )
        }
        "dependOn" => {
            let n = n()?;
            (format!("depend on {n}"), Cond::DependOn(n))
        }
        "notDependOn" => {
            let n = n()?;
            (format!("not depend on {n}"), Cond::NotDependOn(n))
        }
        "notDependOnStereotype" => {
            let n = n()?;
            (
                format!("not depend on a class with stereotype <<{n}>>"),
                Cond::NotDependOnStereotype(n),
            )
        }
        _ => return Ok(None),
    }))
}

/// `rule({ id, because, suggestion, docs, imperative })`, recorded as an object literal.
fn metadata(m: &Value) -> Result<Metadata, Refused> {
    if !m.is_object() {
        return Err(Refused("rule() was not given an object literal".into()));
    }
    Ok(Metadata {
        id: optional_text(m, "id", "rule")?,
        because: optional_text(m, "because", "rule")?,
        suggestion: optional_text(m, "suggestion", "rule")?,
        docs: optional_text(m, "docs", "rule")?,
        imperative: optional_text(m, "imperative", "rule")?,
    })
}

impl Rule {
    /// `classes(diagram(…))` and every call after it, in order. `projects` answers which loaded
    /// diagram a `diagram()` call is.
    pub fn from_chain(
        chain: &[Value],
        project_of: &dyn Fn(&Value) -> Result<usize, Refused>,
    ) -> Result<Rule, Refused> {
        // A plan can hold an entry with no calls; it is refused by name, never indexed (finding 4101).
        let Some(head) = chain.first() else {
            return Err(Refused(
                "an entry with no calls, not classes(…)".to_string(),
            ));
        };
        if head["name"] != "classes"
            || head["from"] != "@nielspeter/eess-mermaid"
            || head.get("args").is_none()
        {
            return Err(Refused(format!(
                "an entry that starts with {}, not classes(…)",
                head["name"]
            )));
        }
        let project = project_of(&head["args"][0])?;
        let mut r = Rule {
            project,
            predicates: Vec::new(),
            conditions: Vec::new(),
            condition_phase: false,
            reached_should: false,
            misplaced: Vec::new(),
            reason: None,
            metadata: None,
            exclusions: Vec::new(),
            expect_empty: None,
            expect_all_excluded: false,
            words: TYPESCRIPT,
        };
        for step in &chain[1..] {
            r.read(step)?;
        }
        Ok(r)
    }

    /// One call of the chain after `classes(…)`, as the builder takes it.
    fn read(&mut self, step: &Value) -> Result<(), Refused> {
        let name = step["name"].as_str().unwrap_or("");
        if step.get("args").is_none() {
            return Err(Refused(format!(".{name} is read and not called")));
        }
        if let Some((description, p)) = predicate(name, step)? {
            self.add_predicate(description, p);
            return Ok(());
        }
        if let Some(condition) = condition(name, step)? {
            self.conditions.push(condition);
            return Ok(());
        }
        match name {
            "that" => self.condition_phase = false,
            "and" | "andShould" => {}
            "should" => {
                self.condition_phase = true;
                self.reached_should = true;
                if let Some(because) = self.metadata.as_ref().and_then(|m| m.because.clone()) {
                    self.reason = Some(because);
                }
            }
            "because" => self.reason = Some(text(step, 0, "because")?),
            "rule" => {
                let meta = metadata(&step["args"][0]["object"])?;
                if let Some(b) = meta.because.as_ref().filter(|b| !b.is_empty()) {
                    self.reason = Some(b.clone());
                }
                self.metadata = Some(meta);
            }
            "expectEmpty" => self.expect_empty = Some(true),
            "expectNonEmpty" => self.expect_empty = Some(false),
            "expectAllExcluded" => self.expect_all_excluded = true,
            "excluding" => {
                let args = step["args"]
                    .as_array()
                    .ok_or_else(|| Refused("excluding() was recorded with no arguments".into()))?;
                for a in args {
                    self.exclusions.push(read_exclusion(a).map_err(Refused)?);
                }
            }
            // A predicate before `.should()`, a condition after it.
            "haveStereotype" => {
                let n = text(step, 0, name)?;
                let description = format!("have stereotype <<{n}>>");
                if self.condition_phase {
                    self.conditions.push((description, Cond::HaveStereotype(n)));
                } else {
                    self.add_predicate(description, Pred::Stereotype(n));
                }
            }
            "satisfy" => {
                // A function the adopter wrote, named by the host (`{host, description, as}`): an
                // object with `test` is a predicate wherever it is given (`satisfy()` dispatches
                // by its shape).
                let arg = &step["args"][0];
                let Some(id) = arg.get("host").and_then(Value::as_u64) else {
                    return Err(Refused("satisfy() takes a predicate or condition written as a function, which needs JavaScript to run".into()));
                };
                let description = arg["description"].as_str().unwrap_or("").to_string();
                if arg["as"] == "predicate" {
                    self.add_predicate(description, Pred::Host(id));
                } else {
                    self.conditions.push((description, Cond::Host(id)));
                }
            }
            other => {
                return Err(Refused(format!(
                    ".{other}() is not a method of the class rule builder that is ported"
                )));
            }
        }
        Ok(())
    }

    /// `recordPredicate`: a predicate added in a condition phase is also misplaced.
    fn add_predicate(&mut self, description: String, p: Pred) {
        if self.condition_phase {
            self.misplaced.push(description.clone());
        }
        self.predicates.push((description, p));
    }

    /// `ruleDescriptionOf`: the kernel's, so a clause whose descriptions join to nothing is left
    /// out, as stock leaves it out (finding 6053).
    pub fn description(&self) -> String {
        let p: Vec<String> = self.predicates.iter().map(|p| p.0.clone()).collect();
        let c: Vec<String> = self.conditions.iter().map(|c| c.0.clone()).collect();
        eess_kernel::host_rule::rule_description_of(&p, &c, None)
    }

    fn id(&self) -> Option<&String> {
        self.metadata.as_ref().and_then(|m| m.id.as_ref())
    }

    /// `describeRule()` as `explain` prints it.
    pub fn describe(&self) -> Value {
        let mut v = serde_json::Map::new();
        v.insert("rule".into(), self.description().into());
        let m = self.metadata.as_ref();
        for (k, x) in [
            ("id", m.and_then(|m| m.id.clone())),
            ("because", self.reason.clone()),
            ("suggestion", m.and_then(|m| m.suggestion.clone())),
            ("docs", m.and_then(|m| m.docs.clone())),
            ("imperative", m.and_then(|m| m.imperative.clone())),
        ] {
            if let Some(x) = x {
                v.insert(k.into(), x.into());
            }
        }
        Value::Object(v)
    }

    fn asserts_cardinality(&self) -> bool {
        !self.conditions.is_empty()
            && self
                .conditions
                .iter()
                .all(|c| matches!(c.1, Cond::NotExist))
    }

    /// What a rule's terminal reads of it: its sentence, metadata and vacuity facts.
    fn terminal(&self) -> TerminalRule {
        let meta = self.metadata.as_ref();
        TerminalRule {
            words: self.words.clone(),
            description: self.description(),
            id: self.id().cloned(),
            reason: self.reason.clone(),
            suggestion: meta.and_then(|m| m.suggestion.clone()),
            docs: meta.and_then(|m| m.docs.clone()),
            expect_empty: self.expect_empty,
            asserts_cardinality: self.asserts_cardinality(),
            expect_all_excluded: self.expect_all_excluded,
        }
    }

    /// The indices of the classes every predicate admits (`matchingElements`), in the diagram's
    /// order: what `.select()` hands back and what the conditions run over.
    pub fn selected(
        &self,
        p: &Project,
        host: &mut Option<&mut Host<'_>>,
    ) -> Result<Vec<usize>, Stopped> {
        let d = &p.diagram;
        let ancestors = |name: &str| ancestor_paths(d, name);
        // Each predicate in order over what the ones before it admitted, as `every()` hands an
        // element on: a hand-written one is asked about those only.
        let mut kept: Vec<usize> = (0..p.classes.len()).collect();
        for (_, pred) in &self.predicates {
            if let Pred::Host(id) = pred {
                kept = recorded_rule::admitted(host, *id, &kept)?;
                continue;
            }
            kept.retain(|&i| {
                let c = &p.classes[i];
                match pred {
                    Pred::Stereotype(n) => c.stereotypes.contains(n),
                    Pred::NameMatching(re) => re.test(&c.name),
                    Pred::NameStarts(n) => c.name.starts_with(n.as_str()),
                    Pred::NameEnds(n) => c.name.ends_with(n.as_str()),
                    Pred::Member(n) => c.member_names.contains(n),
                    Pred::Method(n) => c.method_names.contains(n),
                    Pred::Abstract => c.stereotypes.iter().any(|s| s == "abstract"),
                    Pred::AtLeastOneMethod => !c.method_names.is_empty(),
                    Pred::NoMembers => c.member_names.is_empty(),
                    Pred::Extends(n) => ancestors(&c.name).iter().any(|a| &a.0 == n),
                    Pred::Host(_) => true,
                }
            });
        }
        Ok(kept)
    }

    /// `evidencedViolations()`: collect and add the vacuity findings, before the filters (what the
    /// seam hands the host's terminal, ADR-025 clause 4).
    pub fn evidenced(
        &self,
        p: &Project,
        host: &mut Option<&mut Host<'_>>,
    ) -> Result<CollectResult, Stopped> {
        let indices = self.selected(p, host)?;
        let selected: Vec<&ArchClass> = indices
            .iter()
            .copied()
            .filter_map(|i| p.classes.get(i))
            .collect();
        #[expect(
            clippy::expect_used,
            reason = "a Vec holds at most isize::MAX elements, which an i64 holds"
        )]
        let examined = i64::try_from(selected.len()).expect("a length fits an i64");
        let terminal = self.terminal();
        let rule = &terminal.description;
        let mut found: Vec<Violation> = Vec::new();
        if examined > 0 {
            let asserts = !self.conditions.is_empty() && self.misplaced.is_empty();
            if !asserts && self.expect_empty.is_none() {
                let id = self.id().cloned().unwrap_or_else(|| {
                    if rule.is_empty() {
                        "unnamed".into()
                    } else {
                        rule.clone()
                    }
                });
                let advice =
                    assertion_advice(self.reached_should, &self.misplaced, self.conditions.len());
                found.push(assertion_less_violation_in(&id, &advice, &self.words));
            } else {
                let judging = Judging {
                    rule: self,
                    p,
                    description: rule,
                    file: p.file_path.clone().unwrap_or_else(|| "<inline>".into()),
                };
                let context = ConditionContext {
                    rule,
                    because: terminal.reason.as_deref(),
                    rule_id: terminal.id.as_deref(),
                    suggestion: terminal.suggestion.as_deref(),
                    docs: terminal.docs.as_deref(),
                };
                for (_, cond) in &self.conditions {
                    if let Cond::Host(id) = cond {
                        found.extend(recorded_rule::evaluated(host, *id, &indices, &context)?);
                        continue;
                    }
                    for c in &selected {
                        found.extend(judging.findings(cond, c));
                    }
                }
            }
        }
        // evidencedViolations
        Ok(evidenced(
            &terminal,
            CollectResult::new(found, Evidence::examined(examined)),
        ))
    }

    /// The rule as the host that has these words wrote it.
    pub fn in_words(mut self, words: Words) -> Rule {
        self.words = words;
        self
    }

    /// The rule as the kernel's `terminal` takes it, with what it is filtered by.
    pub fn filtered_by(&self) -> RuleContext {
        filter_context(&self.terminal(), self.exclusions.clone())
    }

    /// `violations()`: collect, add the vacuity findings, apply the filters. What the kernel
    /// writes to stderr on the way goes to the session.
    pub fn violations(&self, p: &Project, session: &mut Session) -> Result<CollectResult, Refused> {
        let evidenced = self
            .evidenced(p, &mut None)
            .map_err(|stopped| match stopped {
                Stopped::Refused(why) | Stopped::Threw(why) => Refused(why),
            })?;
        let (found, evidence) = (evidenced.violations, evidenced.evidence);
        // applyFilters: the kernel's, with no file's comments read (see below).
        struct NoComments;
        impl WaiverSource for NoComments {
            fn waivers(&mut self, _file: &str) -> Waivers {
                Waivers::Absent
            }

            /// eess-mermaid reads no waiver comment, so none can be spent or stale (ADR-028).
            fn read_files(&mut self) -> eess_kernel::filters::ReadFiles {
                eess_kernel::filters::ReadFiles::NamesNone(
                    eess_kernel::filters::NamesNone::ReadsNoComment,
                )
            }
        }
        let sight = Sight::of(evidence.as_ref());
        let found = apply_filters_with(
            session,
            found,
            &self.filtered_by(),
            &mut NoComments,
            (Flavor::KERNEL, &sight),
            None,
        )
        .kept;
        // The waivers a file's comments declare: a diagram file is neither code nor Markdown to
        // the kernel, so it blanks the whole text and reads no directive. A diagram named like
        // code or Markdown would be lexed for comments, and those lexers are not ported.
        if let Some(path) = found
            .iter()
            .map(|v| v.file.as_str())
            .find(|f| !f.is_empty())
        {
            let lower = path.to_lowercase();
            let lexed = [
                ".js",
                ".jsx",
                ".ts",
                ".tsx",
                ".cjs",
                ".mjs",
                ".cts",
                ".mts",
                ".cjsx",
                ".mjsx",
                ".ctsx",
                ".mtsx",
                ".vue",
                ".svelte",
                ".md",
                ".markdown",
                ".mdx",
            ]
            .iter()
            .any(|e| lower.ends_with(e));
            if lexed && std::fs::read_to_string(path).is_ok_and(|t| t.contains("eess-exclude")) {
                return Err(Refused(format!(
                    "{path} is named like code or Markdown and holds an eess-exclude directive; the kernel's comment lexers for those are not ported"
                )));
            }
        }
        Ok(CollectResult {
            violations: found,
            evidence,
        })
    }
}

/// A rule's conditions being judged over one diagram: what each finding is made of.
struct Judging<'a> {
    rule: &'a Rule,
    p: &'a Project,
    description: &'a str,
    file: String,
}

impl Judging<'_> {
    /// `classViolation`: a finding about class `c`.
    fn violation(&self, c: &ArchClass, message: String) -> Violation {
        let meta = self.rule.metadata.as_ref();
        Violation {
            rule: self.description.to_string(),
            rule_id: self.rule.id().cloned(),
            element: c.name.clone(),
            file: self.file.clone(),
            line: c.line + 1,
            message,
            because: self.rule.reason.clone(),
            suggestion: meta.and_then(|m| m.suggestion.clone()),
            docs: meta.and_then(|m| m.docs.clone()),
            code_frame: (!self.p.source.is_empty())
                .then(|| generate_code_frame(&self.p.source, c.line + 1, 3)),
            ..Default::default()
        }
    }

    /// A class name's stereotypes: those of its LAST declaration plus every assignment.
    fn stereotypes_of(&self, name: &str) -> Vec<String> {
        self.p
            .classes
            .iter()
            .rev()
            .find(|c| c.name == name)
            .map(|c| c.stereotypes.clone())
            .unwrap_or_default()
    }

    /// The classes `c` depends on: the targets of its relationships that are not inheritance.
    fn dependencies(&self, c: &ArchClass) -> Vec<&str> {
        self.p
            .diagram
            .relationships
            .iter()
            .filter(|r| r.lhs == c.name && inherits_between(&r.arrow, &r.lhs, &r.rhs).is_none())
            .map(|r| r.rhs.as_str())
            .collect()
    }

    /// What condition `cond` finds about class `c` (`src/conditions/class.ts`).
    fn findings(&self, cond: &Cond, c: &ArchClass) -> Vec<Violation> {
        let ancestors = |name: &str| ancestor_paths(&self.p.diagram, name);
        let name = &c.name;
        let mut found = Vec::new();
        match cond {
            Cond::Host(_) => {}
            Cond::NotExtendStereotype(n) => {
                for (sup, via) in ancestors(name) {
                    if self.stereotypes_of(&sup).contains(n) {
                        let path = if via.is_empty() {
                            String::new()
                        } else {
                            format!(" (via {})", via.join(", "))
                        };
                        found.push(self.violation(
                            c,
                            format!("{name} extends {sup}{path} which has stereotype <<{n}>>"),
                        ));
                    }
                }
            }
            Cond::Extend(n) => {
                if !ancestors(name).iter().any(|a| &a.0 == n) {
                    found.push(self.violation(c, format!("{name} does not extend {n}")));
                }
            }
            Cond::NotExist => {
                found.push(self.violation(c, format!("class {name} should not exist")));
            }
            Cond::HaveStereotype(n) => {
                if !c.stereotypes.contains(n) {
                    found.push(
                        self.violation(c, format!("{name} is missing required stereotype <<{n}>>")),
                    );
                }
            }
            Cond::NotHaveStereotype(n) => {
                if c.stereotypes.contains(n) {
                    found.push(
                        self.violation(c, format!("{name} has forbidden stereotype <<{n}>>")),
                    );
                }
            }
            Cond::DependOn(n) => {
                if !self.dependencies(c).contains(&n.as_str()) {
                    found.push(self.violation(c, format!("{name} does not depend on {n}")));
                }
            }
            Cond::NotDependOn(n) => {
                if self.dependencies(c).contains(&n.as_str()) {
                    found.push(self.violation(c, format!("{name} depends on {n}")));
                }
            }
            Cond::NotDependOnStereotype(n) => {
                for target in self.dependencies(c) {
                    if self.stereotypes_of(target).contains(n) {
                        found.push(self.violation(
                            c,
                            format!("{name} depends on {target} which has stereotype <<{n}>>"),
                        ));
                    }
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one project a test's chain reads.
    fn the_project(_: &Value) -> Result<usize, Refused> {
        Ok(0)
    }

    /// No diagram's file can hold a waiver, for the kernel reads no comment of a `.mmd` file, in any spelling: so this
    /// crate's source says that it reads none (ADR-028 clause 2), and this fails the day the kernel reads one.
    #[test]
    fn a_diagram_file_holds_no_waiver_the_kernel_reads() {
        let text = "%% eess-exclude r: why\n// eess-exclude r: why\n<!-- eess-exclude r: why -->\nclassDiagram\n";
        let index = eess_kernel::filters::WaiverIndex::of([("docs/a.mmd".to_string(), text)]);
        assert!(index.files_of("r").is_empty());
    }

    #[test]
    fn an_entry_with_no_calls_is_refused_by_name() {
        let refused = Rule::from_chain(&[], &the_project).err().map(|r| r.0);
        assert_eq!(
            refused.as_deref(),
            Some("an entry with no calls, not classes(…)")
        );
    }

    /// `classes(diagram)` followed by `steps`, read; the refusal's reason when it is refused.
    fn read(steps: Value) -> Result<Rule, String> {
        let mut chain = vec![serde_json::json!({
            "name": "classes", "from": "@nielspeter/eess-mermaid", "args": [{ "diagram": 0 }]
        })];
        chain.extend(steps.as_array().cloned().unwrap_or_default());
        Rule::from_chain(&chain, &the_project).map_err(|r| r.0)
    }

    fn refusal(steps: Value) -> String {
        read(steps).err().unwrap_or_default()
    }

    #[test]
    fn a_malformed_or_unported_chain_is_refused_by_its_reason() {
        use serde_json::json;
        let cases = [
            (
                json!([{ "name": "should" }]),
                ".should is read and not called",
            ),
            (
                json!([{ "name": "because", "args": [3] }]),
                "because() was given 3 where a string is expected; what the real builder does with it is not ported",
            ),
            (
                json!([{ "name": "because", "args": [] }]),
                "because() was given nothing where a string is expected; what the real builder does with it is not ported",
            ),
            (
                json!([{ "name": "rule", "args": ["id"] }]),
                "rule() was not given an object literal",
            ),
            (
                json!([{ "name": "rule", "args": [{ "object": { "id": 7 } }] }]),
                "rule({ id }) is 7, not a string",
            ),
            (
                json!([{ "name": "excluding" }]),
                ".excluding is read and not called",
            ),
            (
                json!([{ "name": "excluding", "args": "x" }]),
                "excluding() was recorded with no arguments",
            ),
            (
                json!([{ "name": "excluding", "args": [5] }]),
                "excluding() was given 5",
            ),
            (
                json!([{ "name": "haveNameMatching", "args": [5] }]),
                "a pattern was expected, got 5",
            ),
            (
                json!([{ "name": "haveNameMatching", "args": [{ "regex": "(", "flags": "" }] }]),
                "pattern /(/ is not read by the native engine",
            ),
            (
                json!([{ "name": "satisfy", "args": [{}] }]),
                "satisfy() takes a predicate or condition written as a function, which needs JavaScript to run",
            ),
            (
                json!([{ "name": "haveFooBar", "args": [] }]),
                ".haveFooBar() is not a method of the class rule builder that is ported",
            ),
        ];
        for (steps, reason) in cases {
            let got = refusal(steps.clone());
            assert!(
                got.starts_with(reason),
                "{steps}: refused with {got:?}, expected {reason:?}"
            );
        }
    }

    #[test]
    fn rule_takes_its_because_and_reads_an_undefined_field_as_absent() {
        let rule = read(serde_json::json!([{ "name": "rule", "args": [{ "object": {
            "id": "c/x", "because": "the reason", "docs": { "undefined": true }
        } }] }]));
        let rule = rule.unwrap();
        assert_eq!(rule.reason.as_deref(), Some("the reason"));
        let meta = rule
            .metadata
            .as_ref()
            .map(|m| (m.id.clone(), m.docs.clone()));
        assert_eq!(meta, Some((Some("c/x".to_string()), None)));
    }

    /// What the command line cannot judge is refused by name: a rule with a function the caller
    /// wrote (no host to call it on), and a diagram file named like code or Markdown that holds
    /// an `eess-exclude` directive (the kernel's lexers for those are not ported).
    #[test]
    fn violations_refuse_a_hand_written_function_and_a_waiver_they_cannot_read() {
        use serde_json::json;
        let dir = std::env::temp_dir().join(format!("eess-mermaid-rules-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("d.md");
        let _ = std::fs::write(&file, "classDiagram\nclass A\n%% eess-exclude\n");
        let project = load_diagram_in(&file.to_string_lossy(), "/");
        assert!(project.is_ok(), "the diagram loads");
        let Ok(project) = project else { return };
        let refused = |steps: Value| {
            let mut session = Session::new("/".to_string());
            read(steps)
                .unwrap()
                .violations(&project, &mut session)
                .err()
                .map(|r| r.0)
                .unwrap_or_default()
        };
        assert_eq!(
            refused(json!([
                { "name": "that", "args": [] },
                { "name": "satisfy", "args": [{ "host": 0, "description": "are odd", "as": "predicate" }] },
            ])),
            "a function the caller wrote, and no host to call it on"
        );
        assert!(
            refused(json!([
                { "name": "should", "args": [] },
                { "name": "notExist", "args": [] },
            ]))
            .ends_with(
                "d.md is named like code or Markdown and holds an eess-exclude directive; the kernel's comment lexers for those are not ported"
            )
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
