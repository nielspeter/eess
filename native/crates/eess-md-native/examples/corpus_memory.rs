//! Where a held corpus's bytes are (finding 4278), in RSS on the system allocator (the host
//! libraries' allocator): `/proc/self/status`'s `VmRSS` and `VmHWM`, the peak reset between steps
//! through `/proc/self/clear_refs`.
//!
//!   corpus_memory replay <recorded requests.jsonl> <payload out>
//!     the seam's requests of a recorded run (one JSON object per line, the request as `req`),
//!     through one `Link`, trimmed after each as the seam trims; a line per request that holds
//!     or frees memory (`UPTO=n`: the requests before line n only; `STEP_MB=n`: a line for each
//!     request that moved the RSS by more than n MB, 20 by default)
//!   corpus_memory parts <documents request> <corpus request> <part>
//!     one structure built for every document of the corpus and held, on one thread: its RSS
//!   corpus_memory link <documents request> <corpus request>
//!     `documents` kept, `corpus` taken, then the per-document structures the rules build lazily
use std::time::Instant;

use eess_md_native::cmd::serve::Link;
use serde_json::Value;

fn status(key: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with(key))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|n| n.parse::<u64>().ok())
        })
        .map_or(0, |kb| kb / 1024)
}

fn rss() -> u64 {
    status("VmRSS:")
}

fn hwm() -> u64 {
    status("VmHWM:")
}

/// Resets `VmHWM` to the current RSS.
fn reset_peak() {
    let _ = std::fs::write("/proc/self/clear_refs", "5");
}

/// With `MARKS` set, a marker the heap's trace shows: one allocation of 1 GiB and `16 * n` bytes,
/// asked and given back at once (never touched, so no page of it is resident). Run under glibc's
/// `libmemusage.so` (`MEMUSAGE_OUTPUT`), the trace's heap just before the marker is the heap live
/// at that point, to the byte, and `n` says which point it is (finding 5180).
fn mark(n: usize) {
    if std::env::var_os("MARKS").is_some() {
        let v: Vec<u8> = Vec::with_capacity((1 << 30) + 16 * n);
        drop(std::hint::black_box(v));
    }
}

fn read_json(path: &str) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

fn line(step: &str, started: Instant, before: u64) {
    let now = rss();
    println!(
        "{step:<40} {:>7.0} ms  rss {now:>6} MB ({:+6} MB)  peak {:>6} MB",
        started.elapsed().as_secs_f64() * 1e3,
        now as i64 - before as i64,
        hwm()
    );
}

fn replay(path: &str, out: &str) {
    use std::io::BufRead;
    // Read a line at a time: the recording is larger than what it measures.
    let Ok(file) = std::fs::File::open(path) else {
        return;
    };
    let mut link = Link::new(eess_kernel::Invocation::default());
    let mut peak = 0;
    // A recording's tickets are the recorded process's: a load that fails here (a test's fixture
    // folder, gone since) takes no number, so each recorded ticket is mapped to the one given here.
    let mut tickets: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
    // The corpora handed over and not dropped yet.
    let mut ids: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    // `UPTO=n`: the requests before line n only (a recording ends with the host's releases).
    let upto: usize = std::env::var("UPTO")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(usize::MAX);
    // `STEP_MB=n`: a line for each request that moved the RSS by more than n MB (default 20).
    let step: u64 = std::env::var("STEP_MB")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(20);
    for (i, row) in std::io::BufReader::new(file).lines().enumerate() {
        if i >= upto {
            break;
        }
        let Ok(row) = row else {
            continue;
        };
        let Ok(row) = serde_json::from_str::<Value>(&row) else {
            continue;
        };
        let Some(req) = row["req"].as_str().filter(|r| !r.is_empty()) else {
            continue;
        };
        let Ok(mut req) = serde_json::from_str::<Value>(req) else {
            continue;
        };
        if req.get("out").is_some() {
            req["out"] = Value::String(out.to_string());
        }
        if let Some(t) = req["ticket"].as_u64() {
            req["ticket"] = Value::from(tickets.get(&t).copied().unwrap_or(u64::MAX));
        }
        mark(i);
        let before = rss();
        reset_peak();
        let started = Instant::now();
        // As the seam answers: a read is written as its parts are read.
        let text = link.answer_text_with(&req, None);
        let answer: Value = if req["op"] == "read" {
            Value::Null
        } else {
            serde_json::from_str(&text).unwrap_or(Value::Null)
        };
        drop(text);
        let _ = link.take_stderr();
        link.trim(64 << 20);
        let op = req["op"].as_str().unwrap_or("?");
        if let Some(id) = req["id"].as_str() {
            match op {
                "corpus" if answer["ok"] == true => {
                    ids.insert(id.to_string());
                }
                "drop" => {
                    ids.remove(id);
                }
                _ => {}
            }
        }
        if op == "load"
            && let (Some(given), Some(recorded)) =
                (answer["ticket"].as_u64(), recorded_ticket(&row))
        {
            tickets.insert(recorded, given);
            if std::env::var("HELD").is_ok() {
                println!("{i:>5} load held {} rss {} MB", answer["held"], rss());
            }
        }
        let size = match op {
            "documents" => format!("{} docs", answer["docs"].as_array().map_or(0, Vec::len)),
            "corpus" => format!(
                "{} docs {}",
                req["documents"].as_array().map_or(0, Vec::len),
                answer
            ),
            _ => String::new(),
        };
        peak = peak.max(hwm());
        let now = rss();
        if matches!(op, "documents" | "corpus") && size != "0 docs"
            || now.abs_diff(before) > step
            || hwm() > before + 50
        {
            print!("{i:>5} {op:<10} {size:<30}");
            line("", started, before);
        }
    }
    println!("replay done: rss {} MB, peak over the run {peak} MB", rss());
    // What is left, part by part (with a trimming allocator, the RSS each part's drop gives back).
    let settle = || std::thread::sleep(std::time::Duration::from_millis(300));
    println!(
        "left: parses weigh {} MB; rss {} MB",
        eess_md_native::weight::held() >> 20,
        rss()
    );
    for (k, id) in ids.iter().enumerate() {
        let docs = link.held(id).map_or(0, |h| h.md.docs.len());
        mark(1_000_000 + k);
        println!("mark {} before dropping {id}", 1_000_000 + k);
        let before = rss();
        link.answer(&serde_json::json!({ "op": "drop", "id": id }));
        settle();
        println!(
            "  {id}: {docs} documents, {} MB",
            before as i64 - rss() as i64
        );
    }
    settle();
    println!(
        "every held corpus dropped ({}): parses weigh {} MB; rss {} MB",
        ids.len(),
        eess_md_native::weight::held() >> 20,
        rss()
    );
    mark(1_100_000);
    println!("mark 1100000 before dropping the link");
    drop(link);
    settle();
    println!(
        "the link dropped (its kept parses): parses weigh {} MB; rss {} MB",
        eess_md_native::weight::held() >> 20,
        rss()
    );
    let mut given: Vec<(u64, u64)> = tickets.into_iter().collect();
    given.sort_unstable();
    for (k, (recorded, given)) in given.into_iter().enumerate() {
        mark(1_200_000 + k);
        println!("mark {} before releasing ticket {recorded}", 1_200_000 + k);
        eess_md_native::cmd::loaded::release(&serde_json::json!({ "ticket": given }));
    }
    mark(1_300_000);
    println!("mark 1300000 at the end");
    settle();
    println!(
        "every ticket released: parses weigh {} MB; rss {} MB",
        eess_md_native::weight::held() >> 20,
        rss()
    );
}

/// The ticket a recorded `load` was answered (the answer is recorded cut at 400 characters; the
/// ticket comes early), its stdout escaped in the judged answer or, framed (finding 4546), as it is.
fn recorded_ticket(row: &Value) -> Option<u64> {
    let ans = row["ans"].as_str()?;
    let at = ["\\\"ticket\\\":", "\"ticket\":"]
        .iter()
        .find_map(|key| ans.find(key).map(|at| at + key.len()))?;
    let digits: String = ans[at..].chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn kept_hashes(link_answer: &Value) -> Vec<String> {
    link_answer["docs"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|d| d[1].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn link_mode(documents: &str, corpus: &str) {
    let documents = read_json(documents);
    let corpus = read_json(corpus);
    let mut link = Link::new(eess_kernel::Invocation::default());
    let base = rss();
    println!("start: rss {base} MB");
    reset_peak();
    let t = Instant::now();
    let answer = link.answer(&documents);
    line(
        &format!("documents ({} docs, kept)", kept_hashes(&answer).len()),
        t,
        base,
    );
    link.trim(64 << 20);
    let before = rss();
    reset_peak();
    let t = Instant::now();
    let answer = link.answer(&corpus);
    line(&format!("corpus (taken): {answer}"), t, before);
    let before = rss();
    reset_peak();
    let t = Instant::now();
    let id = corpus["id"].as_str().unwrap_or("c");
    let n = link.held(id).map_or(0, |h| {
        for i in 0..h.md.docs.len() {
            let _ = h.md.d(i);
        }
        h.md.docs.len()
    });
    line(&format!("the field readers' documents ({n})"), t, before);
    let before = rss();
    reset_peak();
    let t = Instant::now();
    if let Some(h) = link.held(id) {
        for i in 0..h.md.docs.len() {
            let _ = h.md.held(i);
        }
    }
    line("held lines", t, before);
    let before = rss();
    reset_peak();
    let t = Instant::now();
    if let Some(h) = link.held(id) {
        // What a rule reading every document's tree (taskItems, mentions) pays now: each read again.
        use rayon::prelude::*;
        let nodes: usize = (0..h.md.docs.len())
            .into_par_iter()
            .map(|i| {
                use eess_md_native::handoff::tree::MdNode;
                eess_md_native::parse::with_root!(&*h.md.tree(i), |root| root.kids().len())
            })
            .sum();
        println!("({nodes} top-level nodes)");
    }
    line("every tree read again, once", t, before);
    let before = rss();
    reset_peak();
    let t = Instant::now();
    if let Some(h) = link.held(id) {
        let _ = h.ledger_docs().len();
    }
    line("the ledger presets' documents", t, before);
}

fn parts(documents: &str, corpus: &str, part: &str) {
    use eess_md_native::cmd::corpus::{parse_both, parse_once};
    use eess_md_native::links;
    let documents = read_json(documents);
    let corpus = read_json(corpus);
    let root = corpus["root"].as_str().unwrap_or_default().to_string();
    let rels: Vec<String> = corpus["documents"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|d| d[0].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let _ = documents;
    let texts: Vec<String> = rels
        .iter()
        .map(|r| std::fs::read_to_string(format!("{root}/{r}")).unwrap_or_default())
        .collect();
    let bytes: usize = texts.iter().map(String::len).sum();
    let base = rss();
    println!(
        "{} documents, {bytes} bytes of text; rss with the texts {base} MB",
        texts.len()
    );
    reset_peak();
    let t = Instant::now();
    let held: Vec<Box<dyn std::any::Any>> = match part {
        "text" => texts
            .iter()
            .map(|t| Box::new(t.clone()) as Box<dyn std::any::Any>)
            .collect(),
        "mdast" => texts
            .iter()
            .map(|t| Box::new(links::parse_readings(t, false).picked) as Box<dyn std::any::Any>)
            .collect(),
        "readings" => texts
            .iter()
            .map(|t| Box::new(parse_once(t).1) as Box<dyn std::any::Any>)
            .collect(),
        "json" => texts
            .iter()
            .map(|t| Box::new(parse_once(t).0) as Box<dyn std::any::Any>)
            .collect(),
        "parsed" => texts
            .iter()
            .map(|t| Box::new(eess_md_native::link_rule::Parsed::of(t)) as Box<dyn std::any::Any>)
            .collect(),
        "lean" => {
            // The parse a held corpus keeps of each document: text, sections, links and model.
            let parsed: Vec<eess_md_native::link_rule::Parsed> = texts
                .iter()
                .map(|t| eess_md_native::link_rule::Parsed::of(t))
                .collect();
            vec![Box::new(parsed) as Box<dyn std::any::Any>]
        }
        "both" => texts
            .iter()
            .map(|t| Box::new(parse_both(t)) as Box<dyn std::any::Any>)
            .collect(),
        "model" => texts
            .iter()
            .map(|t| {
                let tree = parse_once(t).0;
                Box::new(eess_md_native::parse::with_root!(&tree, |root| {
                    eess_md_native::model::build_of(root, t)
                })) as Box<dyn std::any::Any>
            })
            .collect(),
        "doc" => texts
            .iter()
            .zip(&rels)
            .map(|(t, r)| {
                let readings = parse_once(t).1;
                let doc = links::Doc::new(r.clone(), t.clone(), readings);
                Box::new(doc) as Box<dyn std::any::Any>
            })
            .collect(),
        "links" => texts
            .iter()
            .zip(&rels)
            .map(|(t, r)| {
                let readings = parse_once(t).1;
                let doc = links::Doc::new(r.clone(), t.clone(), readings);
                Box::new(links::links_of(&doc)) as Box<dyn std::any::Any>
            })
            .collect(),
        "d" => texts
            .iter()
            .zip(&rels)
            .map(|(t, r)| {
                let v = parse_once(t).0;
                Box::new(eess_md_native::docs::D::new(&root, r, false, t, v, None))
                    as Box<dyn std::any::Any>
            })
            .collect(),
        "ledger" => texts
            .iter()
            .zip(&rels)
            .map(|(t, r)| {
                Box::new(eess_md_native::ledger::Doc::load(
                    &root,
                    r.clone(),
                    t.clone(),
                )) as Box<dyn std::any::Any>
            })
            .collect(),
        "weigh" => {
            // What each part allocates, by structure (`weight`), in bytes per byte of text.
            use eess_md_native::weight;
            let (mut doc, mut model, mut links, mut facts) = (0, 0, 0, 0);
            for t in &texts {
                let p = eess_md_native::link_rule::Parsed::of(t);
                doc += weight::of_doc(&p.doc);
                model += weight::of_model(&p.model);
                links += weight::of_links(&p.links);
                facts += weight::of_facts(&p.facts, &p.list_items, &p.pointers);
            }
            let b = |n: usize| n as f64 / bytes as f64;
            println!(
                "by structure: text and section index {:.2}, model {:.2}, links {:.2}, facts {:.2}, all {:.2} bytes per byte",
                b(doc),
                b(model),
                b(links),
                b(facts),
                b(doc + model + links + facts)
            );
            Vec::new()
        }
        "payload" => {
            // `documents`' parts as sent: the trees and the model as JSON text.
            let mut link = Link::new(eess_kernel::Invocation::default());
            let a = link.answer(&documents);
            let n = kept_hashes(&a).len();
            println!("(the documents request, {n} docs, through a link)");
            vec![Box::new(link) as Box<dyn std::any::Any>]
        }
        other => {
            println!("no part {other}");
            Vec::new()
        }
    };
    line(&format!("{part} for every document"), t, base);
    let mb = (rss() - base) as f64 * 1048576.0 / bytes as f64;
    println!("{part}: {mb:.1} bytes per byte of text");
    drop(held);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // As the seam judges: in a pool of at most four threads (`eess-seam/src/md.rs`).
    let threads = std::env::var("THREADS")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(4);
    let Ok(pool) = rayon::ThreadPoolBuilder::new().num_threads(threads).build() else {
        return;
    };
    pool.install(|| run(&args));
}

fn run(args: &[String]) {
    match args.get(1).map(String::as_str) {
        Some("replay") if args.len() > 3 => replay(&args[2], &args[3]),
        Some("link") if args.len() > 3 => link_mode(&args[2], &args[3]),
        Some("parts") if args.len() > 4 => parts(&args[2], &args[3], &args[4]),
        _ => println!("usage: corpus_memory replay|link|parts …"),
    }
}
