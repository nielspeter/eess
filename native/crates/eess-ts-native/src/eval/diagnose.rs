//! `diagnose(rules, project?)` and `orphanExclusions(rules, options?)` of eess-ts
//! (`packages/ts/src/core/diagnose.ts`, `core/orphan-exclusions.ts`, eess main 8595143), natively:
//! what each rule cannot enforce, in eess-ts's precedence, and the `eess-exclude` comments that name
//! no rule. Built on the pieces the check gate already proves: `globs()`, the dead-glob walk and its
//! diagnosis (`vacuity.rs`), `assertionAdvice()`, `examinedUnits()`, the gate's zero-subjects and
//! empty-project texts, the kernel's exclusion-comment parser.
//!
//! What this engine cannot answer as eess-ts would is an error naming why, never a guess:
//! `project-unknown` (a rule that declares globs and names no project), and any query the pieces
//! decline.
use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value, json};

use super::Rule;
use super::queries;
use super::targets::{Forbidden, Targets};
use crate::project::Project;

/// The project a rule is read against, loaded, with what reading it needs.
pub struct Target<'a> {
    /// Which project it is (`eval::project_key`): one project is reported empty once per call.
    pub key: &'a str,
    pub project: &'a Project,
    pub world: &'a crate::rest::World<'a>,
    /// The project's unused exports, for the rules that read them.
    pub unused: &'a HashMap<String, Vec<(String, u32)>>,
}

/// A rule handed to `diagnose()`: its reading, its plan (what `globs()` and `describeRule()` read),
/// the project it is diagnosed against (`target`: the one `getProject()` names, else the one handed
/// to `diagnose()`), and the project its subjects are read from (`own`: for `crossProject(p)`, `p`,
/// which `getProject()` does not name).
pub struct Subject<'a> {
    pub rule: &'a Rule,
    pub plan: &'a Value,
    pub target: Option<Target<'a>>,
    pub own: Option<Target<'a>>,
}

/// Whether `builder.getProject()` names a project: every builder but `crossProject()`,
/// `tsconfig()` and `schemaFromSDL()`, which `diagnose()` reads against the project it is handed,
/// if any.
pub fn names_its_project(rule: &Rule) -> bool {
    rule.cross.is_none() && rule.head != "tsconfig" && rule.head != "schemaFromSDL"
}

/// Whether the rule reads its subjects from a project (`eval::project_key`): every rule but
/// `tsconfig()`'s, which reads a tsconfig file.
pub fn reads_a_project(rule: &Rule) -> bool {
    rule.head != "tsconfig"
}

/// The id `.rule({ id })` declares (the last such step's): `describeRule().id`.
pub fn declared_id(plan: &Value) -> Option<&str> {
    super::steps(plan)?
        .iter()
        .rev()
        .find(|step| super::name(step) == "rule")
        .and_then(|step| super::args(step).first())
        .and_then(|options| options.get("id"))
        .and_then(Value::as_str)
}

/// `DiagnosticFinding['kind']`, the kinds this engine reports.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    DeadGlob,
    NoCondition,
    ProjectUnknown,
    ProjectEmpty,
    ZeroSubjects,
    Inert,
    DeferredWarning,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::DeadGlob => "dead-glob",
            Kind::NoCondition => "no-condition",
            Kind::ProjectUnknown => "project-unknown",
            Kind::ProjectEmpty => "project-empty",
            Kind::ZeroSubjects => "zero-subjects",
            Kind::Inert => "inert",
            Kind::DeferredWarning => "deferred-warning",
        }
    }
}

/// A dead glob's site: where it is declared and what is wrong with it.
pub struct Glob {
    pub origin: String,
    pub glob: String,
    pub position: String,
    pub fault: &'static str,
    pub on_disk: Option<&'static str>,
}

/// One `DiagnosticFinding`.
pub struct Finding {
    pub kind: Kind,
    pub rule: String,
    pub glob: Option<Glob>,
    pub advice: String,
}

impl Finding {
    fn of(kind: Kind, rule: &str, advice: String) -> Finding {
        Finding {
            kind,
            rule: rule.to_string(),
            glob: None,
            advice,
        }
    }

    /// The finding as `diagnose()` writes it: its keys in the order eess-ts sets them (`kind, rule,
    /// origin, glob, position, fault, onDisk, advice`), an absent one left out.
    pub fn to_json(&self) -> Map<String, Value> {
        let mut out = Map::new();
        out.insert("kind".into(), self.kind.name().into());
        out.insert("rule".into(), self.rule.clone().into());
        if let Some(g) = &self.glob {
            out.insert("origin".into(), g.origin.clone().into());
            out.insert("glob".into(), g.glob.clone().into());
            out.insert("position".into(), g.position.clone().into());
            out.insert("fault".into(), g.fault.into());
            if let Some(on_disk) = g.on_disk {
                out.insert("onDisk".into(), on_disk.into());
            }
        }
        out.insert("advice".into(), self.advice.clone().into());
        out
    }
}

/// What `diagnose()` says of the rules it is handed.
#[derive(Default)]
pub struct Diagnosis {
    pub findings: Vec<Finding>,
    /// What meets each glob that a rule forbids an import by, `{"rule", "glob", "ground", "at"}`: for `doctor`, which shows the
    /// ones that the disk alone keeps alive.
    pub targets: Vec<Value>,
}

impl Diagnosis {
    /// What meets each of `forbidden`, the globs that the rule `name` forbids, and a finding for each that nothing does. Whether
    /// one of them is why the rule examined nothing.
    fn targets_of(
        &mut self,
        name: &str,
        forbidden: &[Forbidden],
        asked: &Targets,
    ) -> Result<bool, String> {
        let mut explains = false;
        for one in forbidden {
            let said = asked.ask(one)?;
            let mut target = said.entry;
            target["rule"] = name.into();
            self.targets.push(target);
            for dead in said.dead {
                explains |= dead.folder;
                self.findings.push(Finding {
                    kind: Kind::DeadGlob,
                    rule: name.to_string(),
                    glob: Some(Glob {
                        origin: one.origin.clone(),
                        glob: dead.glob,
                        position: "condition".to_string(),
                        fault: "no-match",
                        on_disk: Some(if dead.known {
                            "absent"
                        } else {
                            "not-determined"
                        }),
                    }),
                    advice: dead.advice,
                });
            }
        }
        Ok(explains)
    }
}

/// `ruleName(rule)`: `describeRule()`'s id, else its sentence. A family whose sentence
/// `describeRule()` does not compose here (a smell detector, `crossProject()`) is named by the
/// sentence the check gate names it by; a slice rule by the slices it resolves.
fn rule_name(rule: &Rule, plan: &Value, own: Option<&Target>) -> Result<String, String> {
    if let Some(id) = declared_id(plan).filter(|id| !id.is_empty()) {
        return Ok(id.to_string());
    }
    if let (Some(own), Some(crate::eval_rest::Whole::Slices { .. })) = (own, &rule.whole) {
        let context = super::context_of(own.project, own.world);
        if let Some((sentence, _)) = crate::eval_rest::slices_read(&context, rule) {
            return Ok(sentence);
        }
    }
    let sentence = match queries::describe_rule(rule, None) {
        Ok(described) => described["rule"].as_str().unwrap_or_default().to_string(),
        Err(_) if rule.siblings.is_some() || rule.duplicates.is_some() || rule.cross.is_some() => {
            rule.sentence.clone()
        }
        Err(reason) => return Err(reason),
    };
    if sentence.is_empty() {
        return Err("a rule with no id whose sentence this engine does not compose".to_string());
    }
    Ok(sentence)
}

/// `assertionAdvice()` when the rule asserts nothing, else `None`.
fn assertion(rule: &Rule, target: Option<&Target>) -> Result<Option<String>, String> {
    if let Some(cross) = &rule.cross {
        return Ok(crate::cross_project::asserts_nothing(cross));
    }
    // `smells.duplicateBodies()` does not override `TerminalBuilder.assertsSomething()`, which is
    // `true`: a duplicate-bodies detector always asserts.
    if rule.duplicates.is_some() {
        return Ok(None);
    }
    // A `GraphqlRuleBuilder` asserts something once it has a condition, whatever its project.
    if let Some(advice) = crate::graphql::assertion_advice(rule) {
        return Ok(rule.words.1.is_empty().then_some(advice));
    }
    let target =
        target.ok_or("assertionAdvice() of a rule read against no project is not ported")?;
    queries::assertion_advice(rule, target.project, target.world, target.unused)
}

/// `zeroSubjectsAdvice()` (`zeroSubjectsAdviceOf`): the family's words, whether or not the rule
/// examines anything (finding 5502): its unit (`examinedUnitNoun()`), the count of files its
/// project loaded where the builder names a project (`getProject()`: a schema rule and a
/// `tsconfig()` rule name none), its narrowing where the family knows it (`narrowingHint()`: a
/// smell detector's), and how its author declares it empty (`emptyDeclarationAdvice()`). The check
/// gate's zero-subjects finding opens with the same words.
fn zero_subjects_advice(rule: &Rule, target: &Target) -> String {
    use crate::eval_rest::Whole;
    let (noun, hint) = if let Some(duplicates) = &rule.duplicates {
        (
            "function bodies",
            Some(crate::smells::duplicates_narrowing(duplicates)),
        )
    } else if let Some(siblings) = &rule.siblings {
        ("sibling files", Some(crate::smells::narrowing(siblings)))
    } else if let Some(Whole::CrossLayer { .. }) = &rule.whole {
        ("layer pairs", None)
    } else {
        (crate::graphql::unit_noun(rule, 0), None)
    };
    let names_a_project = !matches!(
        (&rule.graphql, &rule.whole),
        (Some(crate::graphql::Family::Schema(_)), _) | (_, Some(Whole::Tsconfig { .. }))
    );
    let context = if names_a_project {
        let loaded = target.project.files.len();
        format!(
            " (the project loaded {loaded} file{})",
            if loaded == 1 { "" } else { "s" }
        )
    } else {
        String::new()
    };
    if let Some(fix) = super::unpaired::fix_of(rule) {
        return format!(
            "This rule examined 0 {noun}{context}, so it enforces nothing as written today. {fix}"
        );
    }
    let cause = hint.unwrap_or_else(|| {
        "Its own narrowing may have removed them — including any default it applies that you did not write.".to_string()
    });
    format!(
        "This rule examined 0 {noun}{context}, so it enforces nothing as written today. {cause} Either close the gap — widen the selector, or add the code it is waiting for — or declare the empty state with {} — a declaration is an assertion, not a silencer: it fails the day something does match.",
        rule.declaration.as_deref().unwrap_or(".expectEmpty()")
    )
}

/// `CrossProjectBuilder.examinedUnits()`: the keys of both sides, materialized; zero until two
/// sides are declared.
pub(crate) fn cross_examined(
    rule: &Rule,
    cross: &crate::cross_project::Cross,
    own: &Target,
) -> Result<usize, String> {
    if cross.sides.len() != 2 {
        return Ok(0);
    }
    // The gate stops at a declaration about a side the rule does not have, before it counts.
    let unbound = cross
        .expect_empty
        .iter()
        .chain(&cross.distinct_keys)
        .any(|side| !cross.sides.iter().any(|(name, _)| name == side));
    if unbound {
        return Err(
            "examinedUnits() of a crossProject() with a declaration about a side it does not have is not ported"
                .to_string(),
        );
    }
    let context = super::context_of(own.project, own.world);
    let mut subjects = |selection: &Rule| super::subjects_of(selection, own.project, &context);
    let examined = crate::cross_project::judge(rule, cross, &mut subjects).1;
    // A side's subject kept on a type read TypeScript's checker has not answered is no count
    // (finding 5815).
    context.declined("examinedUnits")?;
    Ok(examined)
}

/// `zeroSubjectsAdviceOf` for `crossProject()`: its unit is keys, it names no project (so no count
/// of loaded files), knows no narrowing, and is declared empty side by side.
const CROSS_ZERO_KEYS: &str = "This rule examined 0 keys, so it enforces nothing as written today. Its own narrowing may have removed them — including any default it applies that you did not write. Either close the gap — widen the selector, or add the code it is waiting for — or declare the empty state with .expectEmpty(sideName) for each side — a declaration is an assertion, not a silencer: it fails the day something does match.";

/// `zeroSubjectsFinding`: a rule that examined nothing, did not declare that, and does not assert
/// absence (for which examining nothing is the assertion). `own`: the project its subjects are
/// read from.
fn zero_subjects(rule: &Rule, name: &str, own: Option<&Target>) -> Result<Option<Finding>, String> {
    let own = own.ok_or("examinedUnits() of a rule read against no project is not ported")?;
    let examined = if let Some(cross) = &rule.cross {
        cross_examined(rule, cross, own)?
    } else if let Some(crate::eval_rest::Whole::Slices { .. }) = &rule.whole {
        let context = super::context_of(own.project, own.world);
        crate::eval_rest::slices_read(&context, rule).map_or(0, |(_, examined)| examined)
    } else {
        usize::try_from(queries::examined_units(
            rule,
            own.project,
            own.world,
            own.unused,
        )?)
        .map_err(|e| format!("examinedUnits(): {e}"))?
    };
    // `crossProject()` does not override `assertsCardinality()`, which is `false`.
    if examined != 0
        || queries::declares_empty(rule)
        || (rule.cross.is_none() && queries::asserts_cardinality(rule)?)
    {
        return Ok(None);
    }
    let advice = if rule.cross.is_some() {
        CROSS_ZERO_KEYS.to_string()
    } else {
        zero_subjects_advice(rule, own)
    };
    Ok(Some(Finding::of(Kind::ZeroSubjects, name, advice)))
}

/// The sites of a `globs()` tree, depth first, an opaque part left out (`globSitesOf`).
fn sites_of(tree: &Value) -> Vec<&Value> {
    fn walk<'v>(node: &'v Value, out: &mut Vec<&'v Value>) {
        for child in node["children"].as_array().into_iter().flatten() {
            if child.get("op").is_some() {
                walk(child, out);
            } else if child.get("opaque").is_none() {
                out.push(child);
            }
        }
    }
    let mut out = Vec::new();
    walk(tree, &mut out);
    out
}

/// A `globs()` leaf as the glob reader reads it.
fn site_of(leaf: &Value) -> Result<crate::vacuity::Site, String> {
    let glob = leaf["glob"].as_str().ok_or("a glob site with no text")?;
    let kind = leaf["kind"].as_str().ok_or("a glob site with no kind")?;
    Ok(crate::vacuity::declared_site(
        glob,
        kind,
        leaf["base"].as_str(),
        leaf["polarity"].as_str() != Some("negative"),
    ))
}

/// `isDeadGlobTree`: an `all` with a dead child, or an `any` (with children) all dead.
fn is_dead_tree(node: &Value, ground: &crate::vacuity::Ground) -> Result<bool, String> {
    let children = node["children"]
        .as_array()
        .ok_or("a glob tree with no children")?;
    let mut dead = Vec::with_capacity(children.len());
    for child in children {
        dead.push(if child.get("op").is_some() {
            is_dead_tree(child, ground)?
        } else if child.get("opaque").is_some() {
            false
        } else {
            ground.is_dead_site(&site_of(child)?)
        });
    }
    Ok(if node["op"] == "all" {
        dead.iter().any(|d| *d)
    } else {
        !dead.is_empty() && dead.iter().all(|d| *d)
    })
}

/// `isFaultPosition`: a selector or discovery glob decides what the rule examines.
fn fault_position(position: &str) -> Result<bool, String> {
    match position {
        "selector" | "discovery" => Ok(true),
        "condition" | "exclusion" => Ok(false),
        other => Err(format!("a glob at the position {other:?}")),
    }
}

/// Whether a `fault` of the site `leaf` is what the rule says of it: nothing meets the glob of a layer that it declares missing
/// (`.expectMissing()`). What is at fault in its text is told all the same, for no file could ever meet that.
fn is_declared(leaf: &Value, fault: &str) -> bool {
    leaf["declaredMissing"] == true && fault == "no-match"
}

/// `syntacticFindings`: the sites at a fault position whose text is at fault in any project.
fn syntactic_findings(name: &str, trees: &[Value]) -> Result<Vec<Finding>, String> {
    let mut out = Vec::new();
    for tree in trees {
        for leaf in sites_of(tree) {
            let position = leaf["position"].as_str().unwrap_or_default();
            if !fault_position(position)? {
                continue;
            }
            let site = site_of(leaf)?;
            let Some((fault, advice)) = crate::vacuity::syntactic(&site) else {
                continue;
            };
            out.push(Finding {
                kind: Kind::DeadGlob,
                rule: name.to_string(),
                glob: Some(Glob {
                    origin: leaf["origin"].as_str().unwrap_or_default().to_string(),
                    glob: leaf["glob"].as_str().unwrap_or_default().to_string(),
                    position: position.to_string(),
                    fault,
                    on_disk: None,
                }),
                advice: advice.to_string(),
            });
        }
    }
    Ok(out)
}

/// `deferredWarningFinding`: none unless the rule is a deferred warning (`asSeverity('warn', {
/// accepted })`) with a finding past its accepted list, which is told what `deferredWarningAdvice()`
/// tells it (`crate::deferred`, finding 5961): from the findings `violations()` gives and the
/// findings as collected, its repository found from the project's folder as its escalation finds
/// it.
fn deferred_warning(
    rule: &Rule,
    name: &str,
    target: Option<&Target>,
) -> Result<Option<Finding>, String> {
    let Some(accepted) = &rule.accepted else {
        return Ok(None);
    };
    let target = target.ok_or("deferred-warning: a deferred warning read against no project")?;
    if let Some(reason) = super::cannot_judge(rule, target.project, target.world) {
        return Err(reason);
    }
    let mut session = eess_kernel::Session::new(String::new());
    let outcome = super::evaluate(
        rule,
        target.project,
        target.world,
        target.unused,
        &mut session,
    );
    let breaching: Vec<&eess_kernel::Violation> = outcome
        .receipt
        .violations
        .iter()
        .filter(|v| v.severity == Some(eess_kernel::violation::Severity::Error))
        .collect();
    let root = target.project.roots.first().map(String::as_str);
    let advice =
        crate::deferred::advice(name, accepted.len(), &outcome.collected, &breaching, || {
            root.and_then(super::named_repository)
        });
    Ok(advice.map(|advice| Finding::of(Kind::DeferredWarning, name, advice)))
}

/// `diagnose(rules, project)`: each rule's findings in eess-ts's precedence. `Err`: a rule this
/// engine cannot diagnose as eess-ts would, by why.
///
/// An empty project is reported once per project object. `one_per_key`: two rules whose projects
/// have one key are one project (as `project(path)` caches it for a rule file); otherwise the caller
/// cannot say (a recording that writes a project by its path), and a second rule on an empty
/// project already reported is declined.
pub fn diagnose(subjects: &[Subject], one_per_key: bool) -> Result<Diagnosis, String> {
    let mut said = Diagnosis::default();
    let mut empty_projects: HashSet<&str> = HashSet::new();
    for subject in subjects {
        let rule = subject.rule;
        let target = subject.target.as_ref();
        let own = subject.own.as_ref();
        let name = rule_name(rule, subject.plan, own)?;
        let findings = &mut said.findings;
        let before = findings.len();
        if let Some(advice) = assertion(rule, target)? {
            findings.push(Finding::of(Kind::NoCondition, &name, advice));
        }
        // `crossProject()` does not override `TerminalBuilder.globs()`, which declares none.
        let trees: Vec<Value> = if rule.cross.is_some() {
            Vec::new()
        } else {
            match queries::globs(rule, subject.plan)? {
                Value::Array(trees) => trees,
                _ => return Err("globs() that is not a list".to_string()),
            }
        };
        let Some(target) = target else {
            if !trees.is_empty() {
                return Err(
                    "project-unknown: a rule that declares globs and names no project is not ported"
                        .to_string(),
                );
            }
            if findings.len() == before
                && let Some(finding) = zero_subjects(rule, &name, own)?
            {
                findings.push(finding);
            }
            continue;
        };
        if target.project.files.is_empty() {
            let first = empty_projects.insert(target.key);
            if !first && !one_per_key {
                return Err(
                    "project-empty: two rules name an empty project loaded from one tsconfig, and whether it is one project (reported once) or two (each reported) is not recorded"
                        .to_string(),
                );
            }
            if first {
                findings.push(Finding::of(
                    Kind::ProjectEmpty,
                    &name,
                    super::empty_project_advice(&target.project.config_path),
                ));
            }
            findings.extend(syntactic_findings(&name, &trees)?);
            continue;
        }
        let ground = target.world.ground();
        findings.extend(dead_glob_findings(rule, &name, &trees, ground)?);
        let mut explained = findings.len() > before;
        let forbidden = super::targets::forbidden(rule);
        if !forbidden.is_empty() {
            let context = super::context_of(target.project, target.world);
            explained |= said.targets_of(&name, &forbidden, &Targets::new(&context))?;
        }
        let findings = &mut said.findings;
        if !explained && let Some(finding) = zero_subjects(rule, &name, own)? {
            findings.push(finding);
        }
        // `inertAdvice()`: answered by `smells.inconsistentSiblings()` alone.
        if rule.siblings.is_some() {
            let advice = queries::inert_advice(rule, target.project, target.world)?;
            if let Some(advice) = advice.as_str().filter(|a| !a.is_empty()) {
                findings.push(Finding::of(Kind::Inert, &name, advice.to_string()));
            }
        }
        if let Some(finding) = deferred_warning(rule, &name, Some(target))? {
            findings.push(finding);
        }
        target.world.followed_all(Ok(()))?;
    }
    Ok(said)
}

/// The dead-glob findings of one rule's glob trees over a project that has files: each site at a
/// fault position, in a tree that is dead, that the ground diagnoses. Whether the rule asserts
/// cardinality is asked once, at the first dead site.
fn dead_glob_findings(
    rule: &Rule,
    name: &str,
    trees: &[Value],
    ground: &crate::vacuity::Ground,
) -> Result<Vec<Finding>, String> {
    let mut findings = Vec::new();
    let mut cardinal: Option<bool> = None;
    for tree in trees {
        if !is_dead_tree(tree, ground)? {
            continue;
        }
        for leaf in sites_of(tree) {
            let position = leaf["position"].as_str().unwrap_or_default();
            if !fault_position(position)? {
                continue;
            }
            let site = site_of(leaf)?;
            if !ground.is_dead_site(&site) {
                continue;
            }
            let asserts = match cardinal {
                Some(asserts) => asserts,
                None => *cardinal.insert(queries::asserts_cardinality(rule)?),
            };
            let Some(diagnosis) = ground.diagnosis(&site, asserts) else {
                continue;
            };
            if is_declared(leaf, diagnosis.fault) {
                continue;
            }
            findings.push(Finding {
                kind: Kind::DeadGlob,
                rule: name.to_string(),
                glob: Some(Glob {
                    origin: leaf["origin"].as_str().unwrap_or_default().to_string(),
                    glob: leaf["glob"].as_str().unwrap_or_default().to_string(),
                    position: position.to_string(),
                    fault: diagnosis.fault,
                    on_disk: diagnosis.on_disk,
                }),
                advice: diagnosis.advice,
            });
        }
    }
    Ok(findings)
}

/// `zeroSubjectsAdvice()` of an eess-ts builder over its own project (`zeroSubjectsAdviceOf`, whose
/// count of loaded files is the engine's; finding 4675), whether or not the rule examines anything
/// (finding 5502).
pub fn zero_subjects_advice_of(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
    unused: &HashMap<String, Vec<(String, u32)>>,
) -> Result<String, String> {
    if rule.cross.is_some() {
        return Ok(CROSS_ZERO_KEYS.to_string());
    }
    let target = Target {
        key: "",
        project,
        world,
        unused,
    };
    Ok(zero_subjects_advice(rule, &target))
}

/// What `diagnose()` reads of a rule it is handed through the rule's own methods, answered by the
/// host as `diagnose.ts` reads each (`describeRule`, `assertsSomething`, `assertionAdvice` with
/// `TerminalBuilder`'s own as its fallback, `globs` with `[]` as its fallback, `examinedUnits`,
/// `declaresEmpty`, `assertsCardinality`, `zeroSubjectsAdvice`, `inertAdvice`,
/// `deferredWarningAdvice`): the method's answer, `null` for a rule that has no such method.
pub trait Asked {
    fn method(&mut self, rule: usize, name: &str) -> Result<Value, String>;
}

/// A project a rule handed to `diagnose()` is read against (`rule.getProject?.() ?? project`):
/// loaded, with its `tsConfigPath` as the host's object names it.
pub struct Read<'a> {
    pub project: &'a Project,
    pub world: &'a crate::rest::World<'a>,
    pub config: &'a str,
}

/// `diagnose(rules, project?)` of `rules` rules the host holds (eess-ts's `diagnose.ts`, eess main
/// 8595143, finding 4675): what each rule says of itself is its own method's answer, asked of the
/// host when `diagnose.ts` asks it; what the project says (loaded nothing, which globs can never
/// match and why) is this engine's. `targets`: each rule's project, by its number in `projects`
/// (one object, one number: an empty project is reported once per object).
pub fn diagnose_asked(
    rules: usize,
    targets: &[Option<usize>],
    projects: &[Read],
    host: &mut dyn Asked,
) -> Result<Diagnosis, String> {
    let contexts = projects
        .iter()
        .map(|read| super::context_of(read.project, read.world));
    let contexts: Vec<_> = contexts.collect();
    let grounds: Vec<Targets> = contexts.iter().map(Targets::new).collect();
    let mut said = Diagnosis::default();
    let mut empty_projects: HashSet<usize> = HashSet::new();
    let text = |v: Value| v.as_str().map(str::to_string);
    for i in 0..rules {
        // `ruleName(rule)`: `describeRule()`'s id, else its rule, else 'unnamed rule'.
        let described = host.method(i, "describeRule")?;
        let nonempty = |k: &str| {
            described[k]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        let name = nonempty("id")
            .or_else(|| nonempty("rule"))
            .unwrap_or_else(|| "unnamed rule".to_string());
        let target = targets.get(i).copied().flatten();
        let findings = &mut said.findings;
        let before = findings.len();
        if host.method(i, "assertsSomething")? == Value::Bool(false) {
            let advice = text(host.method(i, "assertionAdvice")?)
                .ok_or("assertionAdvice() that is not a text")?;
            findings.push(Finding::of(Kind::NoCondition, &name, advice));
        }
        let trees: Vec<Value> = match host.method(i, "globs")? {
            Value::Array(trees) => trees,
            _ => return Err("globs() that is not a list".to_string()),
        };
        let zero = |host: &mut dyn Asked| -> Result<Option<Finding>, String> {
            let examined = host.method(i, "examinedUnits")?;
            if examined.is_null() || examined.as_f64() != Some(0.0) {
                return Ok(None);
            }
            if host.method(i, "declaresEmpty")? == Value::Bool(true)
                || host.method(i, "assertsCardinality")? == Value::Bool(true)
            {
                return Ok(None);
            }
            let advice = text(host.method(i, "zeroSubjectsAdvice")?).unwrap_or_else(|| {
                "this rule examined 0 units, so it enforces nothing as written today.".to_string()
            });
            Ok(Some(Finding::of(Kind::ZeroSubjects, &name, advice)))
        };
        let Some(k) = target else {
            if !trees.is_empty() {
                findings.push(Finding::of(
                    Kind::ProjectUnknown,
                    &name,
                    "this rule declares globs but cannot say which project it was built against, so they were not checked. A builder constructed directly rather than through its entry point has no project to report".to_string(),
                ));
                findings.extend(syntactic_findings(&name, &trees)?);
            }
            if findings.len() == before
                && let Some(finding) = zero(host)?
            {
                findings.push(finding);
            }
            continue;
        };
        let read = projects
            .get(k)
            .ok_or("a rule's project that the host did not send")?;
        if read.project.files.is_empty() {
            if empty_projects.insert(k) {
                findings.push(Finding::of(
                    Kind::ProjectEmpty,
                    &name,
                    super::empty_project_advice(read.config),
                ));
            }
            findings.extend(syntactic_findings(&name, &trees)?);
            continue;
        }
        let ground = read.world.ground();
        for tree in &trees {
            if !is_dead_tree(tree, ground)? {
                continue;
            }
            for leaf in sites_of(tree) {
                let position = leaf["position"].as_str().unwrap_or_default();
                if !fault_position(position)? {
                    continue;
                }
                let site = site_of(leaf)?;
                if !ground.is_dead_site(&site) {
                    continue;
                }
                let cardinal = host.method(i, "assertsCardinality")? == Value::Bool(true);
                let Some(diagnosis) = ground.diagnosis(&site, cardinal) else {
                    continue;
                };
                if is_declared(leaf, diagnosis.fault) {
                    continue;
                }
                findings.push(Finding {
                    kind: Kind::DeadGlob,
                    rule: name.clone(),
                    glob: Some(Glob {
                        origin: leaf["origin"].as_str().unwrap_or_default().to_string(),
                        glob: leaf["glob"].as_str().unwrap_or_default().to_string(),
                        position: position.to_string(),
                        fault: diagnosis.fault,
                        on_disk: diagnosis.on_disk,
                    }),
                    advice: diagnosis.advice,
                });
            }
        }
        let mut explained = findings.len() > before;
        // Asked of a rule alone that has a glob for what a module imports.
        let of_imports = |leaf: &&Value| leaf["kind"] == "import-target";
        if trees
            .iter()
            .any(|tree| sites_of(tree).iter().any(of_imports))
        {
            let forbidden = host.method(i, "forbiddenTargets")?;
            let forbidden = forbidden.as_array().into_iter().flatten();
            let forbidden = forbidden.map(|one| {
                Forbidden::read(one)
                    .ok_or_else(|| format!("a forbidden target that is none: {one}"))
            });
            let forbidden = forbidden.collect::<Result<Vec<_>, _>>()?;
            explained |= said.targets_of(&name, &forbidden, &grounds[k])?;
        }
        let findings = &mut said.findings;
        if !explained && let Some(finding) = zero(host)? {
            findings.push(finding);
        }
        // `adviceFinding`: `undefined` and `''` alike say nothing.
        for (method, kind) in [
            ("inertAdvice", Kind::Inert),
            ("deferredWarningAdvice", Kind::DeferredWarning),
        ] {
            if let Some(advice) = text(host.method(i, method)?).filter(|a| !a.is_empty()) {
                findings.push(Finding::of(kind, &name, advice));
            }
        }
    }
    Ok(said)
}

/// One `OrphanExclusion`.
pub struct Orphan {
    pub rule_id: String,
    pub file: String,
    pub line: u32,
    pub advice: String,
}

impl Orphan {
    /// As `orphanExclusions()` returns it.
    pub fn to_json(&self) -> Value {
        json!({ "ruleId": self.rule_id, "file": self.file, "line": self.line, "advice": self.advice })
    }
}

/// `scopeNote(options)`: said when only some rule files were checked.
fn scope_note(checked: Option<u64>, total: Option<u64>) -> String {
    let Some(checked) = checked else {
        return String::new();
    };
    if total.is_some_and(|total| checked >= total) {
        return String::new();
    }
    let files = if checked == 1 { "file" } else { "files" };
    format!(
        "Checked against {checked} rule {files} only — if this id is declared in a rule file that was not inspected, this report is a false positive and the comment is working. Pass every rule file to be sure. "
    )
}

/// `orphanExclusions(rules, { ruleFilesChecked, ruleFilesTotal })`. `ids`: each rule's
/// `describeRule().id`; `projects`: the projects the rules name (`getProject()`), each once, in the
/// order first named. Their files are read in the project's order, as `getSourceFiles()` lists them.
pub fn orphan_exclusions(
    ids: &[Option<&str>],
    projects: &[&Project],
    checked: Option<u64>,
    total: Option<u64>,
) -> Vec<Orphan> {
    let declared: HashSet<&str> = ids
        .iter()
        .flatten()
        .filter(|id| !id.is_empty())
        .copied()
        .collect();
    // `mayHoldDirective`: only a file that names the directive is parsed.
    fn directives(
        file: &crate::project::File,
    ) -> &[eess_kernel::exclusion_comments::ExclusionComment] {
        if file.facts.source.contains("eess-exclude") {
            &file.facts.waivers.exclusions
        } else {
            &[]
        }
    }
    if declared.is_empty() {
        let first = projects.iter().flat_map(|p| &p.files).find_map(|file| {
            directives(file)
                .first()
                .map(|comment| (file.path.clone(), comment.line))
        });
        return first
            .map(|(file, line)| Orphan {
                rule_id: "(none declared)".to_string(),
                file,
                line,
                advice: "No rule declares an id, so **every** inline `// eess-exclude` comment in this project is inert — a comment can only match a rule that carries `.rule({ id })`. Add ids to the rules these comments name, or delete the comments. Reported once rather than per comment: one cause, one finding.".to_string(),
            })
            .into_iter()
            .collect();
    }
    let note = scope_note(checked, total);
    let mut found = Vec::new();
    let mut seen: HashSet<(String, String, u32)> = HashSet::new();
    for project in projects {
        for file in &project.files {
            for comment in directives(file) {
                if declared.contains(comment.rule_id.as_str())
                    || !seen.insert((comment.rule_id.clone(), file.path.clone(), comment.line))
                {
                    continue;
                }
                found.push(Orphan {
                    advice: format!(
                        "{note}This exclusion names '{}', which no rule declares — so it suppresses nothing and the rule it was meant to waive is being enforced here. Either correct the id to a rule that exists, or delete the comment. The commonest cause is a rule that was renamed: nothing reports this at check time, because a comment is only read in a file that already produced a finding for that rule.",
                        comment.rule_id
                    ),
                    rule_id: comment.rule_id.clone(),
                    file: file.path.clone(),
                    line: comment.line,
                });
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host whose rules answer from a table: `(rule, method) → value`, `null` otherwise.
    struct Table(HashMap<(usize, &'static str), Value>, Vec<(usize, String)>);

    impl Asked for Table {
        fn method(&mut self, rule: usize, name: &str) -> Result<Value, String> {
            self.1.push((rule, name.to_string()));
            Ok(self
                .0
                .iter()
                .find(|((r, m), _)| *r == rule && *m == name)
                .map_or(Value::Null, |(_, v)| v.clone()))
        }
    }

    fn site(glob: &str, position: &str) -> Value {
        json!([{ "op": "any", "children": [{
            "glob": glob, "kind": "file-path", "polarity": "positive", "position": position,
            "origin": format!("resideInFile(\"{glob}\")"),
        }] }])
    }

    #[test]
    fn a_hosted_rule_is_diagnosed_from_its_own_answers_and_its_project_s_files() {
        let dir =
            std::env::temp_dir().join(format!("eess-ts-diagnose-asked-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        std::fs::write(dir.join("src/a.ts"), "export const a = 1\n").unwrap();
        let dir = std::fs::canonicalize(&dir).unwrap();
        let config = dir.join("tsconfig.json").to_string_lossy().into_owned();
        let plan = json!({ "chain": [{ "name": "project", "args": [config] }] });
        let project = crate::loading::shared(&plan, &dir.to_string_lossy()).unwrap();
        let world = crate::rest::World::new(&project);
        let read = [Read {
            project: &project,
            world: &world,
            config: &config,
        }];
        let mut table = Table(
            HashMap::from([
                ((0, "describeRule"), json!({ "id": "plain" })),
                ((0, "globs"), site("**/nowhere/**", "selector")),
                ((1, "describeRule"), json!({ "id": "ratchet" })),
                ((1, "globs"), site("**/nowhere/**", "selector")),
                ((1, "assertsCardinality"), json!(true)),
                ((1, "examinedUnits"), json!(0)),
                ((2, "describeRule"), json!({ "rule": "no project" })),
                ((2, "globs"), site("./src/**", "selector")),
                ((3, "describeRule"), json!({ "id": "advised" })),
                ((3, "globs"), json!([])),
                ((3, "inertAdvice"), json!("cannot fire")),
                ((3, "deferredWarningAdvice"), json!("")),
            ]),
            Vec::new(),
        );
        let found =
            diagnose_asked(4, &[Some(0), Some(0), None, Some(0)], &read, &mut table).unwrap();
        let said: Vec<(&str, &str, Option<&str>)> = found
            .findings
            .iter()
            .map(|f| {
                (
                    f.kind.name(),
                    f.rule.as_str(),
                    f.glob.as_ref().map(|g| g.fault),
                )
            })
            .collect();
        // A dead selector reported; the same under a cardinality rule skipped when the disk does
        // not contradict it, and its emptiness is what it asserts; a rule with no project told so,
        // and a glob dead in any project still named; an advice of the rule's own reported, an
        // empty one not.
        assert_eq!(
            said,
            [
                ("dead-glob", "plain", Some("no-match")),
                ("project-unknown", "no project", None),
                ("dead-glob", "no project", Some("dot-segment")),
                ("inert", "advised", None),
            ]
        );
        assert!(
            !table.1.contains(&(1, "zeroSubjectsAdvice".to_string())),
            "a cardinality rule over nothing is not told it examined nothing"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_scope_note_is_said_only_for_a_partial_view() {
        assert_eq!(scope_note(None, None), "");
        assert_eq!(scope_note(Some(2), Some(2)), "");
        assert!(scope_note(Some(1), None).starts_with("Checked against 1 rule file only"));
        assert!(scope_note(Some(2), Some(3)).starts_with("Checked against 2 rule files only"));
    }

    #[test]
    fn a_finding_writes_its_keys_in_diagnose_order_and_leaves_out_what_is_absent() {
        let finding = Finding {
            kind: Kind::DeadGlob,
            rule: "r".to_string(),
            glob: Some(Glob {
                origin: "o".to_string(),
                glob: "g".to_string(),
                position: "selector".to_string(),
                fault: "unanchored",
                on_disk: None,
            }),
            advice: "a".to_string(),
        };
        let keys: Vec<String> = finding.to_json().keys().cloned().collect();
        assert_eq!(
            keys,
            [
                "kind", "rule", "origin", "glob", "position", "fault", "advice"
            ]
        );
    }
}
