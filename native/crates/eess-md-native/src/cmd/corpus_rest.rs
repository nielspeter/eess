//! The rest of eess's corpus gate (`scripts/check-corpus.mjs`), with no JavaScript: the rules behind
//! its `states`, `closed`, `numbers`, `titles`, `done`, `extends`, `lanes` and `proposals` summary
//! lines, and the record-mention target join behind `mentions`. For each: the items the rule
//! examines, every finding, and the gate's summary line.
//!
//! md-corpus-rest <repo root> [--out FILE|-] [--threads N]
//! Timings go to stderr. Without `--out`, nothing is written: the run is timed only.
use eess_kernel::fail::{Context, Fail};
use std::io::Write;
use std::path::Path;
use std::time::Instant;

use rayon::prelude::*;
use serde_json::{Map, json};

use crate::cmd::corpus::parse_once;
use crate::docs::D;
use crate::links::{self, Doc, DocLinks};
use crate::mention::{in_roots, read_text};
use crate::{RuleOut, World, glob, handoff, mention, resolve, rules, rules2};

const FROZEN: [&str; 5] = [
    "**/completed/**",
    "**/wont-do/**",
    "**/fixed/**",
    "**/archived/**",
    "work/spikes/**",
];

pub fn main(args: &[String]) -> Result<(), Fail> {
    let mut root = String::from(".");
    let mut out: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let value = |i: usize| args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "--out" => {
                out = Some(value(i));
                i += 1;
            }
            "--threads" => {
                let n: usize = value(i).parse().unwrap_or(0);
                rayon::ThreadPoolBuilder::new()
                    .num_threads(n)
                    .build_global()
                    .context("threads")?;
                i += 1;
            }
            other => root = other.to_string(),
        }
        i += 1;
    }
    let root = if root.len() > 1 {
        root.trim_end_matches('/').to_string()
    } else {
        root
    };
    let root_path = Path::new(&root);
    let roots: Vec<String> = vec!["work/**".into(), "adr/**".into(), "docs/**".into()];
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    let total = Instant::now();
    let want = out.is_some();

    let t = Instant::now();
    let mut files = Vec::new();
    mention::walk(root_path, "", &mut files);
    let doc_paths: Vec<&String> = files
        .iter()
        .filter(|p| p.ends_with(".md") && in_roots(&roots, p))
        .collect();
    let texts: Vec<String> = doc_paths
        .par_iter()
        .map(|p| read_text(root_path, p).unwrap_or_default())
        .collect();
    let read_ms = ms(t);

    let t = Instant::now();
    let parsed: Vec<crate::cmd::corpus::ParsedOnce> =
        texts.par_iter().map(|text| parse_once(text)).collect();
    let parse_ms = ms(t);

    // The document model: sections, tables, prose lines.
    let t = Instant::now();
    let frozen = glob::Glob::fixed_any(&FROZEN);
    let (record_source, skipped_src) =
        (mention::record_mention_source(), mention::skipped_source());
    let found: Vec<(mention::Found, mention::Found)> = parsed
        .par_iter()
        .zip(texts.par_iter())
        .map_init(
            || {
                (
                    handoff::mentions::Pattern::built(&record_source, "gi"),
                    handoff::mentions::Pattern::built(&skipped_src, "gi"),
                )
            },
            |(record, skipped), ((tree, _, _), text)| {
                crate::parse::with_root!(tree, |node| (
                    mention::found_of(&handoff::mentions::find(node, text, record)),
                    mention::found_of(&handoff::mentions::find(node, text, skipped)),
                ))
            },
        )
        .collect();
    let find_ms = ms(t);
    let t = Instant::now();
    let built: Vec<(D, Doc)> = doc_paths
        .par_iter()
        .zip(texts.into_par_iter())
        .zip(parsed.into_par_iter())
        .map(|((rel, text), (tree, readings, not_read))| {
            let d = D::new(&root, rel, frozen.is_match(rel), &text, tree, not_read);
            (d, Doc::new((*rel).clone(), text, readings))
        })
        .collect();
    let (ds, docs): (Vec<D>, Vec<Doc>) = built.into_iter().unzip();
    let model_ms = ms(t);

    let extracted: Vec<DocLinks> = docs.par_iter().map(links::links_of).collect();
    let w = World::new(&root, &files, (&ds, &docs, &extracted));
    let mut rules: Vec<(&str, RuleOut, f64)> = Vec::new();
    let mut timed = |name: &'static str, work: &mut dyn FnMut() -> RuleOut| {
        let t = Instant::now();
        let out = work();
        rules.push((name, out, ms(t)));
    };
    timed("states", &mut || rules::states(&w));
    timed("closed", &mut || rules::closed(&w));
    timed("numbers", &mut || rules::numbers(&w));
    timed("titles", &mut || rules::titles(&w));
    timed("done", &mut || rules::done(&w));
    timed("extends", &mut || rules2::extends(&w));
    timed("lanes", &mut || rules2::lanes(&w));
    timed("proposals", &mut || rules2::proposals(&w));
    let t = Instant::now();
    let corpus = resolve::Corpus::new(root_path, &roots, &files, &docs);
    let left_out = mention::LeftOut::read(root_path)?;
    let mentions = mention::rule(&root, &files, &docs, &found, &corpus, &left_out, false);
    let mention_ms = ms(t);
    timed("mentions", &mut || rules2::join(&w, &mentions));
    for note in &mentions.not_ported {
        w.not_ported(note);
    }

    let t = Instant::now();
    if let Some(path) = &out {
        let mut by_rule = Map::new();
        for (name, r, _) in &rules {
            by_rule.insert(
                (*name).to_string(),
                json!({ "items": r.items, "findings": r.findings, "summary": r.summary }),
            );
        }
        let result =
            json!({ "documents": ds.len(), "rules": by_rule, "notPorted": *w.not_ported.borrow() });
        let bytes = eess_kernel::fail::value_bytes(&crate::sorted(result));
        if path == "-" {
            std::io::stdout()
                .lock()
                .write_all(&bytes)
                .context("stdout")?;
        } else {
            std::fs::write(path, bytes).context("write")?;
        }
    }
    let output_ms = ms(t);
    let _ = want;
    for (_, r, _) in &rules {
        eprintln!("{}", r.summary);
    }
    let rule_ms: f64 = rules.iter().map(|r| r.2).sum();
    eprintln!(
        "{} files, {} documents | walk+read {:.1} ms, parse {:.1} ms, find mentions {:.1} ms, document model {:.1} ms | {} | mention rule (ported elsewhere, the join reads it) {:.1} ms | output {:.1} ms | total {:.1} ms, the rules here without walk, read and parse {:.1} ms (with the document model {:.1} ms)",
        files.len(),
        ds.len(),
        read_ms,
        parse_ms,
        find_ms,
        model_ms,
        rules
            .iter()
            .map(|(name, _, t)| format!("{name} {t:.1} ms"))
            .collect::<Vec<_>>()
            .join(", "),
        mention_ms,
        output_ms,
        ms(total),
        rule_ms,
        rule_ms + model_ms,
    );
    Ok(())
}
