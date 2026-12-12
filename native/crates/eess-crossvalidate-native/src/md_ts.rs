//! `md-ts.ts`: every `it('…')` title an ADR's Enforcement table cites exists as a test.
use eess_kernel::Session;
use eess_kernel::collect_result::CollectResult;
use eess_kernel::glob::Glob;

use crate::preset::{PresetOptions, finish_preset};

use crate::corr::{self, Direction, Item, Side};
use crate::it_title::{cited_it_titles, it_title_of};
use crate::md::Corpus;
use crate::re::Name;
use crate::re::Re;
use crate::ts::Project;

const BECAUSE: &str = "an ADR that cites a test must cite one that exists";

pub struct Options {
    pub dir: String,
    pub section: Name,
    pub mechanism_column: Re,
    pub expect_non_empty: bool,
    pub preset: PresetOptions,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            dir: "docs/adr/**".to_string(),
            section: Name::Pattern(Re::fixed("^enforcement$", "i")),
            mechanism_column: Re::fixed("mechanism", "i"),
            expect_non_empty: false,
            preset: PresetOptions::default(),
        }
    }
}

pub struct Citation {
    pub title: String,
    pub adr: String,
    pub line: u64,
}

/// `extractCitations`
pub fn citations(corpus: &Corpus, options: &Options) -> Result<Vec<Citation>, String> {
    let in_dir = Glob::negatable(&options.dir, false)?;
    let mut out = Vec::new();
    for doc in &corpus.docs {
        if !in_dir.is_match(&doc.rel) {
            continue;
        }
        let table = doc.m().tables.iter().find(|t| {
            t.section_path.iter().any(|h| options.section.matches(h))
                && t.header
                    .iter()
                    .any(|h| options.mechanism_column.test_str(h))
        });
        let Some(table) = table else { continue };
        let Some(index) = table
            .header
            .iter()
            .position(|h| options.mechanism_column.test_str(h))
        else {
            continue;
        };
        for row in &table.rows {
            let Some(cell) = row.get(index) else { continue };
            for title in cited_it_titles(cell) {
                out.push(Citation {
                    title,
                    adr: doc.rel.clone(),
                    line: table.line,
                });
            }
        }
    }
    Ok(out)
}

/// `adrCitationStats`: (citations, adrs)
pub fn stats(corpus: &Corpus, options: &Options) -> Result<(usize, usize), String> {
    let in_dir = Glob::negatable(&options.dir, false)?;
    Ok((
        citations(corpus, options)?.len(),
        corpus
            .docs
            .iter()
            .filter(|d| in_dir.is_match(&d.rel))
            .count(),
    ))
}

/// `extractTestDefs`: (title, file)
pub fn test_defs(project: &Project) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for file in &project.files {
        for call in &file.calls {
            if call.object.as_deref().unwrap_or(&call.method) != "it" {
                continue;
            }
            if let Some(title) = it_title_of(&call.enriched) {
                out.push((title, file.path.clone()));
            }
        }
    }
    out
}

/// `adrCitationsResolve`: `Err` is the message of what it throws.
pub fn adr_citations_resolve(
    corpus: &Corpus,
    project: &Project,
    options: &Options,
    io: &mut Session,
) -> Result<CollectResult, String> {
    if options.expect_non_empty && options.preset.expect_empty {
        return Err("adrCitationsResolve was given both expectNonEmpty and expectEmpty. Declare that the ADRs cite tests (expectNonEmpty) or that they legitimately cite none (expectEmpty), not both.".to_string());
    }
    let left = Side {
        label: "cited it()".to_string(),
        items: citations(corpus, options)?
            .into_iter()
            .map(|c| Item {
                name: format!("it('{}')", c.title),
                key: c.title,
                file: Some(c.adr),
                line: Some(c.line),
            })
            .collect(),
        source_empty: corpus.docs.is_empty(),
    };
    let right = Side {
        label: "test".to_string(),
        items: test_defs(project)
            .into_iter()
            .map(|(title, file)| Item {
                name: format!("it('{title}')"),
                key: title,
                file: Some(file),
                line: None,
            })
            .collect(),
        source_empty: project.loaded_nothing(),
    };
    let suggest = "Fix: the cited title is compared as raw source text — if the test was renamed, match the citation to it character for character (escapes included); if it was deleted, restore it or retire the clause it enforced.";
    let found = corr::violations(
        &left,
        &right,
        Direction::LeftToRight,
        "crossval/adr-citations-resolve",
        Some(BECAUSE),
        options.expect_non_empty.then_some(false),
        Some(suggest),
        io,
    );
    let mut preset = options.preset.clone();
    if preset.reason.is_none() {
        preset.reason = Some(BECAUSE.to_string());
    }
    finish_preset(found, &preset, io)
}
