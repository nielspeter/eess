//! The link rules of eess's corpus gate, with no JavaScript: for every document under the roots,
//! the links eess-md's `linksOf`, `unreadLinksOf` and `oneReadingLinksOf` return (stage 1), and for
//! every internal link what `resolveLink` and `linkResolves` say under the site and the repository
//! options (stage 2).
//!
//! md-links <repo root> [--roots work/**,adr/**,docs/**] [--stage extract|judge] [--out FILE|-]
//!          [--threads N]
//! Timings go to stderr. Without `--out`, nothing is written: the run is timed only.
use eess_kernel::fail::{Context, Fail};
use std::io::Write;
use std::path::Path;
use std::time::Instant;

use rayon::prelude::*;
use serde_json::{Map, Value, json};

use crate::links::{self, Doc, DocLinks, Link, Unread};
use crate::mention::{in_roots, read_text, walk};
use crate::{resolve, rules2};

fn blocks_json(o: &mut Map<String, Value>, path: &[std::sync::Arc<links::Block>]) {
    if let Some(last) = path.last() {
        o.insert(
            "block".into(),
            json!({ "line": last.line, "text": last.text.as_str() }),
        );
        o.insert(
            "blockPath".into(),
            path.iter()
                .map(|b| json!({ "line": b.line, "text": b.text.as_str() }))
                .collect(),
        );
    }
}

pub fn link_json(doc: &Doc, l: &Link) -> Value {
    let mut o = Map::new();
    o.insert("url".into(), l.url.clone().into());
    o.insert("text".into(), l.text.clone().into());
    o.insert("line".into(), l.line.into());
    o.insert("external".into(), l.external.into());
    if let Some((s, _)) = l.span {
        let start = doc.unit(s);
        o.insert("urlStart".into(), start.into());
        o.insert(
            "urlEnd".into(),
            (start + l.url.encode_utf16().count()).into(),
        );
    }
    if let Some((label, line)) = &l.definition {
        o.insert("definition".into(), json!({ "label": label, "line": line }));
    }
    blocks_json(&mut o, &l.block_path);
    o.insert(
        "sectionPath".into(),
        crate::piece::strs(&l.section_path).into(),
    );
    if let Some(w) = l.only_where {
        o.insert("onlyWhere".into(), w.into());
    }
    if let Some(s) = l.shadowed_at {
        o.insert("shadowedAt".into(), s.into());
    }
    Value::Object(o)
}

fn unread_json(u: &Unread) -> Value {
    let mut o = Map::new();
    o.insert("line".into(), u.line.into());
    o.insert("cause".into(), u.cause.name().into());
    if let Some(a) = &u.attributes {
        o.insert("attributes".into(), a.clone().into());
    }
    blocks_json(&mut o, &u.block_path);
    o.insert(
        "sectionPath".into(),
        crate::piece::strs(&u.section_path).into(),
    );
    Value::Object(o)
}

/// A finding as this program has always written it: without the `rule` member the gate adds.
fn without_rule(mut finding: Value) -> Value {
    if let Some(o) = finding.as_object_mut() {
        o.remove("rule");
    }
    finding
}

/// `unreadLinkFinding(u, 'so its target is not checked.')`.
fn unread_finding(file: &str, rel: &str, u: &Unread) -> Value {
    without_rule(rules2::unread_link_finding(
        rel,
        file,
        u,
        "so its target is not checked.",
    ))
}

/// `oneReadingFindings`: one finding per line and URL.
fn one_reading_findings(file: &str, rel: &str, links: &[Link]) -> Vec<Value> {
    let mut seen = std::collections::HashSet::new();
    links
        .iter()
        .filter(|l| seen.insert((l.line, l.url.as_str())))
        .map(|l| without_rule(rules2::one_reading_finding(rel, file, l)))
        .collect()
}

pub fn main(args: &[String]) -> Result<(), Fail> {
    let mut root = String::from(".");
    let mut roots: Vec<String> = vec!["work/**".into(), "adr/**".into(), "docs/**".into()];
    let mut stage = String::from("judge");
    let mut out: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let value = |i: usize| args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "--roots" => {
                roots = value(i).split(',').map(str::to_string).collect();
                i += 1;
            }
            "--stage" => {
                stage = value(i);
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
    let walk_ms = ms(t);

    let t = Instant::now();
    let texts: Vec<String> = doc_paths
        .par_iter()
        .map(|p| read_text(root_path, p).unwrap_or_default())
        .collect();
    let read_ms = ms(t);

    let t = Instant::now();
    let docs: Vec<Doc> = doc_paths
        .par_iter()
        .zip(texts.into_par_iter())
        .map(|(rel, text)| {
            let readings = links::parse_readings(&text, true);
            Doc::new((*rel).clone(), text, readings)
        })
        .collect();
    let parse_ms = ms(t);

    let t = Instant::now();
    let extracted: Vec<DocLinks> = docs.par_iter().map(links::links_of).collect();
    let extract_ms = ms(t);

    let mut result = Map::new();
    let t = Instant::now();
    let mut judged = Value::Null;
    if stage == "judge" {
        judged = resolve::judge(root_path, &roots, &files, &docs, &extracted, out.is_some());
    }
    let judge_ms = ms(t);

    let t = Instant::now();
    if let Some(path) = &out {
        let documents: Vec<Value> = docs
            .par_iter()
            .zip(extracted.par_iter())
            .map(|(doc, x)| {
                let file = format!("{}/{}", if root.len() > 1 { root.trim_end_matches('/') } else { &root }, doc.rel);
                json!({
                    "unreadFindings": x.unread.iter().map(|u| unread_finding(&file, &doc.rel, u)).collect::<Vec<_>>(),
                    "oneReadingFindings": one_reading_findings(&file, &doc.rel, &x.one_reading),
                    "relPath": doc.rel,
                    "reading": if matches!(doc.root().children().and_then(|c| c.first()), Some(markdown::mdast::Node::Yaml(_))) { "front-matter" } else { "markdown" },
                    "error": x.error,
                    "links": x.links.iter().map(|l| link_json(doc, l)).collect::<Vec<_>>(),
                    "unread": x.unread.iter().map(unread_json).collect::<Vec<_>>(),
                    "oneReading": x.one_reading.iter().map(|l| link_json(doc, l)).collect::<Vec<_>>(),
                })
            })
            .collect();
        result.insert("files".into(), files.len().into());
        result.insert("documents".into(), documents.into());
        result.insert("judged".into(), judged);
        let bytes = eess_kernel::fail::value_bytes(&crate::sorted(Value::Object(result)));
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

    let n_links: usize = extracted.iter().map(|x| x.links.len()).sum();
    let n_internal: usize = extracted
        .iter()
        .map(|x| x.links.iter().filter(|l| !l.external).count())
        .sum();
    eprintln!(
        "{} files, {} documents, {} links ({} internal) | walk {:.1} ms, read {:.1} ms, parse {:.1} ms, extract {:.1} ms, judge {:.1} ms, output {:.1} ms | total {:.1} ms",
        files.len(),
        docs.len(),
        n_links,
        n_internal,
        walk_ms,
        read_ms,
        parse_ms,
        extract_ms,
        judge_ms,
        output_ms,
        ms(total)
    );
    Ok(())
}
