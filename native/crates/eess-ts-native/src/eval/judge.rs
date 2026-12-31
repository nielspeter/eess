//! One rule judged ([`judge`]): first what eess-ts says about the rule itself before it selects
//! anything (a rule that asserts nothing, an empty project, a glob that can never match), then the
//! subjects its selection keeps ([`Selection`]), then each of its conditions over them. The
//! kernel's filters run on the findings afterwards ([`super::filtered`]).
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};

use serde_json::Value;

use super::{
    Body, Cond, Context, Counted, Finding, NO_ID, Named, Pred, Rule, asserts_absence, base_name,
    class_metric_identity, code_lines_between, context_of, edge_identity, empty_project_advice,
    host_mark, host_mark_text, host_match_candidates, host_search_candidates, host_searches,
    js_number, property_reads, reads_subject, refused_undecided, shape_of, subjects_of,
    typed_conds, under, verb,
};
use crate::eval_rest::El;
use crate::misread::Misread;
use crate::project::{File, Project};
use crate::reader::Site;

pub(super) mod host_order;

const UNSUPPRESSABLE: &str = eess_kernel::violation::UNSUPPRESSABLE;

/// `InconsistentSiblingsBuilder.assertionAdvice()`.
pub(crate) const NO_PATTERN: &str = "this detector has no pattern, so it detects nothing and can never fail. Add .forPattern(...), or use smells.duplicateBodies() for patternless duplicate detection.";

/// Where a finding about a rule that asserts nothing tells its reader to read on.
pub(super) const ASSERTS_NOTHING_DOCS: &str = "https://github.com/nielspeter/eess/blob/main/docs/violation-reporting.md#a-rule-must-assert-something";

/// The rule as a finding about it names it (`describeRule().rule`, [`super::described`]).
fn rule_name(rule: &Rule) -> String {
    super::described(rule)
}

/// The rule judged on the project: its findings as collected, before the kernel's filters; what
/// it examined is set on `counted`.
pub(super) fn judge(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
    unused: &HashMap<String, Vec<(String, u32)>>,
    counted: &Cell<Counted>,
) -> Vec<Finding> {
    // Every finding returned before the subjects are counted is about the rule itself, and
    // eess-ts's receipt for those says zero examined.
    counted.set(Counted {
        examined: Some(0),
        ..Counted::default()
    });
    // A schema rule reads no project: `GraphqlRuleBuilder`'s gates and conditions, on its schema.
    if let Some((found, examined)) = crate::graphql::judge_schema(rule) {
        counted.set(Counted {
            examined: Some(examined),
            declared_empty: rule.expect_empty && examined == 0 && !rule.words.1.is_empty(),
            files: None,
        });
        return found;
    }
    let context = context_of(project, world);
    // A structural condition handed to a rule whose elements are not ts-morph nodes is refused by
    // name, whatever the rule selects (finding 5560).
    if let Some(node) = rule.conds.iter().find_map(|c| match c {
        Cond::Node(node) | Cond::Fn(crate::fn_eval::FnCond::Node(node)) => Some(node),
        _ => None,
    }) {
        node.refuse(&context);
        return Vec::new();
    }
    if let Some(cross) = &rule.cross {
        return judge_cross(rule, cross, &context, counted);
    }
    if let Some(duplicates) = &rule.duplicates
        && !project.files.is_empty()
    {
        return judge_duplicates(rule, duplicates, &context, counted);
    }
    if let Some(siblings) = &rule.siblings
        && let Some(found) = judge_siblings(rule, siblings, &context, counted)
    {
        return found;
    }
    if let Some(found) = asserts_nothing(rule, &context) {
        return vec![found];
    }
    // A project that loaded nothing answers every rule the same way, whatever the rule asks.
    if project.files.is_empty() && rule.head != "tsconfig" {
        return vec![empty_project(rule, project)];
    }
    if let Some(found) = dead_layers(rule, &context, counted) {
        return found;
    }
    let mut found = if rule.whole.is_some() {
        let (mut found, examined) = crate::eval_rest::judge_whole(&context, rule);
        let nothing = examined.count == 0;
        counted.set(Counted {
            examined: Some(examined.count),
            declared_empty: nothing && super::missing::compares_nothing(rule),
            files: examined.files,
        });
        if nothing {
            found.extend(super::unpaired::of(rule, &context, &found));
        }
        found
    } else {
        judge_selected(rule, unused, &context, counted)
    };
    found.extend(super::missing::of(rule, &context));
    found.extend(super::asks_nothing::of(rule));
    found
}

/// `crossProject()`: `assertionLessFinding` for a rule with no condition (gate-first: not its
/// selector, not the project), the host's keys a side asks for, else the sides judged.
fn judge_cross(
    rule: &Rule,
    cross: &crate::cross_project::Cross,
    context: &Context,
    counted: &Cell<Counted>,
) -> Vec<Finding> {
    let project = context.project;
    if let Some(advice) = crate::cross_project::asserts_nothing(cross) {
        let name = rule_name(rule);
        let message = format!("{advice} {UNSUPPRESSABLE}");
        return vec![Finding {
            docs: Some(ASSERTS_NOTHING_DOCS.to_string()),
            ..Finding::about_rule(
                rule,
                name.clone(),
                name,
                message.clone(),
                message,
                crate::shapes::ASSERTS_NOTHING,
            )
        }];
    }
    // A side keyed by a function the adopter wrote: the first judgement names its calls, and
    // the host's keys are set on the rule before it is judged again (decision record 4340).
    let keys: Vec<Finding> = cross
        .sides
        .iter()
        .filter_map(|(_, source)| match source {
            crate::cross_project::Source::Selection(
                selection,
                crate::cross_project::KeyFn::Host(host),
            ) if !host.answered() => {
                // Each subject as a host's element is handed: a call, a class, a function.
                let elements: Vec<Value> = subjects_of(selection, project, context)
                    .iter()
                    .map(|s| match selection.head.as_str() {
                        "classes" => project.files.iter().find(|f| f.path == s.file).map_or_else(
                            || serde_json::json!({ "file": s.file, "class": s.at.0 }),
                            |f| crate::host_view::element(f, Some(s.at.0 as usize)),
                        ),
                        "functions" => project
                            .files
                            .iter()
                            .find(|f| f.path == s.file)
                            .and_then(|f| f.functions().iter().find(|g| (g.start, g.end) == s.at))
                            .map_or_else(
                                || serde_json::json!({ "file": s.file, "function": [s.at.0, s.at.1] }),
                                |g| crate::host_view::function_element(&s.file, g),
                            ),
                        _ => project
                            .files
                            .iter()
                            .find(|f| f.path == s.file)
                            .and_then(|f| {
                                let call = f.facts.call_list.iter().find(|c| (c.start, c.end) == s.at)?;
                                Some(crate::host_view::call_element(f, call))
                            })
                            .unwrap_or_else(|| serde_json::json!({ "file": s.file, "call": [s.at.0, s.at.1] })),
                    })
                    .collect();
                Some(host_mark(
                    rule,
                    serde_json::json!({ "key": host.id, "elements": elements }),
                ))
            }
            _ => None,
        })
        .collect();
    if !keys.is_empty() {
        return keys;
    }
    let mut files = BTreeSet::new();
    let mut subjects = |selection: &Rule| {
        let of_side = subjects_of(selection, project, context);
        files.extend(of_side.iter().map(|s| s.file.clone()));
        of_side
    };
    let (found, examined) = crate::cross_project::judge(rule, cross, &mut subjects);
    let declares_empty = cross
        .sides
        .iter()
        .all(|(side, _)| cross.expect_empty.contains(side));
    counted.set(Counted {
        examined: Some(examined),
        declared_empty: examined == 0 && declares_empty,
        files: Some(files),
    });
    found
}

/// What a detector examined, set on `counted`; how many units that is.
fn counted_in(rule: &Rule, counted: &Cell<Counted>, examined: super::Units) -> usize {
    let count = examined.count;
    counted.set(Counted {
        examined: Some(count),
        declared_empty: count == 0 && rule.expect_empty,
        files: examined.files,
    });
    count
}

/// `smells.duplicateBodies()` over a project that loaded files.
fn judge_duplicates(
    rule: &Rule,
    duplicates: &crate::smells::Duplicates,
    context: &Context,
    counted: &Cell<Counted>,
) -> Vec<Finding> {
    let misread = crate::smells::misread_folders(context, rule, &duplicates.folders);
    if !misread.is_empty() {
        return misread;
    }
    // `cannot_judge` declined the rule before it is judged where the detector cannot answer.
    let (found, examined) =
        crate::smells::detect_duplicates(context, rule, duplicates).unwrap_or_default();
    let examined = counted_in(rule, counted, examined);
    if found.is_empty() && examined == 0 && !rule.expect_empty {
        let loaded = context.project.files.len();
        let message = format!(
            "This rule examined 0 function bodies (the project loaded {loaded} file{}), so it enforces nothing as written today. {} Either close the gap — widen the selector, or add the code it is waiting for — or declare the empty state with {} — a declaration is an assertion, not a silencer: it fails the day something does match. {UNSUPPRESSABLE} If the rule genuinely has nothing to check, declare that instead — a declaration is an assertion that expires, where deleting the rule is not.",
            if loaded == 1 { "" } else { "s" },
            crate::smells::duplicates_narrowing(duplicates),
            rule.declaration.as_deref().unwrap_or(".expectEmpty()")
        );
        let name = rule_name(rule);
        return vec![Finding::about_rule(
            rule,
            name.clone(),
            name,
            message.clone(),
            message,
            crate::shapes::VACUITY,
        )];
    }
    found
}

/// `smells.inconsistentSiblings()`: `None` for a detector with a pattern over a project that
/// loaded nothing, which is answered as every rule is.
fn judge_siblings(
    rule: &Rule,
    siblings: &crate::smells::Siblings,
    context: &Context,
    counted: &Cell<Counted>,
) -> Option<Vec<Finding>> {
    let name = rule_name(rule);
    let about_the_rule = |message: String, docs: Option<&str>| Finding {
        docs: docs.map(str::to_string),
        ..Finding::about_rule(
            rule,
            name.clone(),
            name.clone(),
            message.clone(),
            message,
            // `assertionLessFinding` when it says where to read on, a vacuity finding otherwise.
            if docs.is_some() {
                crate::shapes::ASSERTS_NOTHING
            } else {
                crate::shapes::VACUITY
            },
        )
    };
    if siblings.pattern.is_none() {
        return Some(vec![about_the_rule(
            format!("{NO_PATTERN} {UNSUPPRESSABLE}"),
            Some(ASSERTS_NOTHING_DOCS),
        )]);
    }
    // A project that loaded nothing is answered below, as for every rule.
    if context.project.files.is_empty() {
        return None;
    }
    let misread = crate::smells::misread_folders(context, rule, &siblings.folders);
    if !misread.is_empty() {
        return Some(misread);
    }
    // `cannot_judge` declined the rule before it is judged where the detector cannot answer.
    let (mut found, examined) = crate::smells::detect(context, rule, siblings).unwrap_or_default();
    let examined = counted_in(rule, counted, examined);
    if found.is_empty() && examined == 0 && !rule.expect_empty {
        let loaded = context.project.files.len();
        let message = format!(
            "This rule examined 0 sibling files (the project loaded {loaded} file{}), so it enforces nothing as written today. {} Either close the gap — widen the selector, or add the code it is waiting for — or declare the empty state with {} — a declaration is an assertion, not a silencer: it fails the day something does match. {UNSUPPRESSABLE} If the rule genuinely has nothing to check, declare that instead — a declaration is an assertion that expires, where deleting the rule is not.",
            if loaded == 1 { "" } else { "s" },
            crate::smells::narrowing(siblings),
            rule.declaration.as_deref().unwrap_or(".expectEmpty()")
        );
        return Some(vec![about_the_rule(message, None)]);
    }
    // `detect()`'s inert finding, where `inertEmitEnabled()` says to emit it: none today but
    // through a subclass that overrides it (`INERT_FINDING_EMIT`).
    if found.is_empty() && siblings.inert_emit {
        let advice = crate::smells::inert_advice(context, rule, siblings).unwrap_or_default();
        if !advice.is_empty() {
            found.push(Finding {
                rule: rule.sentence.clone(),
                element: crate::smells::inert_element(siblings),
                because: rule.because.clone(),
                keys: Some(crate::shapes::INERT),
                ..about_the_rule(advice, None)
            });
        }
    }
    // `.expectEmpty()` over sibling files that exist: the expired declaration comes first, the
    // rule's own findings after (eess-ts's `terminal-execution.ts`).
    if examined > 0 && rule.expect_empty {
        let declaration = rule.declaration.as_deref().unwrap_or(".expectEmpty()");
        let noun = if examined == 1 {
            "sibling file"
        } else {
            "sibling files"
        };
        found.insert(
            0,
            Finding {
                suggestion: Some(format!(
                    "Remove {declaration} and let the rule enforce itself — it has something to check now, whether because the code changed, because the selection widened, or because an upgrade changed what this rule reads. If instead the selection is wider than you meant, narrow it and keep the declaration. The rule's own violations are reported as separate findings under the same rule id. {UNSUPPRESSABLE}"
                )),
                ..about_the_rule(
                    format!(
                        "{declaration} asserted this rule examines nothing, and it examined {examined} {noun}."
                    ),
                    None,
                )
            },
        );
    }
    Some(found)
}

/// `assertionLessFinding`: a rule with no condition (or a predicate written after `.should()`, or
/// a whole-project rule that asserts nothing) cannot fail, and is told so before anything else is
/// looked at.
fn asserts_nothing(rule: &Rule, context: &Context) -> Option<Finding> {
    let whole_gate = crate::eval_rest::whole_asserts_nothing(context, rule);
    if whole_gate.is_none()
        && (rule.whole.is_some()
            || rule.siblings.is_some()
            || rule.duplicates.is_some()
            || (!rule.conds.is_empty() && rule.misplaced.is_empty()))
    {
        return None;
    }
    let names = rule
        .misplaced
        .iter()
        .map(|d| format!("\"{d}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let one = rule.misplaced.len() == 1;
    let verb = if one {
        "is a predicate, which filters"
    } else {
        "are predicates, which filter"
    };
    let it = if one { "it" } else { "them" };
    let advice: String = if let Some((_, advice)) = &whole_gate {
        (*advice).to_string()
    } else if let Some(advice) = crate::graphql::assertion_advice(rule) {
        advice
    } else if !rule.reached_should {
        "this rule never reached .should(), so it asserts nothing and can never fail. Add .should() and a condition, or delete the rule.".to_string()
    } else if !rule.misplaced.is_empty() && !rule.conds.is_empty() {
        format!(
            "this rule's {names} {verb} subjects rather than asserting anything about them, and {} after .should() — so {it} narrowed the selection this rule's conditions are evaluated over, and if that narrowed it to nothing the conditions hold vacuously. Move {it} before .should(), where the filtering is explicit.",
            if one { "it comes" } else { "they come" }
        )
    } else if !rule.misplaced.is_empty() {
        format!(
            "this rule asserts nothing: {names} {verb} subjects rather than asserting anything about them. Move {it} before .should(), then add a condition."
        )
    } else {
        "this rule reached .should() but no condition follows, so it asserts nothing and can never fail. Add a condition after .should() — or, if this rule is generated from configuration, skip generating it when there is nothing to assert; if it comes from a preset (ruleId \"preset/...\"), report it to the preset's author.".to_string()
    };
    let class = match rule.head.as_str() {
        "modules" => "ModuleRuleBuilder",
        "classes" => "ClassRuleBuilder",
        "functions" => "FunctionRuleBuilder",
        "calls" => "CallRuleBuilder",
        "types" => "TypeRuleBuilder",
        _ => "JsxRuleBuilder",
    };
    // The sentence of a rule with no condition is its selection alone.
    let selection = if rule.conds.is_empty() {
        rule.sentence
            .trim_end()
            .trim_end_matches("should")
            .trim_end()
    } else {
        rule.sentence.as_str()
    };
    let name = if rule.id != NO_ID {
        rule.id.clone()
    } else if let Some((named, _)) = &whole_gate {
        named.clone()
    } else if !selection.is_empty() {
        selection.to_string()
    } else {
        class.to_string()
    };
    let message = format!("{advice} {UNSUPPRESSABLE}");
    Some(Finding {
        docs: Some(ASSERTS_NOTHING_DOCS.to_string()),
        ..Finding::about_rule(
            rule,
            name.clone(),
            name,
            message.clone(),
            message,
            crate::shapes::ASSERTS_NOTHING,
        )
    })
}

/// `emptyProjectViolation`: what every rule over a project that loaded no file is told.
fn empty_project(rule: &Rule, project: &Project) -> Finding {
    let cardinal = !rule.conds.is_empty()
        && rule.conds.iter().all(|c| {
            matches!(c, Cond::NotExist) || matches!(c, Cond::Rest(r) if r.asserts_cardinality())
        });
    let advice = empty_project_advice(&project.config_path);
    // `${capitalize(emptyProjectAdvice(project))}. ${tail}`: the advice opens with an ASCII letter.
    let message = format!(
        "{}{}. {UNSUPPRESSABLE}",
        advice[..1].to_uppercase(),
        &advice[1..]
    );
    // A slice rule with no id is named by its own sentence, which this engine otherwise composes
    // only once it has slices.
    let slices_named = (rule.id == NO_ID)
        .then(|| crate::eval_rest::empty_slice_sentence(rule))
        .flatten();
    let by_id = rule.globbed || cardinal || rule.whole.is_some() || rule.expect_empty;
    let name = match &slices_named {
        Some(sentence) => sentence.clone(),
        None if by_id => rule.id.clone(),
        None => rule.sentence.clone(),
    };
    // `emptyProjectViolation`, or `RuleBuilder`'s finding for a rule over no subjects (its
    // `because` after the remedy) where the rule is named by its sentence.
    let keys = if slices_named.is_none() && !by_id {
        crate::shapes::INERT
    } else {
        crate::shapes::VACUITY
    };
    Finding::about_rule(
        rule,
        name,
        slices_named.unwrap_or_else(|| rule.id.clone()),
        message.clone(),
        message,
        keys,
    )
}

/// A crossLayer rule whose pair condition, written by hand, does not diagnose its own empty layers:
/// a layer glob that can never match is the rule's gate's finding, before anything is judged
/// (eess-ts's `deadSelectorFindings`, its `discovery` half, plan 0081).
fn dead_layers(rule: &Rule, context: &Context, counted: &Cell<Counted>) -> Option<Vec<Finding>> {
    let Some(crate::eval_rest::Whole::CrossLayer {
        layers,
        cond: crate::eval_rest::PairCond::Host {
            owns_empty: false, ..
        },
        ..
    }) = &rule.whole
    else {
        return None;
    };
    if context.project.files.is_empty() {
        return None;
    }
    let asked = layers.iter().filter(|(name, _)| !rule.says_missing(name));
    let asked: Vec<(String, String)> = asked.cloned().collect();
    let found = crate::vacuity::dead_layers(&asked, context.world.ground());
    if found.is_empty() {
        return None;
    }
    counted.set(Counted {
        examined: Some(0),
        ..Counted::default()
    });
    let name = rule_name(rule);
    Some(
        found
            .into_iter()
            .map(|d| {
                Finding::about_rule(
                    rule,
                    name.clone(),
                    d.glob,
                    d.message,
                    d.suggestion,
                    crate::shapes::VACUITY,
                )
            })
            .collect(),
    )
}

/// A vacuity finding about the rule: named `name`, about `element`, with the rule's `because`.
pub(super) fn vacuity(
    rule: &Rule,
    name: &str,
    element: &str,
    message: String,
    suggestion: String,
) -> Finding {
    Finding {
        because: rule.because.clone(),
        ..Finding::about_rule(
            rule,
            name.to_string(),
            element.to_string(),
            message,
            suggestion,
            crate::shapes::VACUITY,
        )
    }
}

/// The step of a rule that holds a glob of what a module imports.
#[derive(Clone, Copy, PartialEq)]
enum ImportStep {
    Predicate,
    Condition,
}

/// Which of a module's imports a step reads.
#[derive(Clone, Copy)]
enum Reads {
    /// Each but a `require`, and but a type-only one where the step ignores those.
    Imports { ignore_type: bool },
    /// The `import` and re-export statements alone (`onlyHaveTypeImportsFrom`).
    Statements,
    /// None: the glob is read against the file that imports the module (`onlyBeImportedVia`).
    Importers,
}

/// A glob of what a module imports, or is imported by, as the rule holds it, that can be misread.
struct ImportGlob<'r> {
    glob: &'r str,
    reading: crate::misread::Reading,
    step: ImportStep,
    reads: Reads,
}

impl ImportGlob<'_> {
    /// What it misreads of the paths that exist.
    fn misread_path(&self, ground: &crate::vacuity::Ground) -> Option<Misread> {
        let kind = match self.reads {
            Reads::Importers => crate::vacuity::Kind::FilePath,
            Reads::Imports { .. } | Reads::Statements => crate::vacuity::Kind::Other,
        };
        ground.misread_path(self.glob, &self.reading, kind)
    }
    /// What it misreads of the imports it is asked of, those of `files`: the import that the rule
    /// passed over (eess bug 1131), by any of the names the engine matches it by.
    fn misread_edge<'f>(
        &self,
        context: &Context,
        files: impl Iterator<Item = &'f File>,
    ) -> Option<Misread> {
        let reads = |edge: &&crate::project::ModuleEdge| match self.reads {
            Reads::Imports { ignore_type } => {
                edge.kind != "require" && !(ignore_type && edge.type_only)
            }
            Reads::Statements => matches!(edge.kind, "import" | "reexport"),
            Reads::Importers => false,
        };
        let imports = files.flat_map(|file| {
            file.edges
                .iter()
                .filter(reads)
                .map(move |edge| ((file, edge), context.listed_names(&file.path, edge)))
        });
        let matcher = |glob: &str| {
            let target = super::Target::import(glob);
            move |(file, edge): (&File, &crate::project::ModuleEdge)| {
                target.as_ref().is_ok_and(|target| {
                    let one = std::slice::from_ref(target);
                    context.target(&file.path, edge, one).is_some()
                })
            }
        };
        crate::misread::among(
            self.glob,
            &self.reading,
            imports,
            matcher,
            |(file, edge)| {
                let root = context.root_of(&file.path);
                let shown = root.and_then(|root| under(root, &file.path));
                let shown = shown.unwrap_or(&file.path);
                crate::misread::Seen::Import(format!("{shown}:{}", edge.line))
            },
        )
    }
}

/// Those of a step's globs that can be misread.
fn held<'r>(
    globs: &'r [String],
    step: ImportStep,
    reads: Reads,
) -> impl Iterator<Item = ImportGlob<'r>> {
    globs.iter().filter_map(move |glob| {
        Some(ImportGlob {
            glob,
            reading: crate::misread::Reading::of(glob)?,
            step,
            reads,
        })
    })
}

/// The globs of the import predicates in `preds`, under any `not`, `and` or `or`.
fn predicate_globs<'r>(preds: &'r [Pred], out: &mut Vec<ImportGlob<'r>>) {
    for pred in preds {
        match pred {
            Pred::Imports {
                written,
                ignore_type,
                ..
            } => {
                let ignore_type = *ignore_type;
                let reads = Reads::Imports { ignore_type };
                out.extend(held(written, ImportStep::Predicate, reads));
            }
            Pred::Not(inner) => predicate_globs(std::slice::from_ref(inner), out),
            Pred::And(list) | Pred::Or(list) => predicate_globs(list, out),
            _ => {}
        }
    }
}

/// The globs of what a module imports, or is imported by, that the rule's predicates and
/// conditions hold and that can be misread: of most rules none.
fn import_globs(rule: &Rule) -> Vec<ImportGlob<'_>> {
    let mut found = Vec::new();
    predicate_globs(&rule.preds, &mut found);
    for cond in &rule.conds {
        let (globs, reads) = match cond {
            Cond::NotImportFrom {
                globs, ignore_type, ..
            }
            | Cond::OnlyImportFrom {
                globs, ignore_type, ..
            }
            | Cond::DependOn {
                globs, ignore_type, ..
            } => {
                let ignore_type = *ignore_type;
                (globs, Reads::Imports { ignore_type })
            }
            Cond::Rest(crate::eval_rest::RestCond::TypeImportsOnly { globs, .. }) => {
                (globs, Reads::Statements)
            }
            Cond::OnlyBeImportedVia { globs, .. } => (globs, Reads::Importers),
            _ => continue,
        };
        found.extend(held(globs, ImportStep::Condition, reads));
    }
    found
}

/// One finding for each of the rule's import globs that `misread` says reads the name of something
/// that is there as syntax (eess bug 1118).
fn misread_imports(
    rule: &Rule,
    globs: &[ImportGlob],
    misread: impl Fn(&ImportGlob) -> Option<Misread>,
) -> Vec<Finding> {
    let mut said = std::collections::HashSet::new();
    let mut found = Vec::new();
    for held in globs {
        let Some(misread) = misread(held) else {
            continue;
        };
        // Once for a text, however many of the rule's steps hold it.
        if !said.insert(held.glob) {
            continue;
        }
        let step = match held.step {
            ImportStep::Predicate => "predicate",
            ImportStep::Condition => "condition",
        };
        let (message, remedy) = misread.finding(
            &format!("A glob of this rule's import {step}"),
            crate::misread::ONE_GLOB_EACH,
        );
        found.push(vacuity(rule, &rule.id, held.glob, message, remedy));
    }
    found
}

/// One finding for each of the rule's globs that passes over an import written as it is (bug 1181).
fn by_text(rule: &Rule, found: Vec<super::by_text::Told>) -> Vec<Finding> {
    found
        .into_iter()
        .map(|t| Finding {
            suggestion: t.remedy,
            ..vacuity(rule, &rule.id, &t.glob, t.message, String::new())
        })
        .collect()
}

/// Each glob that can never match, as a vacuity finding that names it and why.
fn dead(rule: &Rule, found: Vec<crate::vacuity::Dead>) -> Vec<Finding> {
    found
        .into_iter()
        .map(|d| vacuity(rule, &rule.id, &d.glob, d.message, d.suggestion))
        .collect()
}

/// `.expectNonEmpty()` beside `.notExist()`: a rule that can never pass.
fn never_passes(rule: &Rule) -> Finding {
    vacuity(
        rule,
        &rule.id,
        &rule.id,
        "this rule declares .expectNonEmpty() and asserts .notExist(), so it can never pass: a selected subject fails .notExist(), and an empty selection fails the declaration.".to_string(),
        "Remove .expectNonEmpty(). To catch a glob typo that empties this rule, add a positive rule over the same population beside it — a positive rule over zero subjects is already a finding.".to_string(),
    )
}

/// What a rule's selection keeps, by the kind of subject it selects.
struct Selection<'a> {
    of_functions: bool,
    of_calls: bool,
    /// Each file with the subjects kept in it: a class, a type or a JSX element by its number in
    /// the file, a module as `0`. Empty for a `functions()` rule.
    selected: Vec<(&'a File, Vec<usize>)>,
    /// The functions kept: a `functions()` rule's, or the callbacks of a `within()` selection's calls.
    elements: Vec<crate::fn_eval::Element<'a>>,
    /// The calls kept, by file (a `calls()` rule's).
    calls: Vec<(&'a File, Vec<&'a crate::calls::CallFact>)>,
}

impl Selection<'_> {
    /// How many subjects the selection keeps.
    fn examined(&self) -> usize {
        if self.of_functions {
            self.elements.len()
        } else if self.of_calls {
            self.calls.iter().map(|(_, calls)| calls.len()).sum()
        } else {
            self.selected.iter().map(|(_, picks)| picks.len()).sum()
        }
    }

    /// The files that hold a subject the selection keeps, some more than once.
    fn files(&self) -> impl Iterator<Item = &File> {
        let of_selected = self.selected.iter().filter(|(_, picks)| !picks.is_empty());
        let of_calls = self.calls.iter().filter(|(_, calls)| !calls.is_empty());
        let picked = of_selected.map(|(file, _)| *file);
        let called = of_calls.map(|(file, _)| *file);
        picked
            .chain(called)
            .chain(self.elements.iter().map(|e| e.file))
    }
}

/// What is said of a rule's own globs before anything is selected, the first of these that finds
/// something. Not for a query, which eess-ts reads off its selection with no gate before it
/// (finding 5852).
fn of_its_globs(rule: &Rule, context: &Context, imports: &[ImportGlob]) -> Vec<Finding> {
    if rule.queried {
        return Vec::new();
    }
    let ground = context.world.ground();
    // A selector glob that can never match: the rule has no subjects, and the finding names the
    // glob and why.
    if !rule.conds.is_empty() && !asserts_absence(rule) && !rule.trees.is_empty() {
        let found = crate::vacuity::dead_selectors(&rule.trees, ground);
        if !found.is_empty() {
            return dead(rule, found);
        }
    }
    // One glob of several that misreads a folder's name beside one that matches: the selection is
    // live, and leaves out the files that glob was written for (eess bug 1131).
    let found = crate::vacuity::misread_beside_a_live_one(&rule.trees, ground);
    if !found.is_empty() {
        return dead(rule, found);
    }
    // A glob of what a module imports that reads the name of a folder that is there as syntax
    // passes over it, and says so (eess bug 1118). A predicate is asked of every module, so what it
    // passes over among their imports is known here too.
    let found = misread_imports(rule, imports, |held| {
        held.misread_path(ground).or_else(|| {
            (held.step == ImportStep::Predicate)
                .then(|| held.misread_edge(context, context.project.files.iter()))?
        })
    });
    if !found.is_empty() {
        return found;
    }
    // A `!…` in a step that allows, which takes nothing out: the step can find no import (bug 1260).
    let found = by_text(rule, super::allows_all::of(rule, context));
    if !found.is_empty() {
        return found;
    }
    // One that is a folder's own path, or a scope, finds no import, and says so (bug 1207).
    let found = by_text(rule, super::bare_folder::of(rule, context));
    if !found.is_empty() {
        return found;
    }
    // `resolvers(p, glob)`: a discovery glob that can never match.
    if rule.conds.is_empty() {
        return Vec::new();
    }
    crate::graphql::dead_discovery(rule, ground)
        .into_iter()
        .collect()
}

/// A rule that reads a project's subjects: the globs that can never match first, then the
/// subjects selected, what the host must answer about them, and the conditions over them.
fn judge_selected(
    rule: &Rule,
    unused: &HashMap<String, Vec<(String, u32)>>,
    context: &Context,
    counted: &Cell<Counted>,
) -> Vec<Finding> {
    let cardinal = asserts_absence(rule);
    let globs = import_globs(rule);
    let found = of_its_globs(rule, context, &globs);
    if !found.is_empty() {
        return found;
    }
    // The selection's reads of TypeScript's checker first (finding 5876): the checker answers them,
    // so each predicate written by hand after one is asked of what eess-ts's read lets through.
    if let Some(marks) = predicate_reads(rule, context) {
        return marks;
    }
    // Then its predicates written by hand, in eess-ts's order (finding 4431): the next one an
    // element reaches unanswered, of the elements that reach it, alone.
    if let Some(asked) = host_order::next_asked(rule, context) {
        return vec![asked];
    }
    // A predicate's glob written as the import is, `./x*`, that leaves out a module it is written for
    // (bug 1181): asked with every predicate answered, for only then is it known which are left out.
    let found = by_text(rule, super::by_text::of_predicates(rule, context));
    if !found.is_empty() {
        return found;
    }
    // The selection settled, what its conditions ask, of the subjects it keeps (finding 5877).
    let selection = select(rule, context);
    if let Some(mark) = undecided(rule, context, &selection) {
        return vec![mark];
    }
    // `examinedUnits()` is read off eess-ts's `filterElements()`, with no condition evaluated
    // (finding 5901): none of a condition's functions written by hand or reads is asked. Only the
    // stand-in condition that hands `subjects()` and `select()` the selection is judged.
    if rule.queried && !stands_in(rule) {
        let examined = selection.examined();
        counted.set(Counted {
            examined: Some(examined),
            declared_empty: examined == 0
                && (rule.expect_empty || (cardinal && !rule.expect_non_empty)),
            files: None,
        });
        return Vec::new();
    }
    if let Some(marks) = host_candidates(rule, &selection) {
        return marks;
    }
    if let Some(marks) = type_reads(rule, context, &selection) {
        return marks;
    }
    if let Some(marks) = element_reads_asked(rule, &selection) {
        return marks;
    }
    // A rule with nothing to judge cannot fail, and says so instead of passing.
    let examined = selection.examined();
    counted.set(Counted {
        examined: Some(examined),
        declared_empty: examined == 0
            && (rule.expect_empty || (cardinal && !rule.expect_non_empty)),
        files: super::Units::of(examined, selection.files()).files,
    });
    if examined == 0 {
        return nothing_examined(rule, context, cardinal);
    }
    // What a condition's glob passes over among the imports of the modules it judges, by a name
    // that is no path (eess bug 1131): with this no import that is there is passed over in silence,
    // whatever is known of the disk.
    let passed_over = misread_imports(rule, &globs, |held| {
        let judged = selection.selected.iter().map(|(file, _)| *file);
        (held.step == ImportStep::Condition).then(|| held.misread_edge(context, judged))?
    });
    if !passed_over.is_empty() {
        return passed_over;
    }
    let told = super::by_text::of_conditions(rule, context, &selection.selected);
    let passed_over = by_text(rule, told);
    if !passed_over.is_empty() {
        return passed_over;
    }
    // What a declaration about the selection's size adds, ahead of the rule's own findings.
    let mut declared: Vec<Finding> = Vec::new();
    if rule.expect_empty {
        let declaration = rule.declaration.as_deref().unwrap_or(".expectEmpty()");
        declared.push(vacuity(
            rule,
            &rule.id,
            // `describeRule().rule`: a GraphQL builder's is its id where it has one.
            if rule.graphql.is_some() {
                &rule.id
            } else {
                &rule.sentence
            },
            format!(
                "{declaration} asserted this rule examines nothing, and it examined {examined} {}.",
                crate::graphql::unit_noun(rule, examined)
            ),
            format!(
                "Remove {declaration} and let the rule enforce itself — it has something to check now, whether because the code changed, because the selection widened, or because an upgrade changed what this rule reads. If instead the selection is wider than you meant, narrow it and keep the declaration. The rule's own violations are reported as separate findings under the same rule id. {UNSUPPRESSABLE}"
            ),
        ));
    } else if cardinal && rule.expect_non_empty {
        declared.push(never_passes(rule));
    }
    declared.append(&mut judge_conditions(rule, unused, context, &selection));
    declared
}

/// Whether the rule holds the stand-in condition a query of its selection is judged with
/// ([`crate::host_view::SUBJECTS`]).
fn stands_in(rule: &Rule) -> bool {
    rule.conds
        .iter()
        .any(|c| matches!(c, Cond::Host { id, .. } if *id == crate::host_view::SUBJECTS))
}

/// The subjects the rule's selection keeps. A function or a call is selected by every predicate
/// at once; what reads only the file is asked once per file, not once per function or call in it.
fn select<'a>(rule: &'a Rule, context: &Context<'a>) -> Selection<'a> {
    let project = context.project;
    let of_functions = rule.head == "functions";
    let of_calls = rule.head == "calls";
    let (of_subject, of_file): (Vec<&Pred>, Vec<&Pred>) = rule
        .preds
        .iter()
        .partition(|p| (of_functions || of_calls) && reads_subject(p));
    let selected: Vec<(&File, Vec<usize>)> = if of_functions {
        Vec::new()
    } else {
        project
            .files
            .iter()
            // A rule restricted to given elements reads only their files (finding 5691).
            .filter(|f| rule.only.as_ref().is_none_or(|only| only.file(&f.path)))
            .filter_map(|f| {
                let all = |el: El| of_file.iter().all(|p| context.holds(p, f, el));
                let picks: Vec<usize> = match rule.head.as_str() {
                    "classes" => (0..f.facts.classes.len())
                        .filter(|&i| all(El::Class(i)))
                        .collect(),
                    "types" => (0..f.facts.rest.types.len())
                        .filter(|&i| all(El::Type(i)))
                        .collect(),
                    "jsxElements" => (0..f.facts.rest.jsx.len())
                        .filter(|&i| all(El::Jsx(i)))
                        .collect(),
                    _ => return all(El::Module).then(|| (f, vec![0])),
                };
                (!picks.is_empty()).then_some((f, picks))
            })
            .collect()
    };
    // `condition.evaluate(elements)`: the elements given, and no other.
    let selected: Vec<(&File, Vec<usize>)> = match &rule.only {
        Some(only) => selected
            .into_iter()
            .filter_map(|(f, picks)| {
                let kept: Vec<usize> = picks
                    .into_iter()
                    .filter(|&i| {
                        if of_calls {
                            only.file(&f.path)
                        } else {
                            only.pick(&f.path, i)
                        }
                    })
                    .collect();
                (!kept.is_empty()).then_some((f, kept))
            })
            .collect(),
        None => selected,
    };
    let elements = if let Some(selection) = &rule.within {
        callbacks_of(selection, context, &of_file, &of_subject)
    } else if of_functions {
        functions_of(rule, context, &of_file, &of_subject)
    } else {
        Vec::new()
    };
    let calls: Vec<(&File, Vec<&crate::calls::CallFact>)> = if of_calls {
        crate::pool::map(&selected, |(f, _)| {
            (
                *f,
                f.facts
                    .call_list
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| rule.only.as_ref().is_none_or(|o| o.pick(&f.path, *i)))
                    .map(|(_, c)| c)
                    .filter(|c| of_subject.iter().all(|p| context.holds_call(p, f, c)))
                    .collect::<Vec<_>>(),
            )
        })
        .into_iter()
        .filter(|(_, calls)| !calls.is_empty())
        .collect()
    } else {
        Vec::new()
    };
    Selection {
        of_functions,
        of_calls,
        selected,
        elements,
        calls,
    }
}

/// The callbacks of the calls a `within()` selection matches, call by call, in the files the
/// rule's own predicates keep.
fn callbacks_of<'a>(
    selection: &'a [Pred],
    context: &Context<'a>,
    of_file: &[&Pred],
    of_subject: &[&Pred],
) -> Vec<crate::fn_eval::Element<'a>> {
    let project = context.project;
    let (call_subject, call_file): (Vec<&Pred>, Vec<&Pred>) =
        selection.iter().partition(|p| reads_subject(p));
    project
        .files
        .iter()
        // The file's own predicates first: a file they leave out has its callbacks' comment
        // lines read for no one (finding 4542).
        .filter(|file| {
            of_file.iter().all(|p| context.holds(p, file, El::Module))
                && call_file.iter().all(|p| context.holds(p, file, El::Module))
                && !file.callbacks().is_empty()
        })
        .flat_map(|file| {
            let call_subject = &call_subject;
            file.facts
                .call_list
                .iter()
                .filter(move |call| {
                    call_subject
                        .iter()
                        .all(|p| context.holds_call(p, file, call))
                })
                .flat_map(move |call| {
                    file.callbacks()
                        .iter()
                        .filter(move |c| c.call == (call.start, call.end))
                        .map(move |c| crate::fn_eval::Element {
                            file,
                            function: &c.function,
                        })
                })
        })
        .filter(|e| {
            // A predicate waiting on the host's checker holds for every candidate, of a file
            // outside TypeScript's program too: its throw is read once the read is answered
            // (finding 5900).
            of_subject
                .iter()
                .all(|p| crate::type_reads::waits(p) || context.holds_fn(p, e.file, e.function))
        })
        .collect()
}

/// The functions of a `functions()` rule its predicates keep (with its options: methods and
/// object-literal functions, or not), and of those only the ones `condition.evaluate(elements)`
/// was given.
fn functions_of<'a>(
    rule: &'a Rule,
    context: &Context<'a>,
    of_file: &[&Pred],
    of_subject: &[&Pred],
) -> Vec<crate::fn_eval::Element<'a>> {
    let project = context.project;
    let (methods, literals) = rule.fn_options;
    project
        .files
        .iter()
        // The file's own predicates first: a file they leave out has its functions' comment
        // lines read for no one (finding 4542).
        .filter(|file| {
            of_file.iter().all(|p| context.holds(p, file, El::Module))
                && !file.functions().is_empty()
        })
        .flat_map(|file| {
            file.functions()
                .iter()
                .map(move |function| crate::fn_eval::Element { file, function })
        })
        .filter(|e| (methods || !e.function.member) && (literals || !e.function.objlit))
        .filter(|e| {
            // A predicate waiting on the host's checker holds for every candidate, of a file
            // outside TypeScript's program too: its throw is read once the read is answered
            // (finding 5900).
            of_subject
                .iter()
                .all(|p| crate::type_reads::waits(p) || context.holds_fn(p, e.file, e.function))
        })
        .filter(|e| {
            rule.only.as_ref().is_none_or(|only| {
                let mut at = e.file.functions().iter();
                at.position(|f| std::ptr::eq(f, e.function))
                    .is_some_and(|i| only.pick(&e.file.path, i))
            })
        })
        .collect()
}

/// What the host answers of the rule's conditions before the rule is judged: a call condition's
/// matcher and a search the host runs, each over the subjects the selection keeps, once every read
/// and predicate written by hand of the selection is answered (eess-ts evaluates its conditions
/// over `filterElements()`, finding 5877). The host's answers are set on the rule and it is judged
/// again ([`super::set_matched`], decision record 4340).
fn host_candidates(rule: &Rule, selection: &Selection) -> Option<Vec<Finding>> {
    let matchers: Vec<&crate::host_view::HostMatcher> = rule
        .conds
        .iter()
        .filter_map(|c| match c {
            Cond::Call(crate::calls::CallCond::HostContaining { matcher, .. }, _)
                if !matcher.answered() =>
            {
                Some(matcher)
            }
            _ => None,
        })
        .collect();
    let searches = host_searches(rule);
    if matchers.is_empty() && searches.is_empty() {
        return None;
    }
    let mut marks: Vec<Finding> = Vec::new();
    for m in matchers {
        marks.push(host_mark_text(
            rule,
            host_match_candidates(m, &selection.calls),
        ));
    }
    for (search, reach) in searches {
        marks.push(host_mark_text(
            rule,
            host_search_candidates(search, reach, &selection.selected),
        ));
    }
    Some(marks)
}

/// ADR-021: a subject the selection keeps that a predicate written by hand could not judge refuses
/// the rule (eess-ts's `matchingElements`), said as a marker the request answers with the refusal.
/// Before it, `noAnyProperties()` over classes whose declared properties do not tell: the host's
/// checker is asked their types first ([`property_reads`]), and the rule is judged again.
fn undecided(rule: &Rule, context: &Context, selection: &Selection) -> Option<Finding> {
    let causes = if selection.of_functions {
        refused_undecided(
            rule,
            selection.elements.iter().map(|e| {
                let holds: Box<dyn Fn(&Pred) -> bool> =
                    Box::new(move |p| context.holds_fn(p, e.file, e.function));
                (
                    e.file.path.as_str(),
                    (e.function.start, e.function.end),
                    holds,
                )
            }),
        )
    } else if selection.of_calls {
        refused_undecided(
            rule,
            selection.calls.iter().flat_map(|(file, calls)| {
                calls.iter().map(move |c| {
                    let holds: Box<dyn Fn(&Pred) -> bool> =
                        Box::new(move |p| context.holds_call(p, file, c));
                    (file.path.as_str(), (c.start, c.end), holds)
                })
            }),
        )
    } else {
        let head = rule.head.as_str();
        refused_undecided(
            rule,
            selection.selected.iter().flat_map(|(file, picks)| {
                picks.iter().filter_map(move |&k| {
                    let (el, key) = match head {
                        "classes" => (
                            El::Class(k),
                            crate::host_view::class_key(u32::try_from(k).ok()?),
                        ),
                        "types" => (
                            El::Type(k),
                            crate::host_view::class_key(u32::try_from(k).ok()?),
                        ),
                        "jsxElements" => {
                            let j = file.facts.rest.jsx.get(k)?;
                            (El::Jsx(k), (j.start, j.end))
                        }
                        "modules" => (El::Module, crate::host_view::MODULE_KEY),
                        _ => return None,
                    };
                    let holds: Box<dyn Fn(&Pred) -> bool> =
                        Box::new(move |p| context.holds(p, file, el));
                    Some((file.path.as_str(), key, holds))
                })
            }),
        )
    };
    if let Some(marker) = property_reads(rule, context, &selection.selected) {
        return Some(host_mark(rule, marker));
    }
    if causes.is_empty() {
        return None;
    }
    let list: Vec<Value> = causes
        .iter()
        .map(|u| {
            serde_json::json!({ "file": u.file, "line": u.line, "element": u.element, "message": u.message })
        })
        .collect();
    Some(host_mark(rule, serde_json::json!({ "undecided": list })))
}

/// The reads of TypeScript's checker the selection's predicates wait on (`haveReturnType`, a
/// type's `haveProperty`, …), each over every subject the rest of the selection could keep (a
/// predicate written by hand not answered yet holds for each): the host's checker answers them
/// ([`super::set_typed`], [`super::set_element_read`]) and the rule is judged again. Asked before
/// the selection's predicates written by hand (finding 5876), so that one after a read is asked
/// of the subjects the read lets through, as eess-ts asks it, never of what the read drops.
fn predicate_reads(rule: &Rule, context: &Context) -> Option<Vec<Finding>> {
    let typed: Vec<ThrowsOutside> = crate::type_reads::preds(&rule.preds)
        .into_iter()
        .filter(|t| !t.read.answered())
        .map(|t| (&t.read, t.thrown_outside_program().is_some()))
        .collect();
    let elements: Vec<&crate::element_reads::ElementRead> = super::element_reads(rule)
        .into_iter()
        .filter(|r| r.is_predicate() && !r.answered())
        .collect();
    if typed.is_empty() && elements.is_empty() {
        return None;
    }
    let selection = select(rule, context);
    typed_marks(rule, context, &selection, &typed)
        .or_else(|| element_marks(rule, &selection, &elements))
}

/// Whether eess-ts's read of `read` throws at a function outside TypeScript's program (finding
/// 5704): such a function is not asked of the host's checker, which cannot find it.
type ThrowsOutside<'r> = (&'r crate::type_reads::TypeRead, bool);

/// A condition that reads types: the judgement names the functions it judges, once the selection
/// is answered; the host's checker answers their types ([`super::set_typed`]) and the rule is
/// judged again.
fn type_reads(rule: &Rule, context: &Context, selection: &Selection) -> Option<Vec<Finding>> {
    let conds: Vec<&crate::type_reads::TypedCond> = typed_conds(rule)
        .into_iter()
        .filter(|t| !t.read.answered())
        .collect();
    // A condition reads its type of every function selected: of one outside TypeScript's
    // program, eess-ts's own run throws (finding 5704).
    if selection.of_functions {
        for typed in &conds {
            let thrown = typed.thrown_outside_program();
            if selection
                .elements
                .iter()
                .any(|e| context.throws_outside_program(&e.file.path, thrown.clone()))
            {
                break;
            }
        }
    }
    let typing: Vec<ThrowsOutside> = conds
        .into_iter()
        .map(|t| (&t.read, t.thrown_outside_program().is_some()))
        .collect();
    typed_marks(rule, context, selection, &typing)
}

/// The markers that ask the host's checker `typing`, each of the functions `selection` keeps;
/// `None` where the rule selects no functions or nothing is to be read.
fn typed_marks(
    rule: &Rule,
    context: &Context,
    selection: &Selection,
    typing: &[ThrowsOutside],
) -> Option<Vec<Finding>> {
    if !selection.of_functions || typing.is_empty() {
        return None;
    }
    Some(
        typing
            .iter()
            .map(|&(r, throws)| {
                // A function outside TypeScript's program is answered here where the checker's
                // answer is fixed (finding 5716), and not asked of the host, which cannot find it;
                // where eess-ts's read throws there, the judgement throws once the selection
                // reaches it (finding 5900).
                let leaves_out = |e: &&crate::fn_eval::Element| {
                    context.project.takes_js.leaves_out(&e.file.path)
                };
                let (outside, inside): (Vec<_>, Vec<_>) = selection
                    .elements
                    .iter()
                    .filter(|e| !(throws && leaves_out(e)))
                    .partition(|e| r.answered_outside_program() && leaves_out(e));
                let outside: Vec<(&str, &crate::functions::FunctionFact)> = outside
                    .iter()
                    .map(|e| (e.file.path.as_str(), e.function))
                    .collect();
                if !outside.is_empty() {
                    r.answer_outside_program(&outside);
                }
                // A parameters read names each parameter and its span, which the host's checker
                // types (finding 5983); one sent with none, the host declines by name.
                let named: Vec<Value> = inside
                    .iter()
                    .map(|e| {
                        let mut named =
                            crate::host_view::function_element(&e.file.path, e.function);
                        if r.reads_parameters()
                            && let Ok(params) = crate::class_params::function_params(
                                &e.file.path,
                                &e.file.facts.source,
                                e.function,
                            )
                        {
                            named["params"] = params;
                        }
                        named
                    })
                    .collect();
                host_mark(rule, r.marker(named))
            })
            .collect(),
    )
}

/// The reads of TypeScript's checker a `classes()` or `types()` rule's conditions judge with
/// (finding 4682), over the elements selected, once its predicates' are answered
/// ([`predicate_reads`]); the host's checker answers ([`super::set_element_read`]) and the rule is
/// judged again.
fn element_reads_asked(rule: &Rule, selection: &Selection) -> Option<Vec<Finding>> {
    let asking: Vec<&crate::element_reads::ElementRead> = super::element_reads(rule)
        .into_iter()
        .filter(|r| !r.is_predicate() && !r.answered())
        .collect();
    element_marks(rule, selection, &asking)
}

/// The markers that ask the host's checker `asking`, each of the classes or types `selection`
/// keeps; `None` where nothing is to be read.
fn element_marks(
    rule: &Rule,
    selection: &Selection,
    asking: &[&crate::element_reads::ElementRead],
) -> Option<Vec<Finding>> {
    if asking.is_empty() {
        return None;
    }
    let named: Vec<Value> = selection
        .selected
        .iter()
        .flat_map(|(file, picks)| {
            picks
                .iter()
                .filter_map(|&k| crate::element_reads::element(file, &rule.head, k))
        })
        .collect();
    Some(
        asking
            .iter()
            .map(|r| host_mark(rule, r.marker(&named)))
            .collect(),
    )
}

/// A rule whose selection kept nothing: what eess-ts says of it, or nothing where the empty
/// selection is what the rule asserts or declares.
fn nothing_examined(rule: &Rule, context: &Context, cardinal: bool) -> Vec<Finding> {
    let world = context.world;
    if rule.only.is_some() {
        // A condition evaluated on no element says nothing.
        return Vec::new();
    }
    if cardinal {
        // Examining nothing is what the rule asserts — unless its selector is at fault, or the
        // disk holds what the selector names and the tsconfig keeps it out.
        let unchecked = crate::vacuity::unchecked_absence(&rule.trees, world.ground());
        if !unchecked.is_empty() {
            return dead(rule, unchecked);
        }
        // The disk could not answer: a walk that gave up leaves the absence unchecked, and says
        // so (`walkExhaustedViolation`, bug 0359), below the selector's own findings.
        let named = if rule.id != NO_ID {
            &rule.id
        } else {
            &rule.sentence
        };
        if let Some(gave_up) = world.ground().walk_exhausted(&rule.trees, named) {
            const DISK_WALK: &str = "eess-ts: disk walk";
            return vec![Finding {
                rule_id: DISK_WALK.to_string(),
                because: Some(gave_up.because),
                ..Finding::about_rule(
                    rule,
                    DISK_WALK.to_string(),
                    gave_up.root,
                    gave_up.message,
                    gave_up.suggestion,
                    crate::shapes::WALK_EXHAUSTED,
                )
            }];
        }
        if rule.expect_non_empty {
            return vec![never_passes(rule)];
        }
        return Vec::new();
    }
    if rule.expect_empty {
        return Vec::new();
    }
    let loaded = context.project.files.len();
    let message = format!(
        "This rule examined 0 {} (the project loaded {loaded} file{}), so it enforces nothing as written today. Its own narrowing may have removed them — including any default it applies that you did not write. Either close the gap — widen the selector, or add the code it is waiting for — or declare the empty state with {} — a declaration is an assertion, not a silencer: it fails the day something does match. {UNSUPPRESSABLE} If the rule genuinely has nothing to check, declare that instead — a declaration is an assertion that expires, where deleting the rule is not.",
        crate::graphql::unit_noun(rule, 0),
        if loaded == 1 { "" } else { "s" },
        rule.declaration.as_deref().unwrap_or(".expectEmpty()")
    );
    // A GraphQL builder names the rule by `describeRule()`, its id where it has one.
    let named = if rule.graphql.is_some() {
        &rule.id
    } else {
        &rule.sentence
    };
    // `zeroSubjectsViolation` as `RuleBuilder` writes it, its `because` after the remedy. A
    // GraphQL builder's is the kernel's, as an empty project's.
    vec![Finding {
        keys: Some(if rule.graphql.is_some() {
            crate::shapes::VACUITY
        } else {
            crate::shapes::INERT
        }),
        ..vacuity(rule, named, &rule.id, message.clone(), message)
    }]
}

/// What the condition being judged adds to the next finding it drafts; each is taken by the
/// finding it is set for.
#[derive(Default)]
struct Drafting {
    framed: Cell<bool>,
    measured: Cell<Option<u32>>,
    remedy: RefCell<Option<String>>,
    identity: RefCell<Option<String>>,
    /// The next finding is about the rule itself (`bypassFilters`), with the remedy as its own.
    about_the_rule: Cell<bool>,
    /// The keys of eess-ts's object for the condition being judged ([`crate::shapes`]).
    shape: Cell<Option<&'static [&'static str]>>,
}

impl Drafting {
    /// A finding of `rule` on `element` in `file`, with what the condition set for it.
    fn draft(
        &self,
        rule: &Rule,
        file: &File,
        element: &str,
        line: u32,
        message: String,
    ) -> Finding {
        let configuration = self.about_the_rule.take();
        let own_remedy = self.remedy.borrow_mut().take();
        // A remedy of the finding's own is spread on after a literal's keys.
        let keys = match (self.shape.get(), &own_remedy) {
            (Some(s), Some(_)) if s == crate::shapes::SUBJECT => {
                Some(crate::shapes::SUBJECT_REMEDY)
            }
            (s, _) => s,
        };
        Finding {
            rule: rule.sentence.clone(),
            rule_id: rule.id.clone(),
            severity: "error",
            element: element.to_string(),
            file: file.path.clone(),
            line,
            kind: if configuration {
                "configuration"
            } else {
                "violation"
            },
            message,
            because: rule.because.clone(),
            suggestion: own_remedy.or_else(|| {
                if configuration {
                    None
                } else {
                    rule.suggestion.clone()
                }
            }),
            docs: if configuration {
                None
            } else {
                rule.docs.clone()
            },
            code_frame: None,
            measured: self.measured.take(),
            related_files: None,
            identity: self.identity.borrow_mut().take(),
            framed: self.framed.get(),
            keys,
        }
    }
}

/// A finding's place and wording, as a condition hands it to be drafted.
type Push<'f> = dyn FnMut(&File, &str, u32, String) + 'f;

/// Each of the rule's conditions over what the selection kept, in the rule's order.
fn judge_conditions(
    rule: &Rule,
    unused: &HashMap<String, Vec<(String, u32)>>,
    context: &Context,
    selection: &Selection,
) -> Vec<Finding> {
    let notes = Drafting::default();
    let mut found: Vec<Finding> = Vec::new();
    let mut push = |file: &File, element: &str, line: u32, message: String| {
        found.push(notes.draft(rule, file, element, line, message));
    };
    let modules = Modules {
        context,
        unused,
        importers: importers(rule, context.project),
        notes: &notes,
    };
    for cond in &rule.conds {
        notes.shape.set(shape_of(cond, &rule.head));
        // A finding on a class or a catch block shows its source; one on a module does not.
        notes.framed.set(matches!(
            cond,
            Cond::MaxMethods(_)
                | Cond::MaxClassLines(_)
                | Cond::MaxMethodLines(_)
                | Cond::PublicMethodsDocumented
                | Cond::NoPublicFields
                | Cond::NoMagicNumbers(_)
                | Cond::MaxParameters(_)
                | Cond::MaxComplexity(_)
                | Cond::SilentCatch
        ));
        match cond {
            Cond::Fn(cond) => {
                let mut emit = crate::fn_eval::Emit {
                    push: &mut push,
                    framed: &notes.framed,
                    measured: &notes.measured,
                    identity: &notes.identity,
                };
                crate::fn_eval::judge(cond, &selection.elements, context, &mut emit);
            }
            Cond::Call(call_cond, _) => {
                judge_calls(rule, call_cond, context, selection, &notes, &mut push);
            }
            // Refused before the rule is judged (finding 5560).
            Cond::Node(_) => {}
            Cond::Host { id, .. } => host_condition(rule, *id, selection, &mut push),
            Cond::Rest(rest) => {
                notes.framed.set(rest.framed());
                crate::eval_rest::judge(
                    context,
                    rule,
                    rest,
                    &selection.selected,
                    &notes.framed,
                    &notes.measured,
                    &notes.remedy,
                    &notes.identity,
                    &mut push,
                );
            }
            _ => modules.judge(rule, cond, &selection.selected, &mut push),
        }
    }
    found
}

/// A call condition, each file's calls on their own (a condition that searches arguments parses
/// the file again), in parallel; the findings in the selection's order.
fn judge_calls(
    rule: &Rule,
    cond: &crate::calls::CallCond,
    context: &Context,
    selection: &Selection,
    notes: &Drafting,
    push: &mut Push,
) {
    let world = context.world;
    let judged: Vec<Vec<crate::calls::Reported>> =
        crate::pool::map(&selection.calls, |(file, calls)| {
            crate::calls::judge(
                cond,
                &file.path,
                &file.facts.source,
                calls,
                rule.identify,
                &world.broad_asked,
                &file.facts.rest.frames,
            )
        });
    for ((file, _), reported) in selection.calls.iter().zip(judged) {
        for one in reported {
            *notes.identity.borrow_mut() = one.identity;
            push(file, &one.element, one.line, one.message);
        }
    }
}

/// A condition the host answers: a marker in the findings' place, answered by the host
/// ([`crate::host_view::answer`]). The condition is handed every selected element at once, as
/// eess-ts hands them, and none when nothing is selected (eess-ts returns before its conditions).
fn host_condition(rule: &Rule, id: u64, selection: &Selection, push: &mut Push) {
    let classes = rule.head == "classes";
    let types = rule.head == "types";
    let (handed, first): (Vec<Value>, Option<&File>) = if selection.of_functions {
        (
            selection
                .elements
                .iter()
                .map(|e| crate::host_view::function_element(&e.file.path, e.function))
                .collect(),
            selection.elements.first().map(|e| e.file),
        )
    } else {
        (
            selection
                .selected
                .iter()
                .flat_map(|(file, picks)| {
                    picks.iter().filter_map(move |&k| {
                        // An interface or a type alias by its number and span (finding 5611).
                        if types {
                            crate::element_reads::element(file, "types", k)
                        } else {
                            Some(crate::host_view::element(file, classes.then_some(k)))
                        }
                    })
                })
                .collect(),
            selection.selected.first().map(|(file, _)| *file),
        )
    };
    if let Some(file) = first {
        let call = serde_json::json!({ "fn": id, "elements": handed });
        push(file, crate::host_view::HOST_MARK, 0, call.to_string());
    }
}

/// Who references each file, by every kind of edge, one entry per importer; read only for a rule
/// with a condition about its importers.
fn importers<'p>(rule: &Rule, project: &'p Project) -> HashMap<&'p str, Vec<usize>> {
    let mut importers: HashMap<&str, Vec<usize>> = HashMap::new();
    if rule
        .conds
        .iter()
        .any(|c| matches!(c, Cond::BeImported | Cond::OnlyBeImportedVia { .. }))
    {
        for (i, file) in project.files.iter().enumerate() {
            for edge in &file.edges {
                // A file that TypeScript calls no module is imported too (bug 1190).
                if let Some(target) = edge.path() {
                    let list = importers.entry(target).or_default();
                    if !list.contains(&i) {
                        list.push(i);
                    }
                }
            }
        }
    }
    importers
}

/// What a member limit measures (`maxMethodLines`, `maxParameters`, `maxCyclomaticComplexity`).
#[derive(Clone, Copy)]
enum MemberMetric {
    Lines,
    Parameters,
    Complexity,
}

impl MemberMetric {
    /// The metric as a finding's identity ends with it.
    fn name(self) -> &'static str {
        match self {
            MemberMetric::Lines => "lines",
            MemberMetric::Parameters => "parameters",
            MemberMetric::Complexity => "complexity",
        }
    }
}

/// The conditions judged file by file over the modules or classes selected, and what they read
/// beyond the file.
struct Modules<'a, 'p> {
    context: &'a Context<'p>,
    unused: &'a HashMap<String, Vec<(String, u32)>>,
    importers: HashMap<&'p str, Vec<usize>>,
    notes: &'a Drafting,
}

impl Modules<'_, '_> {
    /// `cond` over each selected file, then (`recordEdgeCoverage`) the edges a dependency
    /// condition tested and saw, over the subjects it was handed (none handed: never evaluated, so
    /// nothing recorded).
    fn judge(&self, rule: &Rule, cond: &Cond, selected: &[(&File, Vec<usize>)], push: &mut Push) {
        let (mut seen, mut tested) = (0u64, 0u64);
        for (file, picks) in selected {
            let file = *file;
            match cond {
                Cond::OnlyImportFrom { ignore_type, .. } => {
                    let all = file.edges.iter().filter(|e| e.kind != "require");
                    seen += all.clone().count() as u64;
                    tested += all.filter(|e| !(*ignore_type && e.type_only)).count() as u64;
                }
                Cond::OnlyBeImportedVia { .. } => {
                    tested += self.importers.get(file.path.as_str()).map_or(0, Vec::len) as u64;
                }
                _ => {}
            }
            self.judge_file(cond, file, picks, push);
        }
        let reason = match cond {
            Cond::OnlyImportFrom { .. } if seen > 0 => {
                Some(eess_kernel::session::UntestedReason::AllFiltered)
            }
            Cond::OnlyImportFrom { .. } | Cond::OnlyBeImportedVia { .. } => {
                Some(eess_kernel::session::UntestedReason::NoEdges)
            }
            _ => None,
        };
        if let Some(reason) = reason
            && !selected.is_empty()
        {
            self.context
                .world
                .coverage
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(eess_kernel::session::EdgeCoverage {
                    rule: rule.sentence.clone(),
                    subjects: selected.len() as u64,
                    edges: tested,
                    reason,
                });
        }
    }

    /// `cond` over one file and the classes of it the selection kept (`picks`).
    fn judge_file(&self, cond: &Cond, file: &File, picks: &[usize], push: &mut Push) {
        let notes = self.notes;
        let base = base_name(&file.path);
        match cond {
            Cond::NotImportFrom { .. } | Cond::OnlyImportFrom { .. } | Cond::DependOn { .. } => {
                self.judge_imports(cond, file, push);
            }
            Cond::BeImported | Cond::OnlyBeImportedVia { .. } => {
                self.judge_importers(cond, file, push);
            }
            Cond::MaxMethods(_)
            | Cond::MaxClassLines(_)
            | Cond::PublicMethodsDocumented
            | Cond::NoPublicFields
            | Cond::NoMagicNumbers(_) => self.judge_classes(cond, file, picks, push),
            Cond::MaxMethodLines(limit) => {
                self.member_metric(MemberMetric::Lines, *limit, file, picks, push);
            }
            Cond::MaxParameters(limit) => {
                self.member_metric(MemberMetric::Parameters, *limit, file, picks, push);
            }
            Cond::MaxComplexity(limit) => {
                self.member_metric(MemberMetric::Complexity, *limit, file, picks, push);
            }
            Cond::FamilyReExports {
                skipped,
                allowed_for_ts,
                ..
            } => self.family_re_exports(file, skipped, allowed_for_ts, push),
            Cond::NoUnusedExports => {
                for (name, line) in self.unused.get(&file.path).map_or(&[][..], Vec::as_slice) {
                    push(
                        file,
                        base,
                        *line,
                        format!(
                            "{base} exports \"{name}\" which is not referenced by any other file"
                        ),
                    );
                }
            }
            Cond::NotExist => {
                notes.framed.set(true);
                push(
                    file,
                    "SourceFile",
                    file.facts.rest.start_line,
                    "SourceFile should not exist".to_string(),
                );
            }
            Cond::Rest(_) | Cond::Fn(_) | Cond::Call(..) | Cond::Node(_) | Cond::Host { .. } => {}
            Cond::SilentCatch => {
                // `moduleNoSilentCatch` (`rules/errors.ts`) names each catch as the other module
                // conditions do.
                let mut ids = crate::match_identity::Identities::new(
                    "module-body",
                    &file.path,
                    "silent catch",
                );
                for (site, message) in &file.facts.silent_catches {
                    *notes.identity.borrow_mut() =
                        ids.next(Some(site.scope.as_deref().unwrap_or("CatchClause")));
                    push(
                        file,
                        site.scope.as_deref().unwrap_or(base),
                        site.line,
                        message.clone(),
                    );
                }
            }
            Cond::NotContain { body, description } => {
                // `identifyMatches('module-body', …)`: a match is known by its file, the
                // declaration it sits in (else its node kind), the matcher, and its place among
                // such matches.
                let mut ids =
                    crate::match_identity::Identities::new("module-body", &file.path, description);
                for (line, scope, kind) in self.sites(body, file) {
                    let subject = scope.map_or(base, String::as_str);
                    let name = match &kind {
                        Named::Kind(kind) => scope.map(String::as_str).or(*kind),
                        Named::Walked(name) => name.as_deref(),
                    };
                    *notes.identity.borrow_mut() = ids.next(name);
                    push(
                        file,
                        subject,
                        line,
                        format!("{subject} contains {description} at line {line}"),
                    );
                }
            }
        }
    }

    /// A dependency condition over one module's imports.
    fn judge_imports(&self, cond: &Cond, file: &File, push: &mut Push) {
        let context = self.context;
        let notes = self.notes;
        let base = base_name(&file.path);
        let forward = |ignore_type: bool| {
            file.edges
                .iter()
                .filter(move |e| e.kind != "require" && !(ignore_type && e.type_only))
        };
        match cond {
            Cond::NotImportFrom {
                globs,
                matchers,
                ignore_type,
            } => {
                for edge in forward(*ignore_type) {
                    if let Some(hit) = context.target(&file.path, edge, matchers) {
                        let candidates = context.candidates(&file.path, edge);
                        *notes.identity.borrow_mut() =
                            Some(edge_identity(&file.path, edge, &candidates[0]));
                        push(
                            file,
                            base,
                            edge.line,
                            format!(
                                "{base} {} \"{hit}\" which matches forbidden [{}]",
                                verb(edge.kind),
                                globs.join(", ")
                            ),
                        );
                    }
                }
            }
            Cond::OnlyImportFrom {
                globs,
                matchers,
                ignore_type,
            } => {
                for edge in forward(*ignore_type) {
                    if context.target(&file.path, edge, matchers).is_none() {
                        let candidates = context.candidates(&file.path, edge);
                        *notes.identity.borrow_mut() =
                            Some(edge_identity(&file.path, edge, &candidates[0]));
                        *notes.remedy.borrow_mut() = super::by_text::remedy_of(
                            context,
                            globs,
                            file,
                            std::slice::from_ref(edge),
                        );
                        push(
                            file,
                            base,
                            edge.line,
                            format!(
                                "{base} {} \"{}\" which does not match any of [{}]",
                                verb(edge.kind),
                                candidates[0],
                                globs.join(", ")
                            ),
                        );
                    }
                }
            }
            Cond::DependOn {
                globs,
                matchers,
                ignore_type,
            } => {
                let depends = file.edges.iter().filter(|e| e.kind != "require").any(|e| {
                    let skipped = if e.kind == "import" {
                        *ignore_type && e.type_only
                    } else {
                        e.type_only
                    };
                    !skipped && context.target(&file.path, e, matchers).is_some()
                });
                if !depends {
                    *notes.remedy.borrow_mut() =
                        super::by_text::remedy_of(context, globs, file, &file.edges);
                    // A requirement not met, so the globs (in code-unit order) and not an edge.
                    let mut sorted: Vec<&str> = globs.iter().map(String::as_str).collect();
                    sorted.sort_by(|a, b| eess_kernel::js::compare(a, b));
                    *notes.identity.borrow_mut() =
                        Some(format!("{}::depends-on::{}", file.path, sorted.join(",")));
                    push(
                        file,
                        base,
                        1,
                        format!(
                            "{base} does not import from any path matching [{}]",
                            globs.join(", ")
                        ),
                    );
                }
            }
            _ => {}
        }
    }

    /// A condition over who imports one module: that someone does, or only modules the globs name.
    fn judge_importers(&self, cond: &Cond, file: &File, push: &mut Push) {
        let context = self.context;
        let base = base_name(&file.path);
        match cond {
            Cond::BeImported => {
                if self
                    .importers
                    .get(file.path.as_str())
                    .is_none_or(Vec::is_empty)
                {
                    push(
                        file,
                        base,
                        1,
                        format!("{base} is not imported by any other module"),
                    );
                }
            }
            Cond::OnlyBeImportedVia { globs, matchers } => {
                for &i in self
                    .importers
                    .get(file.path.as_str())
                    .map_or(&[][..], Vec::as_slice)
                {
                    let importer = &context.project.files[i].path;
                    if !matchers
                        .iter()
                        .any(|m| context.matches_path(m, importer, importer))
                    {
                        let shown = context
                            .root_of(importer)
                            .and_then(|root| under(root, importer))
                            .unwrap_or(importer);
                        push(
                            file,
                            base,
                            1,
                            format!(
                                "{base} is imported by {shown} which does not match [{}]",
                                globs.join(", ")
                            ),
                        );
                    }
                }
            }
            _ => {}
        }
    }

    /// A condition over the classes of one file the selection kept (`picks`).
    fn judge_classes(&self, cond: &Cond, file: &File, picks: &[usize], push: &mut Push) {
        let notes = self.notes;
        let classes = || picks.iter().map(|&i| &file.facts.classes[i]);
        match cond {
            Cond::MaxMethods(limit) => {
                for class in classes() {
                    if class.methods > *limit {
                        let shown = class.name.as_deref().unwrap_or("<anonymous>");
                        notes.measured.set(Some(class.methods));
                        *notes.identity.borrow_mut() =
                            Some(class_metric_identity(&file.path, class, "methods"));
                        push(
                            file,
                            shown,
                            class.line,
                            format!(
                                "{shown} has {} methods (max: {limit}) — consider splitting into focused classes",
                                class.methods
                            ),
                        );
                    }
                }
            }
            Cond::MaxClassLines(limit) => {
                for class in classes() {
                    let lines =
                        code_lines_between(&file.facts.code_lines, class.line, class.end_line);
                    if lines > *limit {
                        let shown = class.name.as_deref().unwrap_or("<anonymous>");
                        notes.measured.set(Some(lines));
                        *notes.identity.borrow_mut() =
                            Some(class_metric_identity(&file.path, class, "lines"));
                        push(
                            file,
                            shown,
                            class.line,
                            format!(
                                "{shown} has {lines} code lines (max: {limit}) — consider splitting into focused classes"
                            ),
                        );
                    }
                }
            }
            Cond::PublicMethodsDocumented => {
                for class in classes() {
                    let owner = class.name.as_deref().unwrap_or("<anonymous>");
                    for method in class
                        .method_list
                        .iter()
                        .filter(|m| m.public && !m.documented)
                    {
                        push(
                            file,
                            &method.name,
                            method.line,
                            format!("{owner}.{} is public but has no JSDoc", method.name),
                        );
                    }
                }
            }
            Cond::NoPublicFields => {
                for class in classes() {
                    let owner = class.name.as_deref().unwrap_or("<anonymous>");
                    for field in &class.fields {
                        push(
                            file,
                            &field.name,
                            field.line,
                            format!(
                                "{owner}.{} is a public field — use private + getter/setter",
                                field.name
                            ),
                        );
                    }
                }
            }
            Cond::NoMagicNumbers(allowed) => {
                for class in classes() {
                    for magic in class.magic.iter().filter(|m| !allowed.contains(&m.value)) {
                        let element = magic.scope.as_deref().unwrap_or("NumericLiteral");
                        push(
                            file,
                            element,
                            magic.line,
                            format!(
                                "{} contains magic number {} — extract to a named constant",
                                magic.label,
                                js_number(magic.value)
                            ),
                        );
                    }
                }
            }
            _ => {}
        }
    }

    /// A limit over each member of the classes kept, in the order each class lists them.
    fn member_metric(
        &self,
        metric: MemberMetric,
        limit: u32,
        file: &File,
        picks: &[usize],
        push: &mut Push,
    ) {
        for class in picks.iter().map(|&i| &file.facts.classes[i]) {
            let owner = class.name.as_deref().unwrap_or("<anonymous>");
            let mut listed: Vec<&crate::reader::MemberFact> = class.members.iter().collect();
            listed.sort_by_key(|m| m.rank);
            for member in listed {
                let value = match metric {
                    MemberMetric::Lines => {
                        code_lines_between(&file.facts.code_lines, member.line, member.end_line)
                    }
                    MemberMetric::Parameters => member.parameters,
                    MemberMetric::Complexity => member.complexity,
                };
                if value <= limit {
                    continue;
                }
                let qualified = format!("{owner}.{}", member.name);
                let message = match metric {
                    MemberMetric::Lines => {
                        format!("{qualified} has {value} code lines (max: {limit})")
                    }
                    MemberMetric::Parameters => format!(
                        "{qualified} has {value} parameters (max: {limit}) — use an options object"
                    ),
                    MemberMetric::Complexity => format!(
                        "{qualified} has cyclomatic complexity {value} (max: {limit}) — split into smaller methods"
                    ),
                };
                self.notes.measured.set(Some(value));
                // A member's scope is its class, which its qualified name carries.
                *self.notes.identity.borrow_mut() =
                    Some(format!("{}::{qualified}::{}", file.path, metric.name()));
                push(file, &qualified, member.line, message);
            }
        }
    }

    /// What `notContain(…)` matches in a file: each match's line, the declarations around it, and
    /// its kind (`getElementName`'s fallback).
    fn sites<'f>(&self, body: &Body, file: &'f File) -> Vec<(u32, Option<&'f String>, Named)> {
        let global = |_site: &Site| true;
        match body {
            Body::Call(wanted) => file
                .facts
                .calls
                .iter()
                .filter(|s| s.name == *wanted && global(s))
                .map(|s| {
                    (
                        s.line,
                        s.scope.as_ref(),
                        Named::Kind(Some("CallExpression")),
                    )
                })
                .collect(),
            Body::Read(wanted) => {
                // `findMatchesByKind`: every property access, then every element access.
                let mut reads: Vec<&Site> = file
                    .facts
                    .reads
                    .iter()
                    .filter(|s| s.name == *wanted && global(s))
                    .collect();
                reads.sort_by_key(|s| s.kind);
                reads
                    .into_iter()
                    .map(|s| {
                        let kind = if s.kind == 0 {
                            "PropertyAccessExpression"
                        } else {
                            "ElementAccessExpression"
                        };
                        (s.line, s.scope.as_ref(), Named::Kind(Some(kind)))
                    })
                    .collect()
            }
            Body::TypeAssertion => file
                .facts
                .as_assertions
                .iter()
                .map(|s| (s.line, s.scope.as_ref(), Named::Kind(Some("AsExpression"))))
                .collect(),
            Body::NonNull => file
                .facts
                .non_null
                .iter()
                .map(|s| {
                    (
                        s.line,
                        s.scope.as_ref(),
                        Named::Kind(Some("NonNullExpression")),
                    )
                })
                .collect(),
            Body::New(wanted) => file
                .facts
                .news
                .iter()
                .filter(|s| s.name == *wanted)
                .map(|s| (s.line, s.scope.as_ref(), Named::Kind(Some("NewExpression"))))
                .collect(),
            Body::FunctionConstructor => {
                let news = file
                    .facts
                    .new_globals
                    .iter()
                    .filter(|s| s.name == "Function")
                    .map(|s| (s.line, s.scope.as_ref(), Named::Kind(Some("NewExpression"))));
                let calls = file
                    .facts
                    .calls
                    .iter()
                    .filter(|s| s.name == "Function")
                    .map(|s| {
                        (
                            s.line,
                            s.scope.as_ref(),
                            Named::Kind(Some("CallExpression")),
                        )
                    });
                news.chain(calls).collect()
            }
            Body::Matcher(index, kind) => {
                // The whole file is searched (it always holds nodes): the matcher is asked.
                self.context
                    .world
                    .broad_asked
                    .store(true, std::sync::atomic::Ordering::Relaxed);
                file.matches()
                    .iter()
                    .filter(|m| m.matcher == *index)
                    .map(|m| {
                        (
                            m.line,
                            m.scope.as_ref(),
                            Named::of(&file.path, &file.facts.source, m, *kind),
                        )
                    })
                    .collect()
            }
        }
    }

    /// `familyReExports()` over one file of a package (`packageNameFor`: /packages/<name>/src/ in
    /// the file's path): each name the package's sources import from the kernel that the file
    /// does not re-export. A file outside a package is not judged.
    fn family_re_exports(
        &self,
        file: &File,
        skipped: &HashSet<String>,
        allowed_for_ts: &HashSet<String>,
        push: &mut Push,
    ) {
        let project = self.context.project;
        let world = self.context.world;
        let base = base_name(&file.path);
        let package_of = |path: &str| -> Option<String> {
            let at = path.find("/packages/")? + "/packages/".len();
            let (name, rest) = path[at..].split_once('/')?;
            (rest.starts_with("src/") && !name.is_empty()).then(|| name.to_string())
        };
        let Some(package) = package_of(&file.path) else {
            return;
        };
        let own_file = package == "crossvalidate";
        // `kernelImportsOf`: per file, the named imports from the kernel, then the named re-exports of it.
        let mut needed: Vec<&str> = Vec::new();
        for body in project.files.iter().filter(|f| {
            if own_file {
                std::ptr::eq(*f, file)
            } else {
                package_of(&f.path).as_deref() == Some(package.as_str())
            }
        }) {
            for kind in ["import", "reexport"] {
                for edge in body
                    .edges
                    .iter()
                    .filter(|e| e.kind == kind && e.specifier == "@nielspeter/eess")
                {
                    let names: &[String] = if kind == "import" {
                        &edge.names
                    } else {
                        edge.bound_names.as_deref().unwrap_or(&[])
                    };
                    for name in names {
                        if !needed.contains(&name.as_str()) {
                            needed.push(name);
                        }
                    }
                }
            }
        }
        if needed.is_empty() {
            self.notes.about_the_rule.set(true);
            *self.notes.remedy.borrow_mut() = Some("Restore the package's kernel imports, or remove it from this rule's subject set deliberately. Do not leave a rule that certifies nothing.".to_string());
            push(
                file,
                base,
                1,
                format!(
                    "@nielspeter/eess-{package} imports NOTHING from @nielspeter/eess, so this rule examined zero symbols and cannot fail. Either the package no longer sits on the kernel — which is an architecture change, not a passing check — or the import scan is broken."
                ),
            );
            return;
        }
        // `reachableExportNames`: every exported name, and the own name of what a re-export names.
        let mut exported: Vec<String> = Vec::new();
        if let Some(at) = world.at(&file.path) {
            world.export_names(&at, &mut HashSet::new(), &mut exported);
        }
        for export in &file.facts.exports {
            if let Some(imported) = export.imported.as_ref().filter(|n| n.as_str() != "*") {
                exported.push(imported.clone());
            }
        }
        let whose = if own_file {
            "this file itself imports".to_string()
        } else {
            format!("@nielspeter/eess-{package}'s own sources import")
        };
        for name in needed {
            if skipped.contains(name)
                || (package == "ts" && allowed_for_ts.contains(name))
                || exported.iter().any(|e| e == name)
            {
                continue;
            }
            push(
                file,
                base,
                1,
                format!(
                    "{base} does not re-export \"{name}\", which {whose} from @nielspeter/eess — a standalone consumer would need a second kernel install to reach it."
                ),
            );
        }
    }
}
