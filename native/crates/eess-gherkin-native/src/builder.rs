//! `builder.ts`: the rule builder over a feature set's scenarios, on the kernel's `RuleBuilder`.
use crate::load::{FeatureSet, Scenario};
use eess_kernel::collect_result::{CollectResult, Evidence};
use eess_kernel::filters::{
    DiskWaivers, Exclusion, Flavor, RuleContext, Sight, Silence, apply_filters_with,
};
use eess_kernel::glob::Glob;
use eess_kernel::notes::Looked;
use eess_kernel::recorded_rule::{self, ConditionContext, Host, Stopped};
use eess_kernel::report::{OutputFormat, RuleError};
use eess_kernel::terminal::{self, CheckOptions, TerminalRule};
use eess_kernel::unique_by::unique_by;
use eess_kernel::violation::written_keys;
use eess_kernel::words::Words;
use eess_kernel::{Session, Violation};

/// `scenarioViolation`'s keys, in its order (`builder.ts`): the host writes exactly these.
const SCENARIO_VIOLATION: [&str; 9] = [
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

#[derive(Clone)]
pub enum Step {
    /// `.that()`: back to the predicate phase, so a predicate after it filters and is not misplaced.
    That,
    /// `.haveTag(tag)`
    HaveTag(String),
    /// `.resideInFeatureFile(glob)`: a glob that compiles; make it with
    /// [`Step::reside_in_feature_file`].
    ResideInFeatureFile(String),
    /// `.haveUniqueTitles()`
    HaveUniqueTitles,
    /// `.should()`
    Should,
    /// `.satisfy(predicate)`: a predicate the adopter wrote, called back on the host by its id
    /// (ADR-025 clause 6), with its description.
    HostPredicate(u64, String),
    /// `.satisfy(condition)`: a condition the adopter wrote, called back the same way.
    HostCondition(u64, String),
}

impl Step {
    /// `.resideInFeatureFile(glob)`, or the reason this reader cannot compile the glob.
    pub fn reside_in_feature_file(glob: String) -> Result<Step, String> {
        Glob::negatable(&glob, false)?;
        Ok(Step::ResideInFeatureFile(glob))
    }

    /// A predicate's description, as `ruleDescriptionOf` and the advice name it; `None` for a
    /// step that is not a predicate.
    fn predicate(&self) -> Option<String> {
        match self {
            Step::HaveTag(tag) => Some(format!("have tag @{tag}")),
            Step::ResideInFeatureFile(glob) => Some(format!("reside in feature file '{glob}'")),
            Step::HostPredicate(_, description) => Some(description.clone()),
            _ => None,
        }
    }
}

/// A chain as it was written: `scenarios(set).that().haveTag('x').should().haveUniqueTitles()`.
#[derive(Clone, Default)]
pub struct ScenarioRule {
    pub steps: Vec<Step>,
    pub id: Option<String>,
    pub because: Option<String>,
    pub suggestion: Option<String>,
    pub docs: Option<String>,
    /// `rule({ imperative })`, which only `describeRule()` reads.
    pub imperative: Option<String>,
    pub expect_empty: Option<bool>,
    /// `.expectAllExcluded()` (eess bug 0233).
    pub expect_all_excluded: bool,
    /// `.excluding(…)`, in the order written; `true` for one wrapped in `silent()`.
    pub exclusions: Vec<(Exclusion, Silence)>,
    /// The words of the host that wrote the rule (plan 0686, task 43): how what is said of it names a
    /// step or a waiver.
    pub words: Words,
}

impl ScenarioRule {
    pub fn unique_titles() -> Self {
        Self {
            steps: vec![Step::Should, Step::HaveUniqueTitles],
            ..Self::default()
        }
    }

    /// The predicates' descriptions, in order.
    fn predicates(&self) -> Vec<String> {
        self.steps.iter().filter_map(Step::predicate).collect()
    }
    /// The conditions' descriptions, in order.
    fn condition_names(&self) -> Vec<String> {
        self.steps
            .iter()
            .filter_map(|s| match s {
                Step::HaveUniqueTitles => Some("be unique by title".to_string()),
                Step::HostCondition(_, description) => Some(description.clone()),
                _ => None,
            })
            .collect()
    }
    fn conditions(&self) -> usize {
        self.condition_names().len()
    }
    /// `ruleDescriptionOf(predicates, conditions)`
    pub fn description(&self) -> String {
        let mut parts = Vec::new();
        let predicates = self.predicates().join(" and ");
        if !predicates.is_empty() {
            parts.push(format!("that {predicates}"));
        }
        let conditions = self.condition_names().join(" and ");
        if !conditions.is_empty() {
            parts.push(format!("should {conditions}"));
        }
        parts.join(" ")
    }
    /// `describeRule()`: the sentence, and each of the rule's metadata and reason that is given,
    /// in `ruleDescriptionFrom`'s order.
    pub fn describe(&self) -> serde_json::Value {
        let mut v = serde_json::Map::new();
        v.insert("rule".into(), self.description().into());
        for (k, x) in [
            ("id", &self.id),
            ("because", &self.because),
            ("suggestion", &self.suggestion),
            ("docs", &self.docs),
            ("imperative", &self.imperative),
        ] {
            if let Some(x) = x {
                v.insert(k.into(), x.clone().into());
            }
        }
        serde_json::Value::Object(v)
    }
    fn rule(&self) -> TerminalRule {
        TerminalRule {
            words: self.words.clone(),
            description: self.description(),
            id: self.id.clone(),
            reason: self.because.clone(),
            suggestion: self.suggestion.clone(),
            docs: self.docs.clone(),
            expect_empty: self.expect_empty,
            asserts_cardinality: false,
            expect_all_excluded: self.expect_all_excluded,
        }
    }

    /// `assertsSomething()`: a condition, and no predicate in a condition phase.
    fn asserts(&self) -> bool {
        self.conditions() > 0 && self.misplaced().is_empty()
    }

    /// `assertionAdviceFor`
    fn advice(&self) -> String {
        terminal::assertion_advice(
            self.steps.iter().any(|s| matches!(s, Step::Should)),
            &self.misplaced(),
            self.conditions(),
        )
    }
    /// `_misplaced`: the predicates added in a condition phase, which runs from a `.should()` to the
    /// next `.that()` (`recordPredicate`).
    fn misplaced(&self) -> Vec<String> {
        let mut conditions = false;
        let mut misplaced = Vec::new();
        for step in &self.steps {
            match step {
                Step::Should => conditions = true,
                Step::That => conditions = false,
                _ if conditions => misplaced.extend(step.predicate()),
                _ => {}
            }
        }
        misplaced
    }

    /// [`ScenarioRule::selected`] with the rule's hand-written predicates called back on `host`:
    /// each predicate in order over what the ones before it admitted, as `every()` hands an element
    /// on, by the scenarios' indices in the set.
    pub fn selected_with(
        &self,
        set: &FeatureSet,
        host: &mut Option<&mut Host<'_>>,
    ) -> Result<Vec<usize>, Stopped> {
        let all = set.scenarios();
        let mut kept: Vec<usize> = (0..all.len()).collect();
        for step in &self.steps {
            match step {
                Step::HaveTag(tag) => kept.retain(|&i| all[i].tags.contains(tag)),
                Step::ResideInFeatureFile(g) => {
                    let glob = Glob::negatable(g, false).map_err(Stopped::Refused)?;
                    kept.retain(|&i| glob.is_match(&all[i].rel_path));
                }
                Step::HostPredicate(id, _) => kept = recorded_rule::admitted(host, *id, &kept)?,
                _ => {}
            }
        }
        Ok(kept)
    }

    /// The scenarios every predicate admits (`matchingElements`), in the set's order: what
    /// `.select()` hands back and what the conditions run over; a hand-written predicate, with no
    /// host to call it on, is refused.
    pub fn selected<'s>(&self, set: &'s FeatureSet) -> Result<Vec<&'s Scenario>, Stopped> {
        let all = set.scenarios();
        Ok(self
            .selected_with(set, &mut None)?
            .into_iter()
            .map(|i| all[i])
            .collect())
    }

    /// `RuleBuilder.collectViolations()`, a rule with no hand-written function (the command line's
    /// and the recorded cases'): one with one and no host has no receipt.
    fn collect(&self, set: &FeatureSet) -> CollectResult {
        self.collect_with(set, &mut None)
            .unwrap_or_else(|_| CollectResult::bare(Vec::new()))
    }

    /// `RuleBuilder.collectViolations()`, its hand-written functions called back on `host`.
    fn collect_with(
        &self,
        set: &FeatureSet,
        host: &mut Option<&mut Host<'_>>,
    ) -> Result<CollectResult, Stopped> {
        let all = set.scenarios();
        let indices = self.selected_with(set, host)?;
        let filtered: Vec<&Scenario> = indices.iter().map(|&i| all[i]).collect();
        let description = self.description();
        let rule = (description.as_str(), self.id.as_deref());
        let looked = Looked::at_part(rule, filtered.len(), Some(all.len()), "scenarios");
        let evidence = Evidence::looked(looked);
        if filtered.is_empty() {
            return Ok(CollectResult::new(
                Vec::new(),
                Evidence {
                    source_empty: set.features.is_empty(),
                    ..evidence
                },
            ));
        }
        if !self.asserts() && self.expect_empty.is_none() {
            let id = self.id.clone().unwrap_or_else(|| {
                if description.is_empty() {
                    "unnamed".to_string()
                } else {
                    description.clone()
                }
            });
            return Ok(CollectResult::new(
                vec![terminal::assertion_less_violation_in(
                    &id,
                    &self.advice(),
                    &self.words,
                )],
                evidence,
            ));
        }
        let mut violations = Vec::new();
        for step in &self.steps {
            if let Step::HostCondition(id, _) = step {
                violations.extend(self.host_findings(*id, &indices, &description, host)?);
                continue;
            }
            if matches!(step, Step::HaveUniqueTitles) {
                violations.extend(self.unique_title_findings(&filtered, &description)?);
            }
        }
        Ok(CollectResult::new(violations, evidence))
    }

    /// `condition.evaluate(filtered, context)` of a condition the adopter wrote, called back on the
    /// host: its findings, each with its object's own keys.
    fn host_findings(
        &self,
        id: u64,
        indices: &[usize],
        description: &str,
        host: &mut Option<&mut Host<'_>>,
    ) -> Result<Vec<Violation>, Stopped> {
        let context = ConditionContext {
            rule: description,
            because: self.because.as_deref(),
            rule_id: self.id.as_deref(),
            suggestion: self.suggestion.as_deref(),
            docs: self.docs.as_deref(),
        };
        recorded_rule::evaluated(host, id, indices, &context)
    }

    /// `haveUniqueTitles()` over the selection: a finding for every member of a group of scenarios
    /// with one title in one file (`uniqueByCondition`), each made by `scenarioViolation`.
    fn unique_title_findings(
        &self,
        filtered: &[&Scenario],
        description: &str,
    ) -> Result<Vec<Violation>, Stopped> {
        let found = unique_by(
            filtered,
            |s| format!("{}\0{}", s.rel_path, s.title),
            |s| format!("{} › {}", s.rel_path, s.title),
            |s| format!("{}:{}", s.rel_path, s.line),
            "title",
            Some("titles must be unique within a feature file, or a citation of one is ambiguous"),
        );
        found
            .into_iter()
            .map(|(i, message)| {
                let s = filtered[i];
                // A finding's line is a u32: a scenario past it is in a file of more than 4 GiB,
                // which Node cannot read as one string either.
                let line = u32::try_from(s.line).map_err(|_| {
                    Stopped::Refused(format!("{}: a scenario on line {}", s.rel_path, s.line))
                })?;
                // `scenarioViolation`
                let mut v = Violation {
                    rule: description.to_string(),
                    rule_id: self.id.clone(),
                    element: format!("{}:{} › {}", s.rel_path, s.line, s.title),
                    file: s.file.clone(),
                    line,
                    message,
                    because: self.because.clone(),
                    suggestion: self.suggestion.clone(),
                    docs: self.docs.clone(),
                    ..Violation::default()
                };
                v.keys = Some(written_keys(&SCENARIO_VIOLATION, &v));
                Ok(v)
            })
            .collect()
    }

    /// `evidencedViolations()`: the receipt before the filters, with the kernel's vacuity findings
    /// (what the seam hands the host's terminal, ADR-025 clause 4), its hand-written functions
    /// called back on `host`.
    pub fn evidenced(
        &self,
        set: &FeatureSet,
        host: &mut Option<&mut Host<'_>>,
    ) -> Result<CollectResult, Stopped> {
        Ok(terminal::evidenced(
            &self.rule(),
            self.collect_with(set, host)?,
        ))
    }

    /// The context the filters run in (`ApplyFiltersContext`): the rule's metadata and its
    /// `.excluding(…)`.
    fn context(&self, rule: &TerminalRule) -> RuleContext {
        terminal::filter_context(rule, self.exclusions.clone())
    }

    /// The rule as the kernel's `terminal` takes it, with what it is filtered by.
    pub fn filtered_by(&self) -> RuleContext {
        self.context(&self.rule())
    }

    /// `.violations()`: the evidenced receipt through `applyFilters` (waiver comments read from
    /// disk).
    pub fn violations(&self, set: &FeatureSet, session: &mut Session) -> CollectResult {
        let rule = self.rule();
        let receipt = terminal::evidenced(&rule, self.collect(set));
        let sight = Sight::of(receipt.evidence.as_ref());
        let kept = apply_filters_with(
            session,
            receipt.violations,
            &self.context(&rule),
            &mut DiskWaivers::default(),
            (Flavor::KERNEL, &sight),
            None,
        )
        .kept;
        CollectResult {
            violations: kept,
            evidence: receipt.evidence,
        }
    }

    /// `.check({ format })`: `executeCheck` over the evidenced receipt; `Err` is the error it
    /// throws.
    pub fn check(
        &self,
        set: &FeatureSet,
        format: OutputFormat,
        session: &mut Session,
    ) -> Result<(), RuleError> {
        let rule = self.rule();
        terminal::execute_check(
            session,
            terminal::evidenced(&rule, self.collect(set)),
            &self.context(&rule),
            &mut DiskWaivers::default(),
            &CheckOptions::format(format),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load::parse_feature;

    /// No file of a feature set can hold a waiver, for the kernel reads no comment of a `.feature` file (bug 0421), in any
    /// spelling. So this crate names no file for its rules (ADR-028 clause 2); the day the kernel reads one, this fails and
    /// it has to.
    #[test]
    fn a_feature_file_holds_no_waiver_the_kernel_reads() {
        let text = "# eess-exclude r: why\n// eess-exclude r: why\n<!-- eess-exclude r: why -->\nFeature: F\n";
        let index = eess_kernel::filters::WaiverIndex::of([("f/a.feature".to_string(), text)]);
        assert!(index.files_of("r").is_empty());
    }

    /// The rule the `check:crossval` gate runs over its feature set: `.should().haveUniqueTitles()`.
    #[test]
    fn unique_titles_is_should_have_unique_titles() {
        let rule = ScenarioRule::unique_titles();
        assert_eq!(rule.description(), "should be unique by title");
        let set = FeatureSet {
            root: "f".to_string(),
            features: vec![parse_feature(
                "Feature: A\n  Scenario: same\n  Scenario: same\n",
                "f/a.feature",
                "a.feature",
            )],
        };
        let found = rule.collect(&set).violations;
        let elements: Vec<&str> = found.iter().map(|v| v.element.as_str()).collect();
        assert_eq!(elements, ["a.feature:2 › same", "a.feature:3 › same"]);
    }

    /// Of how many scenarios a rule looked at its own (plan 1285), whether or not it looked at any.
    #[test]
    fn a_rule_says_how_many_of_all_scenarios_it_looked_at() {
        let text = "Feature: A\n  @later\n  Scenario: one\n  Scenario: two\n  Scenario: three\n";
        let set = FeatureSet {
            root: "f".to_string(),
            features: vec![parse_feature(text, "f/a.feature", "a.feature")],
        };
        let entry = |tag: &str| {
            let rule = ScenarioRule {
                steps: vec![
                    Step::That,
                    Step::HaveTag(tag.to_string()),
                    Step::Should,
                    Step::HaveUniqueTitles,
                ],
                id: Some("s/later".to_string()),
                ..ScenarioRule::unique_titles()
            };
            let evidence = rule.collect(&set).evidence.unwrap();
            serde_json::json!(evidence.looked)
        };
        let of = |tag: &str, examined: u32| {
            serde_json::json!([{ "rule": format!("that have tag @{tag} should be unique by title"),
                "ruleId": "s/later", "examined": examined, "of": 3, "unit": "scenarios" }])
        };
        assert_eq!(entry("later"), of("later", 1));
        assert_eq!(entry("never"), of("never", 0));
    }

    /// An exclusion in `silent()` that matches nothing says nothing; one not in it is named as
    /// unused (the kernel's `applyFilters`, its `silent` indices).
    #[test]
    fn an_unused_exclusion_is_named_unless_it_is_silent() {
        let set = FeatureSet {
            root: "f".to_string(),
            features: vec![parse_feature(
                "Feature: A\n  Scenario: one\n",
                "f/a.feature",
                "a.feature",
            )],
        };
        let said = |silent: Silence| {
            let rule = ScenarioRule {
                exclusions: vec![(Exclusion::Text("no such finding".to_string()), silent)],
                ..ScenarioRule::unique_titles()
            };
            let mut session = Session::new("/".to_string());
            let found = rule.violations(&set, &mut session);
            assert_eq!(session.stderr, "");
            let unused = found
                .violations
                .iter()
                .filter_map(eess_kernel::filters::unused_exclusion_of);
            unused
                .map(|(_, entry)| entry.to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(said(Silence::Plain), ["'no such finding'"]);
        assert_eq!(said(Silence::Unstated), ["'no such finding'"]);
        assert_eq!(said(Silence::Stated), [""; 0]);
    }

    /// A finding's line is a `u32`: a scenario past it is refused by name, and the command line's
    /// receipt of a rule that stopped holds nothing.
    #[test]
    fn a_scenario_past_a_findings_line_is_refused() {
        let mut feature = parse_feature(
            "Feature: A\n  Scenario: same\n  Scenario: same\n",
            "f/a.feature",
            "a.feature",
        );
        feature.scenarios[1].line = 1 << 33;
        let set = FeatureSet {
            root: "f".to_string(),
            features: vec![feature],
        };
        let rule = ScenarioRule::unique_titles();
        assert!(matches!(
            rule.collect_with(&set, &mut None),
            Err(Stopped::Refused(why)) if why == "a.feature: a scenario on line 8589934592"
        ));
        assert!(rule.collect(&set).violations.is_empty());
    }
}
