//! The ADR enforcement rule of eess-md (`adrEnforcement` in `packages/md/src/rules/adr.ts`), as the
//! gate `scripts/check-corpus.mjs` runs it (`{ dir: 'adr/**', report: 'return' }`), with no
//! JavaScript: walk the repository, read the ADR documents, read the rows of each one's Enforcement
//! table, and give the rule's findings. Prints JSON for the differential, or the gate's summary.
use super::*;
use eess_kernel::fail::{Context, Fail};
use std::collections::HashSet;
use std::path::Path;
use std::time::Instant;

use markdown::mdast::Node;
use markdown::to_mdast;

use crate::front_matter;
use crate::glob::Glob;
use crate::mention::walk;
use rayon::prelude::*;
use serde_json::{Map, Value, json};

// ---------- the walk (kernel `walkFiles`), copied from proto/md-pointers ----------

// ---------- globs (the subset of picomatch the gate uses), copied from proto/md-pointers ----------

// ---------- JavaScript regular expressions and strings ----------

// ---------- parsing (`parseFresh`) ----------

/// `parseFresh`: a line-1 `---` block is front matter only if it is a YAML mapping holding nothing
/// a Markdown reader checks; otherwise the whole document is read as Markdown. The second value
/// says whether that choice had to be made (the document opens with a `---` block).
fn parse(text: &str) -> (Option<Node>, bool) {
    let Ok(tree) = to_mdast(text, &front_matter::options(text, true)) else {
        return (None, false);
    };
    let Some(block) = front_matter::block(&tree) else {
        return (Some(tree), false);
    };
    if !front_matter::plain_reading_needed(block) {
        return (Some(tree), true);
    }
    let Ok(whole) = to_mdast(text, &front_matter::options(text, false)) else {
        return (Some(tree), true);
    };
    if front_matter::not_front_matter_because(block, &whole).is_some() {
        (Some(whole), true)
    } else {
        (Some(tree), true)
    }
}

// ---------- the document model (`buildDocument`: sections and tables) ----------

// ---------- the rule ----------

fn list_arg(args: &[String], name: &str) -> Option<Vec<String>> {
    let at = args.iter().position(|a| a == name)?;
    let value = args.get(at + 1)?;
    Some(if value.is_empty() {
        Vec::new()
    } else {
        value.split(',').map(str::to_string).collect()
    })
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

pub fn main(args: &[String]) -> Result<(), Fail> {
    let total = Instant::now();
    let Some(root) = args.first().map(|r| join_normal(r, "")) else {
        eprintln!("usage: md-adr <root> [--roots a,b] [--frozen a,b] [--dir adr/**] [--json]");
        std::process::exit(2);
    };
    // The defaults are the gate's (`scripts/check-corpus.mjs`).
    let roots = list_arg(args, "--roots")
        .unwrap_or_else(|| vec!["work/**".into(), "adr/**".into(), "docs/**".into()]);
    let frozen = list_arg(args, "--frozen").unwrap_or_else(|| {
        [
            "**/completed/**",
            "**/wont-do/**",
            "**/fixed/**",
            "**/archived/**",
            "work/spikes/**",
        ]
        .map(String::from)
        .to_vec()
    });
    let dir = list_arg(args, "--dir")
        .and_then(|v| v.into_iter().next())
        .unwrap_or_else(|| "adr/**".into());
    let as_json = args.iter().any(|a| a == "--json");
    let roots: Vec<Glob> = roots
        .iter()
        .map(|g| Glob::new(g))
        .collect::<Result<_, _>>()?;
    let frozen: Vec<Glob> = frozen
        .iter()
        .map(|g| Glob::new(g))
        .collect::<Result<_, _>>()?;
    let dir_glob = Glob::new(&dir)?;
    let patterns = Patterns::new();

    let t = Instant::now();
    let mut paths = Vec::new();
    walk(Path::new(&root), "", &mut paths);
    let walk_ms = ms(t);
    let file_index: HashSet<&str> = paths.iter().map(String::as_str).collect();

    // The corpus's documents: only their paths are needed, except the ADRs'.
    let documents: Vec<&String> = paths
        .iter()
        .filter(|rel| rel.ends_with(".md") && roots.iter().any(|g| g.is_match(rel)))
        .collect();
    // The rule's selection: `resideInFolder(dir)` and not `haveNameMatching(/^(README|index)\.md$/i)`.
    let selected: Vec<&String> = documents
        .iter()
        .copied()
        .filter(|rel| {
            dir_glob.is_match(rel) && !patterns.index_doc(rel.rsplit('/').next().unwrap_or(rel))
        })
        .collect();
    // The gate's own count for its summary line (`adrDocs` in check-corpus.mjs): live documents
    // under `adr/` whose path does not end in `readme.md`, in any letter case.
    let gate_count = documents
        .iter()
        .filter(|rel| {
            rel.starts_with("adr/")
                && !rel.to_ascii_lowercase().ends_with("readme.md")
                && !frozen.iter().any(|g| g.is_match(rel))
        })
        .count();

    let t = Instant::now();
    let docs: Vec<Doc> = selected
        .par_iter()
        .map(|rel| {
            let text = String::from_utf8_lossy(
                &std::fs::read(format!("{root}/{rel}")).unwrap_or_default(),
            )
            .into_owned();
            let (tree, decided) = parse(&text);
            let (sections, tables) = tree.as_ref().map(build).unwrap_or_default();
            Doc {
                rel: (*rel).clone(),
                file: join_normal(&root, rel),
                text: Some(text),
                sections,
                tables,
                front_matter_decided: decided,
            }
        })
        .collect();
    let read_parse_ms = ms(t);

    let t = Instant::now();
    let Judged {
        by_rule,
        emitter,
        rows,
        ..
    } = judge(&dir, documents.is_empty(), &docs, &file_index, &patterns);
    // The corpus loaded no document: each rule says so, and the merge adds the emitter's finding.
    let findings: Vec<Value> = by_rule.into_iter().flatten().chain(emitter).collect();
    let rule_ms = ms(t);

    let row_count: usize = rows.iter().map(Vec::len).sum();
    let summary = format!(
        "ADRs      {gate_count} enforced · {}",
        if findings.is_empty() {
            "✓ tables + citations resolve"
        } else {
            "✗ invalid"
        }
    );

    let t = Instant::now();
    if as_json {
        let out_docs: Vec<Value> = docs
            .iter()
            .zip(&rows)
            .map(|(doc, rows)| {
                let sections: Vec<Value> =
                    doc.sections.iter().map(|s| json!({ "name": s.name, "depth": s.depth, "line": s.line })).collect();
                let tables: Vec<Value> = doc
                    .tables
                    .iter()
                    .map(|t| json!({ "header": t.header, "rows": t.rows, "rowLines": t.row_lines, "line": t.line, "sectionPath": t.section_path }))
                    .collect();
                let rows: Vec<Value> = rows
                    .iter()
                    .map(|r| {
                        let mut o = Map::new();
                        o.insert("cells".into(), json!(r.cells));
                        o.insert("tier".into(), json!(r.tier));
                        o.insert("mechanism".into(), json!(r.mechanism));
                        o.insert("status".into(), json!(r.status));
                        o.insert("rowIndex".into(), json!(r.row_index));
                        o.insert("line".into(), json!(r.line));
                        o.insert("tableLine".into(), json!(r.table_line));
                        o.insert("citedPaths".into(), json!(r.cited));
                        o.insert("tierDigit".into(), json!(r.tier_digit));
                        Value::Object(o)
                    })
                    .collect();
                json!({
                    "relPath": doc.rel, "file": doc.file, "frontMatterDecided": doc.front_matter_decided,
                    "sections": sections, "tables": tables, "rows": rows,
                })
            })
            .collect();
        let out = std::io::stdout();
        serde_json::to_writer(
            std::io::BufWriter::new(out.lock()),
            &crate::sorted(json!({
                "files": paths, "documents": documents, "examined": docs.len(), "gateCount": gate_count,
                "summary": summary, "adrs": out_docs, "findings": findings,
            })),
        )
        .context("stdout")?;
    } else {
        println!("{summary}");
        for f in &findings {
            println!(
                "  {} [{}] {}:{} {}",
                f["ruleId"].as_str().unwrap_or(""),
                f["element"].as_str().unwrap_or(""),
                f["file"].as_str().unwrap_or(""),
                f["line"],
                f["message"].as_str().unwrap_or("")
            );
        }
    }
    let print_ms = ms(t);
    eprintln!(
        "md-adr: {} corpus documents, {} ADRs examined, {} rows, {} findings | walk {:.1} ms ({} files), read+parse {:.1}, rule {:.1}, print {:.1}, total {:.1} ms",
        documents.len(),
        docs.len(),
        row_count,
        findings.len(),
        walk_ms,
        paths.len(),
        read_parse_ms,
        rule_ms,
        print_ms,
        ms(total)
    );
    Ok(())
}
