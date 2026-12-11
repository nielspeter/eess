//! The record-mention checks of eess's corpus gate (`scripts/check-corpus.mjs`, plan 0541/0542),
//! with no JavaScript: the mentions `recordMentions(c)` selects, each one's `beLinked()` verdict,
//! every finding the gate builds from them, the skipped-after-ts-archunit receipt, the left-out
//! faults, and the numbers of the gate's `mentions` summary line. The rule itself is `mention::rule`.
//!
//! mention-rule <repo root> [--roots work/**,adr/**,docs/**] [--out FILE|-] [--threads N]
//! Timings go to stderr. Without `--out`, nothing is written: the run is timed only.
use eess_kernel::fail::{Context, Fail};
use std::io::Write;
use std::path::Path;
use std::time::Instant;

use rayon::prelude::*;
use serde_json::json;

use crate::cmd::corpus::parse_once;
use crate::handoff::{self, mentions::Pattern};
use crate::links::Doc;
use crate::mention::{
    self, Found, LeftOut, found_of, in_roots, read_text, record_mention_source, skipped_source,
    walk,
};
use crate::resolve;

pub fn main(args: &[String]) -> Result<(), Fail> {
    let mut root = String::from(".");
    let mut roots: Vec<String> = vec!["work/**".into(), "adr/**".into(), "docs/**".into()];
    let mut out: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let value = |i: usize| args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "--roots" => {
                roots = value(i).split(',').map(str::to_string).collect();
                i += 1;
            }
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
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    let total = Instant::now();

    let t = Instant::now();
    let mut files = Vec::new();
    walk(root_path, "", &mut files);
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

    let t = Instant::now();
    let (record_source, skipped_src) = (record_mention_source(), skipped_source());
    let found: Vec<(Found, Found)> = parsed
        .par_iter()
        .zip(texts.par_iter())
        .map_init(
            || {
                (
                    Pattern::built(&record_source, "gi"),
                    Pattern::built(&skipped_src, "gi"),
                )
            },
            |(record, skipped), ((tree, _, _), text)| {
                crate::parse::with_root!(tree, |node| (
                    found_of(&handoff::mentions::find(node, text, record)),
                    found_of(&handoff::mentions::find(node, text, skipped)),
                ))
            },
        )
        .collect();
    let find_ms = ms(t);

    let t = Instant::now();
    let docs: Vec<Doc> = doc_paths
        .par_iter()
        .zip(texts.into_par_iter())
        .zip(parsed.into_par_iter())
        .map(|((rel, text), (_, readings, _))| Doc::new((*rel).clone(), text, readings))
        .collect();
    let doc_ms = ms(t);

    let t = Instant::now();
    let corpus = resolve::Corpus::new(root_path, &roots, &files, &docs);
    let left_out = LeftOut::read(root_path)?;
    let r = mention::rule(
        &root,
        &files,
        &docs,
        &found,
        &corpus,
        &left_out,
        out.is_some(),
    );
    let rule_ms = ms(t);

    let t = Instant::now();
    if let Some(path) = &out {
        let result = json!({
            "patterns": { "record": record_source, "skipped": skipped_src },
            "documents": docs.len(), "mentions": r.items, "findings": r.findings, "skippedFindings": r.skipped_findings,
            "summary": r.summary, "notPorted": r.not_ported,
        });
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
    eprintln!(
        "mentions  {} record mention(s) examined · {} unlinked · {} skipped after ts-archunit · {} fold-era records left out ({} documents, {} as pinned) · {}{} finding(s) of the mention rule",
        r.examined,
        r.unlinked,
        r.skipped,
        r.left_out_records,
        r.left_out_documents,
        r.left_out_documents - r.faults,
        if r.join_ran {
            format!(
                "{} link(s) to a record judged by their target, {} title link(s) not judged · ",
                r.linked - r.title_links,
                r.title_links
            )
        } else {
            "the record-mention join did not run · ".to_string()
        },
        r.findings.len()
    );
    eprintln!(
        "{} files, {} documents | walk+read {:.1} ms, parse {:.1} ms, find mentions {:.1} ms, documents {:.1} ms, rule {:.1} ms, output {:.1} ms | total {:.1} ms, without walk, read and parse {:.1} ms",
        files.len(),
        docs.len(),
        read_ms,
        parse_ms,
        find_ms,
        doc_ms,
        rule_ms,
        output_ms,
        ms(total),
        find_ms + doc_ms + rule_ms
    );
    Ok(())
}
