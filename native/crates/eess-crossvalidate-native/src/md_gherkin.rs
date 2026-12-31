//! `md-gherkin.ts`: a Markdown document's scenario citations, against the feature set.
use std::collections::HashSet;

use eess_kernel::collect_result::{CollectResult, with_source_empty};
use eess_kernel::glob::Glob;
use eess_kernel::notes::Looked;
use eess_kernel::path_suffix::{Resolved, resolve_suffix};
use eess_kernel::{Session, Violation};

use crate::preset::{PresetOptions, VIOLATIONS_FOR, finish_preset, receipt, shaped};
use eess_gherkin_native::load::FeatureSet;

use crate::md::{Corpus, Doc};
use crate::re::{Re, string};

pub struct Citation<'a> {
    pub path: String,
    pub title: Option<String>,
    pub doc: &'a Doc,
    pub line: u64,
}

struct Grammar {
    feature_path: Re,
    title: Re,
}
fn grammar() -> &'static Grammar {
    static G: std::sync::OnceLock<Grammar> = std::sync::OnceLock::new();
    G.get_or_init(|| Grammar {
        feature_path: Re::fixed(r"`([^`\n]+\.feature)`", "g"),
        title: Re::fixed(r#"['"'']([^'"'']+)['"'']"#, ""),
    })
}

/// `defaultExtract` over one line.
pub fn default_extract(line: &[u16]) -> Vec<(String, Option<String>)> {
    let g = grammar();
    let mut out = Vec::new();
    let mut at = 0;
    while at <= line.len() {
        let Some(found) = g.feature_path.exec(line, at) else {
            break;
        };
        at = if found.end == found.start {
            found.end + 1
        } else {
            found.end
        };
        let Some((s, e)) = found.groups.first().copied().flatten() else {
            continue;
        };
        let rest = &line[found.end..];
        let title = g
            .title
            .exec(rest, 0)
            .and_then(|m| m.groups.first().copied().flatten())
            .map(|(ts, te)| string(&rest[ts..te]));
        out.push((string(&line[s..e]), title));
    }
    out
}

/// What reads the citations of one prose line: `defaultExtract`, or the caller's own `extract`
/// (answered by the host that wrote it, ADR-025 clause 6), with `None`.
pub type Extract<'a> = Option<&'a dyn Fn(&[u16]) -> Vec<(String, Option<String>)>>;

/// The prose lines `extractCitations` hands an `extract`, of every document in `dir`.
pub fn prose_lines(corpus: &Corpus, dir: &str) -> Result<Vec<Vec<u16>>, String> {
    let in_dir = Glob::negatable(dir, false)?;
    Ok(corpus
        .docs
        .iter()
        .filter(|doc| in_dir.is_match(&doc.rel))
        .flat_map(crate::md::Doc::prose_lines)
        .collect())
}

/// `extractCitations` with its `extract`.
pub fn citations_by<'a>(
    corpus: &'a Corpus,
    dir: &str,
    extract: Extract<'_>,
) -> Result<Vec<Citation<'a>>, String> {
    let in_dir = Glob::negatable(dir, false)?;
    let mut out = Vec::new();
    for doc in &corpus.docs {
        if !in_dir.is_match(&doc.rel) {
            continue;
        }
        // The default reads a backticked `….feature`: a document without one cites nothing.
        if extract.is_none() && !doc.text.contains(".feature`") {
            continue;
        }
        for (i, line) in doc.prose_lines().iter().enumerate() {
            let cited = match extract {
                Some(read) => read(line),
                None => default_extract(line),
            };
            for (path, title) in cited {
                out.push(Citation {
                    path,
                    title,
                    doc,
                    line: i as u64 + 1,
                });
            }
        }
    }
    Ok(out)
}

const RULE: &str = "markdown scenario citations should resolve against the feature set";

/// `scenarioCitationsResolve`
pub fn scenario_citations_resolve(
    corpus: &Corpus,
    set: &FeatureSet,
    dir: &str,
    options: &PresetOptions,
    io: &mut Session,
) -> Result<CollectResult, String> {
    scenario_citations_resolve_by(corpus, set, dir, None, options, io)
}

/// `scenarioCitationsResolve` with its `extract`.
pub fn scenario_citations_resolve_by(
    corpus: &Corpus,
    set: &FeatureSet,
    dir: &str,
    extract: Extract<'_>,
    options: &PresetOptions,
    io: &mut Session,
) -> Result<CollectResult, String> {
    let keys: HashSet<String> = set
        .scenarios()
        .iter()
        .map(|s| format!("{}\0{}", s.rel_path, s.title))
        .collect();
    let paths: Vec<String> = set.features.iter().map(|f| f.rel_path.clone()).collect();
    let mut violations = Vec::new();
    let mut examined = 0;
    let v = |c: &Citation, message: String, because: &str| {
        shaped(
            Violation {
                rule: RULE.to_string(),
                rule_id: Some("crossval/scenario-citations-resolve".to_string()),
                element: format!("{}:{}", c.doc.rel, c.line),
                file: c.doc.file.clone(),
                line: crate::numbers::line(c.line),
                message,
                because: Some(because.to_string()),
                ..Violation::default()
            },
            &VIOLATIONS_FOR,
        )
    };
    for c in citations_by(corpus, dir, extract)? {
        examined += 1;
        match resolve_suffix(&paths, &c.path) {
            Resolved::None => violations.push(v(
                &c,
                format!("cites `{}` — no such feature file in the set", c.path),
                "a story that cites a missing behavior spec is a dangling reference",
            )),
            Resolved::Ambiguous(files) => violations.push(v(
                &c,
                format!(
                    "cites `{}` — ambiguous, matches {} feature files ({})",
                    c.path,
                    files.len(),
                    files.join(", ")
                ),
                "an ambiguous citation cannot be mechanically resolved; cite a longer suffix",
            )),
            Resolved::Exact(rel) | Resolved::Unique(rel) => {
                if let Some(title) = &c.title
                    && !keys.contains(&format!("{rel}\0{title}"))
                {
                    violations.push(v(&c, format!("cites '{title}' in `{rel}` — no such scenario in that feature file"), "a renamed or deleted scenario must not silently orphan the story that cites it"));
                }
            }
        }
    }
    let rule = (RULE, Some("crossval/scenario-citations-resolve"));
    let looked = Looked::at_part(rule, examined, None, "scenario citations");
    finish_preset(
        with_source_empty(
            corpus.docs.is_empty() || set.features.is_empty(),
            receipt(violations, looked),
        ),
        options,
        io,
    )
}

/// `scenarioCitationStats`: (citations, features, scenarios)
pub fn stats(
    corpus: &Corpus,
    set: &FeatureSet,
    dir: &str,
) -> Result<(usize, usize, usize), String> {
    stats_by(corpus, set, dir, None)
}

/// `scenarioCitationStats` with its `extract`.
pub fn stats_by(
    corpus: &Corpus,
    set: &FeatureSet,
    dir: &str,
    extract: Extract<'_>,
) -> Result<(usize, usize, usize), String> {
    Ok((
        citations_by(corpus, dir, extract)?.len(),
        set.features.len(),
        set.scenarios().len(),
    ))
}

#[cfg(test)]
mod tests {
    use eess_kernel::source_roots::SourceText;

    use crate::re::units;

    /// The lines `extractCitations` hands a caller's `extract`: every line of
    /// `proseText(doc.text, 'closed-fences', doc.root)` of each document in `dir`, a closed fence's
    /// lines blank and an unclosed one's kept (bug 0287), and nothing of a document outside `dir`.
    /// The expected lines are what stock 8595143's `proseText` gives these texts in `corpusFromText`.
    #[test]
    fn an_extract_is_handed_the_prose_lines_of_the_documents_in_dir() {
        let files = vec![
            (
                "docs/a.md".to_string(),
                "# A\n\nSee `x.feature` 'One'.\n\n```\n`y.feature` 'Two'\n```\n\n```\nunclosed `w.feature`\n"
                    .to_string(),
            ),
            ("other/b.md".to_string(), "# B\n\n`b.feature`\n".to_string()),
        ];
        let corpus =
            crate::md::corpus_from_text(&files, None, None, &[], &mut SourceText::default())
                .unwrap();
        let expected: Vec<Vec<u16>> = [
            "# A",
            "",
            "See `x.feature` 'One'.",
            "",
            "",
            "",
            "",
            "",
            "```",
            "unclosed `w.feature`",
            "",
        ]
        .into_iter()
        .map(units)
        .collect();
        assert_eq!(super::prose_lines(&corpus, "docs/**").unwrap(), expected);
    }
}
