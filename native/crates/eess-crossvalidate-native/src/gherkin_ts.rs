//! `gherkin-ts.ts`: tests that cite a scenario in their title, against the feature set.
use std::collections::HashSet;

use eess_kernel::collect_result::{CollectResult, with_source_empty};
use eess_kernel::notes::Looked;
use eess_kernel::path_suffix::{Resolved, resolve_suffix};
use eess_kernel::paths;
use eess_kernel::{Session, Violation};

use crate::preset::{
    PresetOptions, VIOLATIONS_FOR, WITH_SUGGESTION, finish_preset, receipt, shaped,
};
use eess_gherkin_native::load::{FeatureSet, Scenario};

use crate::it_title::it_or_test_title_of;
use crate::re::{Re, string, units};
use crate::ts::Project;

pub struct Site {
    pub title: String,
    pub file: String,
    pub line: u64,
}

/// `itTitles`
pub fn it_titles(project: &Project) -> Vec<Site> {
    let mut out = Vec::new();
    for file in &project.files {
        for call in &file.calls {
            let root = call.object.as_deref().unwrap_or(&call.method);
            if root != "it" && root != "test" {
                continue;
            }
            if let Some(title) = it_or_test_title_of(&call.enriched) {
                out.push(Site {
                    title,
                    file: file.path.clone(),
                    line: u64::from(call.line),
                });
            }
        }
    }
    out
}

/// `defaultExtract`: `<path>.feature › <title>` or `·`.
pub fn default_extract(title: &str) -> Option<(String, String)> {
    static RE: std::sync::OnceLock<Re> = std::sync::OnceLock::new();
    if !title.contains(".feature") {
        return None;
    }
    let re = RE.get_or_init(|| Re::fixed(r"^(?<path>.*\.feature)\s*[›·]\s*(?<title>.+)$", ""));
    let text = units(title);
    let found = re.exec(&text, 0)?;
    let (p, t) = (
        found.groups.first().copied().flatten()?,
        found.groups.get(1).copied().flatten()?,
    );
    Some((string(&text[p.0..p.1]), string(&text[t.0..t.1])))
}

fn feature_paths(set: &FeatureSet) -> Vec<String> {
    set.features.iter().map(|f| f.rel_path.clone()).collect()
}
fn loaded_nothing(project: &Project, set: &FeatureSet) -> bool {
    project.loaded_nothing() || set.features.is_empty()
}

const RULE: &str = "tests that cite a scenario should cite one that exists";
const COVERED: &str = "every scenario should be proven by a citing test";
const EXEMPT: &str = "an exempt scenario should have its exemption removed once a test cites it";

/// How many scenarios `rule` asks about, of all in the feature set.
fn of_scenarios(rule: (&str, Option<&str>), asked: &[&Scenario], set: &FeatureSet) -> Looked {
    Looked::at_part(rule, asked.len(), Some(set.scenarios().len()), "scenarios")
}

/// What reads a citation from a test's title: `defaultExtract`, or the caller's own `extract`
/// (answered by the host that wrote it, ADR-025 clause 6).
pub type Extract<'a> = &'a dyn Fn(&str) -> Option<(String, String)>;

/// `scenarioTestsResolve`
pub fn scenario_tests_resolve(
    project: &Project,
    set: &FeatureSet,
    options: &PresetOptions,
    io: &mut Session,
) -> Result<CollectResult, String> {
    scenario_tests_resolve_by(project, set, &default_extract, options, io)
}

/// `scenarioTestsResolve` with its `extract`.
pub fn scenario_tests_resolve_by(
    project: &Project,
    set: &FeatureSet,
    extract: Extract<'_>,
    options: &PresetOptions,
    io: &mut Session,
) -> Result<CollectResult, String> {
    let keys: HashSet<String> = set
        .scenarios()
        .iter()
        .map(|s| format!("{} {}", s.rel_path, s.title))
        .collect();
    let paths = feature_paths(set);
    let mut violations = Vec::new();
    let mut examined = 0;
    let v = |site: &Site, message: String, because: &str| {
        shaped(
            Violation {
                rule: RULE.to_string(),
                rule_id: Some("crossval/scenario-tests-resolve".to_string()),
                element: format!("{}:{}", site.file, site.line),
                file: site.file.clone(),
                line: crate::numbers::line(site.line),
                message,
                because: Some(because.to_string()),
                ..Violation::default()
            },
            &VIOLATIONS_FOR,
        )
    };
    let sites = it_titles(project);
    // A title that cites no scenario is no fault, and a convention that has slipped is seen in how few do.
    let titles = sites.len();
    for site in sites {
        let Some((path, title)) = extract(&site.title) else {
            continue;
        };
        examined += 1;
        match resolve_suffix(&paths, &path) {
            Resolved::None => violations.push(v(
                &site,
                format!("cites `{path}` — no such feature file in the set"),
                "a test citing a missing behavior spec is a dangling reference",
            )),
            Resolved::Ambiguous(files) => violations.push(v(
                &site,
                format!(
                    "cites `{path}` — ambiguous, matches {} feature files ({})",
                    files.len(),
                    files.join(", ")
                ),
                "an ambiguous citation cannot be mechanically resolved; cite a longer suffix",
            )),
            Resolved::Exact(rel) | Resolved::Unique(rel) => {
                if !keys.contains(&format!("{rel} {title}")) {
                    violations.push(v(&site, format!("cites '{title}' in `{rel}` — no such scenario in that feature file"), "a renamed or deleted scenario must not silently orphan the test that proves it"));
                }
            }
        }
    }
    let rule = (RULE, Some("crossval/scenario-tests-resolve"));
    let looked = Looked::at_part(rule, examined, Some(titles), "test titles");
    finish_preset(
        with_source_empty(loaded_nothing(project, set), receipt(violations, looked)),
        options,
        io,
    )
}

/// `citedScenarioSites`: the key a test cites, and the last test that cites it, in the order the
/// keys were first cited, each title read by `extract`.
pub fn cited_scenario_sites_by(
    project: &Project,
    set: &FeatureSet,
    extract: Extract<'_>,
) -> Vec<(String, Site)> {
    let paths = feature_paths(set);
    let mut out: Vec<(String, Site)> = Vec::new();
    for site in it_titles(project) {
        let Some((path, title)) = extract(&site.title) else {
            continue;
        };
        let (Resolved::Exact(rel) | Resolved::Unique(rel)) = resolve_suffix(&paths, &path) else {
            continue;
        };
        let key = format!("{rel} {title}");
        match out.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = site,
            None => out.push((key, site)),
        }
    }
    out
}

/// `scenariosCovered`, with `include` as the scenarios that do not carry `exempt_tag`.
pub fn scenarios_covered(
    project: &Project,
    set: &FeatureSet,
    exempt_tag: Option<&str>,
    options: &PresetOptions,
    io: &mut Session,
) -> Result<CollectResult, String> {
    let include = |s: &Scenario| exempt_tag.is_none_or(|t| !s.tags.iter().any(|x| x == t));
    scenarios_covered_by(project, set, &default_extract, &include, options, io)
}

/// `scenariosCovered` with its `extract` and its `include`.
pub fn scenarios_covered_by(
    project: &Project,
    set: &FeatureSet,
    extract: Extract<'_>,
    include: &dyn Fn(&Scenario) -> bool,
    options: &PresetOptions,
    io: &mut Session,
) -> Result<CollectResult, String> {
    let covered: HashSet<String> = cited_scenario_sites_by(project, set, extract)
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    let considered: Vec<&Scenario> = set.scenarios().into_iter().filter(|s| include(s)).collect();
    let violations = considered
        .iter()
        .filter(|s| !covered.contains(&format!("{} {}", s.rel_path, s.title)))
        .map(|s| {
            shaped(
                Violation {
                    rule: COVERED.to_string(),
                    rule_id: Some("crossval/scenarios-covered".to_string()),
                    element: format!("{} › {}", s.rel_path, s.title),
                    file: s.file.clone(),
                    line: crate::numbers::line(s.line),
                    message: "no test cites this scenario".to_string(),
                    because: Some(
                        "an unproven use-case flow is a spec with no gate behind it".to_string(),
                    ),
                    ..Violation::default()
                },
                &VIOLATIONS_FOR,
            )
        })
        .collect();
    let rule = (COVERED, Some("crossval/scenarios-covered"));
    let looked = of_scenarios(rule, &considered, set);
    finish_preset(
        with_source_empty(loaded_nothing(project, set), receipt(violations, looked)),
        options,
        io,
    )
}

/// `scenarioExemptionsCurrent`, with `isExempt` as the scenarios that carry `exempt_tag`.
pub fn scenario_exemptions_current(
    project: &Project,
    set: &FeatureSet,
    exempt_tag: &str,
    options: &PresetOptions,
    io: &mut Session,
) -> Result<CollectResult, String> {
    let is_exempt = |s: &Scenario| s.tags.iter().any(|x| x == exempt_tag);
    scenario_exemptions_current_by(project, set, &default_extract, &is_exempt, options, io)
}

/// `scenarioExemptionsCurrent` with its `extract` and its `isExempt`.
pub fn scenario_exemptions_current_by(
    project: &Project,
    set: &FeatureSet,
    extract: Extract<'_>,
    is_exempt: &dyn Fn(&Scenario) -> bool,
    options: &PresetOptions,
    io: &mut Session,
) -> Result<CollectResult, String> {
    let sites = cited_scenario_sites_by(project, set, extract);
    let exempt: Vec<&Scenario> = set
        .scenarios()
        .into_iter()
        .filter(|s| is_exempt(s))
        .collect();
    let cwd = io.cwd.clone();
    let violations = exempt
        .iter()
        .filter_map(|s| {
            let key = format!("{} {}", s.rel_path, s.title);
            let (_, site) = sites.iter().find(|(k, _)| *k == key)?;
            Some(shaped(Violation {
                rule: EXEMPT.to_string(),
                rule_id: Some("crossval/scenario-exemption-stale".to_string()),
                element: format!("{} › {}", s.rel_path, s.title),
                file: s.file.clone(),
                line: crate::numbers::line(s.line),
                message: format!("scenario \"{}\" is exempt but {}:{} already cites it", s.title, paths::relative(&cwd, &cwd, &site.file), site.line),
                because: Some("an exemption that has outlived its reason is a silent hole in the coverage gate".to_string()),
                suggestion: Some("if the scenario is genuinely done, remove the exempting tag; if the exemption is still intentional (flaky, partial, tracked elsewhere), narrow isExempt to exclude it".to_string()),
                ..Violation::default()
            }, &WITH_SUGGESTION))
        })
        .collect();
    let rule = (EXEMPT, Some("crossval/scenario-exemption-stale"));
    let looked = of_scenarios(rule, &exempt, set);
    finish_preset(
        with_source_empty(loaded_nothing(project, set), receipt(violations, looked)),
        options,
        io,
    )
}

/// `scenarioTestStats`: (citations, scenarios)
pub fn stats(project: &Project, set: &FeatureSet) -> (usize, usize) {
    stats_by(project, set, &default_extract)
}

/// `scenarioTestStats` with its `extract`.
pub fn stats_by(project: &Project, set: &FeatureSet, extract: Extract<'_>) -> (usize, usize) {
    (
        it_titles(project)
            .iter()
            .filter(|s| extract(&s.title).is_some())
            .count(),
        set.scenarios().len(),
    )
}

#[cfg(test)]
mod tests {
    use eess_gherkin_native::load::parse_feature;

    use super::*;

    #[test]
    fn a_rule_over_scenarios_says_of_how_many_it_asks() {
        let text = "Feature: A\n  Scenario: one\n  Scenario: two\n";
        let set = FeatureSet {
            root: "f".to_string(),
            features: vec![parse_feature(text, "f/a.feature", "a.feature")],
        };
        let first = &set.scenarios()[..1];
        let looked = of_scenarios((COVERED, Some("x/y")), first, &set);
        assert_eq!(
            serde_json::json!(looked),
            serde_json::json!({ "rule": COVERED, "ruleId": "x/y", "examined": 1, "of": 2, "unit": "scenarios" })
        );
    }
}
