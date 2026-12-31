//! eess-md's `adrEnforcement` preset (`rules/adr.ts`) over the native builder layer: its three
//! `docs()` rules (`adr/enforcement-declared`, `adr/valid-tiers`, `adr/citations-resolve`) from the
//! call's options, `dispatchRule` with the overrides, `mergeCollectResults` and `finishPreset`.
use crate::num::i64_of;
use std::rc::Rc;

use eess_kernel::collect_result::{CollectResult, Each, Evidence, merge_collect_results_in};
use eess_kernel::format::{FormatOptions, format_violations};
use eess_kernel::report::{PresetReportOptions, ReportMode, finish_preset, unknown_override_line};
use eess_kernel::violation::{Severity, severity_for};
use eess_kernel::words::Words;
use eess_kernel::{Session, Violation};

use crate::builder::{Meta, Receipt, RunError};
use crate::corpus_rule::{NameOf, Pat, Pred};
use crate::docs_rule::{self, DocCond, DocLeaf, DocRule, RowCheck, TableRows};
use crate::link_rule::MdCorpus;

pub const RULE_IDS: [&str; 3] = [
    "adr/enforcement-declared",
    "adr/valid-tiers",
    "adr/citations-resolve",
];

/// `AdrEnforcementOptions`
pub struct AdrOptions {
    pub dir: String,
    pub section: NameOf,
    pub columns: [Pat; 3],
    pub tiers: Vec<u64>,
    pub verify: bool,
    /// Each rule id's severity: `off`, `warn` or `error`.
    pub overrides: Vec<(String, String)>,
    pub report: ReportMode,
    pub expect_empty: bool,
    pub reason: Option<String>,
    /// The merged receipt before `finishPreset`, for a caller that finishes it (the seam's host).
    pub unfinished: bool,
    /// The words of the host that called the preset, which its rules are said in.
    pub words: Words,
}

impl Default for AdrOptions {
    fn default() -> Self {
        AdrOptions {
            dir: "docs/adr/**".into(),
            section: NameOf::Pattern(Pat::fixed("^enforcement$", "i")),
            columns: [
                Pat::fixed("tier", "i"),
                Pat::fixed("mechanism", "i"),
                Pat::fixed("status", "i"),
            ],
            tiers: vec![1, 2, 3, 4, 5],
            verify: true,
            overrides: Vec::new(),
            report: ReportMode::Throw,
            expect_empty: false,
            reason: None,
            unfinished: false,
            words: Words::default(),
        }
    }
}

/// What the preset gives: its receipt, or the `ArchRuleError` it throws with its findings.
pub enum Answer {
    Returned(CollectResult),
    Threw(Vec<Violation>, String),
}

/// `docs(corpus).that().resideInFolder(dir).satisfy(notIndexDoc).should()…`
fn rule_of(o: &AdrOptions, cond: DocCond, id: &str) -> Result<DocRule, String> {
    let mut r = DocRule::default();
    r.t.words = o.words.clone();
    r.t.that();
    r.predicate(Pred::Leaf(DocLeaf::located(true, &o.dir)?));
    r.predicate(Pred::Not(Box::new(Pred::Leaf(DocLeaf::NameMatching(
        Pat::fixed(r"^(README|index)\.md$", "i"),
    )))));
    r.t.should();
    r.condition(cond);
    // `dispatchRule`: `builder.rule({ id })`.
    r.t.rule(Meta {
        id: Some(id.to_string()),
        ..Meta::default()
    });
    Ok(r)
}

fn collected(r: Receipt) -> CollectResult {
    CollectResult::new(
        r.found.into_iter().map(|f| f.v).collect(),
        Evidence {
            examined: i64_of(r.examined),
            source_empty: r.source_empty,
            declared_empty: r.declared_empty,
            dead_glob: r.dead_glob,
            undecided: i64_of(r.undecided),
            looked: Each::of(r.looked),
            ..Evidence::default()
        },
    )
}

/// `validateOverrides(options.overrides, [...RULE_IDS])`: a line for each override key the preset
/// has no rule for, every id listed whether or not it runs.
fn validate_overrides(session: &mut Session, overrides: &[(String, String)]) {
    for (key, _) in overrides {
        if !RULE_IDS.contains(&key.as_str()) {
            session.write_stderr(&unknown_override_line(key, &RULE_IDS.join(", ")));
        }
    }
}

/// `dispatchRule` under `warn`: `writeStderr(formatViolations(violations))`, when there are any.
fn write_warned(session: &mut Session, violations: &[Violation]) {
    if violations.is_empty() {
        return;
    }
    let made = format_violations(
        violations,
        None,
        &FormatOptions::in_folder(&session.cwd, session.color, None),
    );
    session.write_made(made, |s, text| s.write_stderr(&text));
}

/// [`adr_enforcement_writing`], what it writes left out.
pub fn adr_enforcement(c: &MdCorpus, o: &AdrOptions) -> Result<Answer, RunError> {
    adr_enforcement_writing(c, o, &eess_kernel::Invocation::default()).map(|(answer, _)| answer)
}

/// `adrEnforcement(corpus, options)` run as `run` says (its working directory, and whether its
/// output is coloured), with each write it makes on stderr, in order (finding 4993): a line of
/// `validateOverrides` for each override key the preset has no rule for, `dispatchRule`'s
/// `formatViolations` of each `warn` rule's findings, then `finishPreset`'s report (unless the
/// caller finishes the receipt itself).
pub fn adr_enforcement_writing(
    c: &MdCorpus,
    o: &AdrOptions,
    run: &eess_kernel::Invocation,
) -> Result<(Answer, Vec<String>), RunError> {
    let mut session = Session::for_invocation(run);
    validate_overrides(&mut session, &o.overrides);
    let roles = ["tier", "mechanism", "status"];
    let columns: Vec<(String, Pat)> = roles
        .iter()
        .zip(o.columns.iter())
        .map(|(r, p)| (r.to_string(), p.clone()))
        .collect();
    let rows = |row: RowCheck| {
        DocCond::TableRows(Rc::new(TableRows {
            section: Some(o.section.clone()),
            columns: columns.clone(),
            row,
        }))
    };
    let mut rules = vec![
        (
            RULE_IDS[0],
            rule_of(
                o,
                DocCond::HaveTable {
                    section: Some(o.section.clone()),
                    columns: o.columns.to_vec(),
                },
                RULE_IDS[0],
            )?,
        ),
        (
            RULE_IDS[1],
            rule_of(o, rows(RowCheck::Tier(o.tiers.clone())), RULE_IDS[1])?,
        ),
    ];
    if o.verify {
        rules.push((
            RULE_IDS[2],
            rule_of(o, rows(RowCheck::Citations), RULE_IDS[2])?,
        ));
    }
    let mut parts = Vec::new();
    for (id, rule) in &rules {
        let effective = o
            .overrides
            .iter()
            .find(|(k, _)| k == id)
            .map_or("error", |(_, v)| v.as_str());
        match effective {
            "off" => parts.push(CollectResult::new(
                Vec::new(),
                Evidence {
                    examined: 0,
                    not_run: true,
                    ..Evidence::default()
                },
            )),
            "warn" => {
                let r = collected(docs_rule::violations(rule, c)?);
                write_warned(&mut session, &r.violations);
                let Evidence {
                    examined, looked, ..
                } = r.evidence.unwrap_or_default();
                parts.push(CollectResult::new(
                    r.violations
                        .into_iter()
                        .filter(|v| severity_for(v, Severity::Warn) == Severity::Error)
                        .collect(),
                    Evidence {
                        examined,
                        looked,
                        ..Evidence::default()
                    },
                ));
            }
            "error" => parts.push(collected(docs_rule::violations(rule, c)?)),
            other => {
                return Err(RunError::Unsupported(format!(
                    "{}: the severity `{other}`",
                    o.words.step("adrEnforcement")
                )));
            }
        }
    }
    let merged = merge_collect_results_in(&parts, &o.words);
    if o.unfinished {
        return Ok((Answer::Returned(merged), session.stderr_writes().to_vec()));
    }
    let options = PresetReportOptions {
        report: o.report,
        expect_empty: o.expect_empty,
        reason: o.reason.as_deref(),
        ..PresetReportOptions::default()
    };
    let answer = match finish_preset(&mut session, merged, &options) {
        Ok(r) => Answer::Returned(r),
        Err(e) => {
            let message = e.message();
            Answer::Threw(e.violations, message)
        }
    };
    Ok((answer, session.stderr_writes().to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus_load::{self, Options};

    /// eess bug 0447 (finding 6089): a dotted name in a Mechanism cell (`it.skip`,
    /// `describe.each`, `process.env`) is not read as a cited file; a root-level file
    /// (`vitest.config.ts`) still resolves, and a path that is missing still reds. Stock 8595143
    /// reported each dotted name as `cites missing file`.
    #[test]
    fn a_dotted_name_is_not_a_cited_file_and_a_missing_path_still_is() {
        let adr = "# ADR-1\n\n## Enforcement\n\n| Clause | Tier | Mechanism | Status |\n| --- | --- | --- | --- |\n| a | 1 | `it.skip` and `describe.each` | gated |\n| b | 1 | `process.env` beside `vitest.config.ts` | gated |\n| c | 1 | `scripts/gone.mjs` and `README.MD` | gated |\n";
        let files: Vec<(String, String)> = [
            ("docs/adr/0001-x.md", adr),
            ("vitest.config.ts", "export default {}"),
        ]
        .iter()
        .map(|(p, t)| (p.to_string(), t.to_string()))
        .collect();
        let loaded = corpus_load::corpus_from_text(&files, None, &Options::default()).unwrap();
        let texts: std::collections::HashMap<String, String> = files.into_iter().collect();
        let c = MdCorpus::new(&loaded, Box::new(move |rel: &str| texts.get(rel).cloned()))
            .unwrap()
            .of_texts(true);
        let o = AdrOptions {
            report: ReportMode::Return,
            ..AdrOptions::default()
        };
        let Answer::Returned(r) = adr_enforcement(&c, &o).unwrap() else {
            panic!("threw")
        };
        let messages: Vec<&str> = r
            .violations
            .iter()
            .filter(|v| v.rule_id.as_deref() == Some(RULE_IDS[2]))
            .map(|v| v.message.as_str())
            .collect();
        assert_eq!(
            messages,
            [
                "clause \"c\" cites missing file `scripts/gone.mjs`",
                "clause \"c\" cites missing file `README.MD`"
            ]
        );
        for name in [
            "it.skip",
            "describe.each",
            "process.env",
            "eess.finishPreset",
            "1.2",
        ] {
            assert!(!crate::adr::names_a_file(name), "{name}");
        }
        for name in [
            "vitest.config.ts",
            "package.json",
            "a/b.skip",
            "x.YAML",
            ".env.local",
        ] {
            assert!(crate::adr::names_a_file(name), "{name}");
        }
    }
}
