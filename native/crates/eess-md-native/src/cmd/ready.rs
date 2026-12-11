//! Parse Markdown files (paths on stdin) with GFM and front matter, in parallel.
//! `time` prints how long parsing took; `json` prints every tree as mdast JSON.
use std::io::{self, Read, Write};
use std::time::Instant;

use eess_kernel::fail::{Context, Fail};
use markdown::{ParseOptions, to_mdast};
use rayon::prelude::*;

use crate::handoff::{adapt, mentions};
use crate::prose;

use crate::sorted;

/// The front-matter reading eess-md asks its parser for (see `front_matter::options`).
fn options(text: &str) -> ParseOptions {
    crate::front_matter::options(text, true)
}

/// A pattern of the command line, compiled on one thread: `main` compiled it first, and stopped
/// with the reason if it did not compile.
fn compiled(source: &str, flags: &str) -> mentions::Pattern {
    #[expect(
        clippy::expect_used,
        reason = "main compiled this same pattern before the parallel stage; Pattern::new is deterministic"
    )]
    mentions::Pattern::new(source, flags).expect("compiled before")
}

/// `both`: each document twice, with front matter read and without, as eess-md may ask for either.
fn both(texts: &[String]) -> Result<(), Fail> {
    // Each document twice: with front matter read, and without, as eess-md may ask for either.
    let plain = ParseOptions::gfm;
    let trees: Vec<serde_json::Value> = texts
        .par_iter()
        .map(|t| {
            let one = |options: ParseOptions| match to_mdast(t, &options) {
                Ok(node) => sorted(crate::node_json(&node)),
                Err(message) => serde_json::json!({ "error": message.to_string() }),
            };
            serde_json::json!([one(options(t)), one(plain())])
        })
        .collect();
    let out = io::stdout();
    let mut out = io::BufWriter::new(out.lock());
    serde_json::to_writer(&mut out, &trees).context("stdout")?;
    out.flush().context("flush")?;
    Ok(())
}

/// `ready`: every tree already in the shape eess-md's parser gives, each as its own JSON text, and
/// after it the mentions of each pattern file named on the command line.
fn ready(texts: &[String], args: &[String]) -> Result<(), Fail> {
    // Every tree already in the shape eess-md's parser gives, each as its own JSON text,
    // and after it the mentions of each pattern file named on the command line: a header
    // line of byte lengths, then the texts end to end. The reader parses only what it is
    // asked for.
    let specs: Vec<(String, String)> = args
        .iter()
        .map(|file| {
            let spec: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(file).context("pattern file")?)
                    .context("pattern json")?;
            Ok((
                spec["source"].as_str().context("source")?.to_string(),
                spec["flags"].as_str().unwrap_or("").to_string(),
            ))
        })
        .collect::<Result<_, Fail>>()?;
    for (source, flags) in &specs {
        mentions::Pattern::new(source, flags)?;
    }
    let parts: Vec<Vec<Vec<u8>>> = texts
        .par_iter()
        .map_init(
            || {
                specs
                    .iter()
                    .map(|(source, flags)| compiled(source, flags))
                    .collect::<Vec<_>>()
            },
            |patterns, t| match to_mdast(t, &options(t)) {
                Ok(node) => {
                    let mut value = crate::node_json(&node);
                    adapt::adapt(&mut value, t);
                    value.sort_all_objects();
                    // A document that opens with front matter may be read again without it,
                    // so that reading is sent too. No other document is.
                    let opens_with_yaml = value
                        .pointer("/children/0/type")
                        .and_then(serde_json::Value::as_str)
                        == Some("yaml");
                    let plain = if opens_with_yaml || std::env::var_os("MD_PLAIN_ALL").is_some() {
                        to_mdast(t, &ParseOptions::gfm()).ok().map(|node| {
                            let mut whole = crate::node_json(&node);
                            adapt::adapt(&mut whole, t);
                            eess_kernel::fail::value_bytes(&sorted(whole))
                        })
                    } else {
                        None
                    };
                    let mut out = vec![
                        eess_kernel::fail::value_bytes(&value),
                        eess_kernel::fail::value_bytes(&prose::facts_json(&value, t)),
                        plain.unwrap_or_default(),
                    ];
                    out.extend(patterns.iter().map(|p| {
                        eess_kernel::fail::value_bytes(&sorted(mentions::find(&value, t, p)))
                    }));
                    out
                }
                Err(_) => vec![Vec::new(); 3 + patterns.len()],
            },
        )
        .collect();
    let out = io::stdout();
    let mut out = io::BufWriter::with_capacity(1 << 20, out.lock());
    let lengths: Vec<Vec<usize>> = parts
        .iter()
        .map(|p| p.iter().map(Vec::len).collect())
        .collect();
    serde_json::to_writer(&mut out, &lengths).context("stdout")?;
    out.write_all(b"\n").context("stdout")?;
    for part in parts.iter().flatten() {
        out.write_all(part).context("stdout")?;
    }
    out.flush().context("flush")?;
    Ok(())
}

/// `mentions`: every match of one pattern in every document's running text.
fn mentions_mode(texts: &[String], args: &[String]) -> Result<(), Fail> {
    // Every match of one pattern in every document's running text. The pattern is a JSON
    // file: { "source": "...", "flags": "gi" }.
    let spec: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(args.first().context("pattern file")?).context("pattern file")?,
    )
    .context("pattern json")?;
    let (source, flags) = (
        spec["source"].as_str().context("source")?.to_string(),
        spec["flags"].as_str().unwrap_or("").to_string(),
    );
    mentions::Pattern::new(&source, &flags)?;
    let started = Instant::now();
    let found: Vec<serde_json::Value> = texts
        .par_iter()
        .map_init(
            || compiled(&source, &flags),
            |pattern, t| match to_mdast(t, &options(t)) {
                Ok(node) => {
                    let mut value = crate::node_json(&node);
                    adapt::adapt(&mut value, t);
                    sorted(mentions::find(&value, t, pattern))
                }
                Err(message) => serde_json::json!({ "error": message.to_string() }),
            },
        )
        .collect();
    eprintln!(
        "mentions: {} documents in {:.0} ms",
        found.len(),
        started.elapsed().as_secs_f64() * 1e3
    );
    let out = io::stdout();
    let mut out = io::BufWriter::new(out.lock());
    serde_json::to_writer(&mut out, &found).context("stdout")?;
    out.flush().context("flush")?;
    Ok(())
}

/// `json` and `adapted`: each tree as the parser gives it, or adapted.
fn json(texts: &[String], adapted: bool) -> Result<(), Fail> {
    let trees: Vec<serde_json::Value> = texts
        .par_iter()
        .map(|t| match to_mdast(t, &options(t)) {
            Ok(node) => {
                let mut value = crate::node_json(&node);
                if adapted {
                    adapt::adapt(&mut value, t);
                }
                sorted(value)
            }
            Err(message) => serde_json::json!({ "error": message.to_string() }),
        })
        .collect();
    let out = io::stdout();
    let mut out = io::BufWriter::new(out.lock());
    serde_json::to_writer(&mut out, &trees).context("stdout")?;
    out.flush().context("flush")?;
    Ok(())
}

/// `time`: how long the parser takes over the documents, on one thread and on all.
fn time(texts: &[String]) -> Result<(), Fail> {
    let started = Instant::now();
    let failed = texts
        .iter()
        .filter(|t| to_mdast(t, &options(t)).is_err())
        .count();
    let single = started.elapsed();
    let started = Instant::now();
    let _: Vec<bool> = texts
        .par_iter()
        .map(|t| to_mdast(t, &options(t)).is_ok())
        .collect();
    let parallel = started.elapsed();
    let chars: usize = texts.iter().map(|t| t.chars().count()).sum();
    println!(
        "{} documents, {:.1} M characters, {} failed: one thread {:.0} ms, all threads {:.0} ms",
        texts.len(),
        chars as f64 / 1e6,
        failed,
        single.as_secs_f64() * 1e3,
        parallel.as_secs_f64() * 1e3
    );
    Ok(())
}

/// `mode` is the subcommand (`ready`, `time`, `json`, `adapted`, `both`, `mentions`); `args` is what followed it.
pub fn main(mode: &str, args: &[String]) -> Result<(), Fail> {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).context("stdin")?;
    let paths: Vec<&str> = input.lines().filter(|l| !l.is_empty()).collect();
    let texts: Vec<String> = paths
        .iter()
        .map(|p| std::fs::read_to_string(p).unwrap_or_default())
        .collect();
    match mode {
        "both" => both(&texts),
        "ready" => ready(&texts, args),
        "mentions" => mentions_mode(&texts, args),
        "json" | "adapted" => json(&texts, mode == "adapted"),
        _ => time(&texts),
    }
}
