//! The pointer rule of eess-md, with no JavaScript: walk the repository, read the Markdown
//! documents, extract every `path.ext:line[-end]` pointer (`extractPointers`), and judge each one
//! (`pointerResolves`). Prints JSON for the differential, or a summary.
use super::*;
use eess_kernel::fail::{Context, Fail};
use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use markdown::to_mdast;

use crate::front_matter;
use crate::glob::Glob;
use crate::mention::{code_frame, walk};
use rayon::prelude::*;
use serde_json::{Value, json};

// ---------- the walk (kernel `walkFiles`) ----------

// ---------- globs (the subset of picomatch the gate uses) ----------

// ---------- extraction (`extractPointers`) ----------

struct Parsed {
    ranges: Vec<(usize, usize)>,
    /// The document opens with a `---` block, and its two readings (front matter, or Markdown) set
    /// different lines aside as code, so `parseFresh`'s choice between them had to be made here.
    front_matter_decided: bool,
}

/// `parseFresh`, as far as the code blocks go. A line-1 `---` block is front matter only if it is a
/// YAML mapping holding nothing a Markdown reader checks; otherwise the document is read as Markdown.
/// The choice is made only when the two readings differ in their code blocks.
fn parse(text: &str) -> Parsed {
    let mut ranges = Vec::new();
    let mut decided = false;
    if let Ok(tree) = to_mdast(text, &front_matter::options(text, true)) {
        code_ranges(&tree, &mut ranges);
        if let Some(block) = front_matter::block(&tree) {
            let mut other = Vec::new();
            if let Ok(whole) = to_mdast(text, &front_matter::options(text, false)) {
                code_ranges(&whole, &mut other);
                if other != ranges {
                    decided = true;
                    let as_markdown = front_matter::plain_reading_needed(block)
                        && front_matter::not_front_matter_because(block, &whole).is_some();
                    if as_markdown {
                        ranges = other;
                    }
                }
            }
        }
    }
    Parsed {
        ranges,
        front_matter_decided: decided,
    }
}

// ---------- judging (`pointerResolves`, `citedPaths`, `pathSuffixIndex`) ----------

// ---------- the program ----------

struct Doc {
    rel: String,
    frozen: bool,
    text: String,
    pointers: Vec<Pointer>,
    undecided: bool,
}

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
    let Some(root) = args.first().map(|r| r.trim_end_matches('/').to_string()) else {
        eprintln!(
            "usage: md-pointers <root> [--roots a,b] [--frozen a,b] [--external r1,r2] [--paths exact] [--json] [--judge-frozen]"
        );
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
    let external = list_arg(args, "--external").unwrap_or_default();
    let exact = list_arg(args, "--paths").is_some_and(|v| v == ["exact"]);
    let as_json = args.iter().any(|a| a == "--json");
    let eager = args.iter().any(|a| a == "--parse-all");
    let judge_frozen = args.iter().any(|a| a == "--judge-frozen");
    let roots: Vec<Glob> = roots
        .iter()
        .map(|g| Glob::new(g))
        .collect::<Result<_, _>>()?;
    let frozen: Vec<Glob> = frozen
        .iter()
        .map(|g| Glob::new(g))
        .collect::<Result<_, _>>()?;

    let t = Instant::now();
    let mut paths = Vec::new();
    walk(Path::new(&root), "", &mut paths);
    let walk_ms = ms(t);

    let pattern = format!(r"([A-Za-z0-9_./\[\]-]+\.(?:{CODE_EXT})):(\d+)(?:-(\d+))?");
    #[expect(
        clippy::expect_used,
        reason = "built from the constant CODE_EXT: it compiles"
    )]
    let re = regress::Regex::new(&pattern).expect("pointer pattern");

    let t = Instant::now();
    let selected: Vec<&String> = paths
        .iter()
        .filter(|rel| rel.ends_with(".md") && roots.iter().any(|g| g.is_match(rel)))
        .collect();
    let texts: Vec<String> = selected
        .par_iter()
        .map(|rel| {
            String::from_utf8_lossy(&std::fs::read(format!("{root}/{rel}")).unwrap_or_default())
                .into_owned()
        })
        .collect();
    let read_ms = ms(t);

    let t = Instant::now();
    // The tree is read only for its code blocks, which matter only where some line holds a pointer.
    let parsed: Vec<Parsed> = texts
        .par_iter()
        .map(|text| {
            if eager
                || text
                    .split('\n')
                    .any(|l| may_hold_pointer(l.as_bytes()) && re.find(l).is_some())
            {
                parse(text)
            } else {
                Parsed {
                    ranges: Vec::new(),
                    front_matter_decided: false,
                }
            }
        })
        .collect();
    let parse_ms = ms(t);

    let t = Instant::now();
    let pointer_lists: Vec<Vec<Pointer>> = texts
        .par_iter()
        .zip(parsed.par_iter())
        .map(|(text, p)| extract(text, &p.ranges, &re))
        .collect();
    let extract_ms = ms(t);

    let docs: Vec<Doc> = selected
        .iter()
        .zip(texts)
        .zip(parsed)
        .zip(pointer_lists)
        .map(|(((rel, text), parsed), pointers)| Doc {
            rel: (*rel).clone(),
            frozen: frozen.iter().any(|g| g.is_match(rel)),
            text,
            pointers,
            undecided: parsed.front_matter_decided,
        })
        .collect();

    let t = Instant::now();
    let present: Vec<&str> = external
        .iter()
        .map(String::as_str)
        .filter(|r| std::fs::metadata(r).is_ok_and(|m| m.is_dir()))
        .collect();
    let judge = Judge {
        root: &root,
        index: SuffixIndex::new(&paths),
        exact,
        external: &external,
        present,
        lines: std::sync::Mutex::new(HashMap::new()),
        read: None,
    };
    let verdicts: Vec<Vec<Option<Finding>>> = docs
        .iter()
        .map(|doc| {
            if doc.frozen && !judge_frozen {
                return Vec::new();
            }
            let file = format!("{root}/{}", doc.rel);
            doc.pointers.iter().map(|p| judge.judge(p, &file)).collect()
        })
        .collect();
    let judge_ms = ms(t);

    let live_pointers: usize = docs
        .iter()
        .filter(|d| !d.frozen)
        .map(|d| d.pointers.len())
        .sum();
    let all_pointers: usize = docs.iter().map(|d| d.pointers.len()).sum();
    let findings: usize = verdicts.iter().flatten().filter(|v| v.is_some()).count();

    let t = Instant::now();
    if as_json {
        let documents: Vec<Value> = docs
            .iter()
            .zip(&verdicts)
            .map(|(doc, verdicts)| {
                let file = format!("{root}/{}", doc.rel);
                let pointers: Vec<Value> = doc
                    .pointers
                    .iter()
                    .map(|p| {
                        json!({
                            "path": p.path, "startLine": number(p.start_line), "endLine": number(p.end_line), "raw": p.raw,
                            "line": p.line, "pathStart": p.path_start, "pathEnd": p.path_end,
                        })
                    })
                    .collect();
                let verdicts: Vec<Value> = doc
                    .pointers
                    .iter()
                    .zip(verdicts)
                    .map(|(p, v)| match v {
                        None => Value::Null,
                        Some(f) => json!({
                            "element": format!("{} → {}", doc.rel, p.raw),
                            "file": file,
                            "line": p.line,
                            "message": f.message,
                            "fix": f.fix,
                            "codeFrame": code_frame(&doc.text, p.line),
                        }),
                    })
                    .collect();
                json!({
                    "relPath": doc.rel, "frozen": doc.frozen, "judged": !doc.frozen || judge_frozen,
                    "frontMatterDecided": doc.undecided, "pointers": pointers, "verdicts": verdicts,
                })
            })
            .collect();
        let out = std::io::stdout();
        serde_json::to_writer(
            std::io::BufWriter::new(out.lock()),
            &crate::sorted(json!({ "files": paths, "documents": documents })),
        )
        .context("stdout")?;
    } else {
        for (doc, verdicts) in docs.iter().zip(&verdicts) {
            for (p, v) in doc.pointers.iter().zip(verdicts) {
                if let Some(f) = v {
                    println!("{}:{}: {}", doc.rel, p.line, f.message);
                }
            }
        }
    }
    let print_ms = ms(t);
    eprintln!(
        "md-pointers: {} documents ({} live), {} pointers ({} live), {} judged findings | walk {:.1} ms ({} files), read {:.1}, parse {:.1}, extract {:.1}, judge {:.1}, print {:.1}, total {:.1} ms",
        docs.len(),
        docs.iter().filter(|d| !d.frozen).count(),
        all_pointers,
        live_pointers,
        findings,
        walk_ms,
        paths.len(),
        read_ms,
        parse_ms,
        extract_ms,
        judge_ms,
        print_ms,
        ms(total)
    );
    Ok(())
}
