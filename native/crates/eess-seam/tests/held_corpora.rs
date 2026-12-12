//! A host that loads corpora in one loop and never gives one back (finding 5180): the glue gives a
//! corpus back from a `FinalizationRegistry`, which runs only when Node's event loop turns, so a
//! loop that never yields keeps every corpus it loaded. What each one keeps must then be its own
//! small part, not what the rules read of its documents again: before the fix each held corpus
//! scanned every document for each mention pattern again, kept its proposals' trees for the field
//! readers, and a text corpus held three copies of its texts. Measured by the process's peak
//! resident memory, so this target runs alone in its process. It reads that from `/proc`, so it is
//! Linux's only, as `threads.rs` is (elsewhere its helpers would be unused).
#![cfg(target_os = "linux")]
#![expect(
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]
use eess_seam::Engine;
use serde_json::{Value, json};

/// A request of eess-md over the seam, in the system's temporary folder.
fn request(op: &str, body: Value) -> String {
    let mut r = json!({ "version": "eess-plan/1", "dialect": "eess-md", "op": op,
        "cwd": std::env::temp_dir().to_string_lossy() });
    if let Value::Object(fields) = body {
        for (k, v) in fields {
            r[k] = v;
        }
    }
    r.to_string()
}

/// What eess-md answered (its stdout's JSON line).
fn said(answer: &str) -> Value {
    let answer: Value = serde_json::from_str(answer).unwrap();
    assert_eq!(answer["exit"], 0, "{answer}");
    serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap()
}

/// The process's peak resident memory so far, in MB (`VmHWM`).
fn peak_mb() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let kb: u64 = status
        .lines()
        .find(|l| l.starts_with("VmHWM:"))
        .and_then(|l| l.split_whitespace().nth(1))
        .unwrap()
        .parse()
        .unwrap();
    kb / 1024
}

/// A record full of mentions, with a status field: under `work/proposals/` for every other one.
fn documents() -> Vec<(String, String)> {
    (0..120)
        .map(|i| {
            let lane = if i % 2 == 0 { "proposals" } else { "plans" };
            let mut text = format!("# Record {i}\n\n**Status:** open\n\n## Notes\n\n");
            for j in 0..150 {
                text.push_str(&format!(
                    "- See bug {:04} and plan {:04}, with `run` (`src/f{j}.ts:{i}`).\n",
                    (i * 7 + j) % 10_000,
                    (i * 13 + j) % 10_000
                ));
            }
            (format!("work/{lane}/{i:03}.md"), text)
        })
        .collect()
}

#[test]
fn corpora_loaded_in_one_loop_and_never_given_back_keep_little_each() {
    let engine = Engine::new();
    let shared = documents();
    let judge = |id: &str, chain: Value| {
        let answer = said(&engine.judge(&request(
            "judge",
            json!({ "kind": "rule", "unfiltered": true, "plan": { "chain": chain } }),
        )));
        assert_eq!(answer["judged"], true, "{id}: {answer}");
        (
            answer["findings"].as_array().map_or(0, Vec::len),
            answer["examined"].clone(),
            answer["sourceEmpty"].clone(),
        )
    };
    let mut warm = 0;
    let mut counts = Vec::new();
    for run in 0..40 {
        // Each run's corpus is a new content: the shared records and one of its own, as a host
        // that plants a document before each run loads it.
        let mut texts = shared.clone();
        texts.push((
            format!("work/plans/probe-{run}.md"),
            format!("# Probe {run}\n"),
        ));
        let by_path: serde_json::Map<String, Value> =
            texts.iter().map(|(p, t)| (p.clone(), json!(t))).collect();
        // `corpusFromText(texts, { roots })` as eess-md's host asks it (finding 5302): the engine
        // names the root and chooses the documents (finding 5618).
        let loaded = said(&engine.judge(&request(
            "load",
            json!({ "root": null, "fileIndex": null,
                "options": { "roots": ["**/*.md"] }, "texts": by_path }),
        )));
        assert_eq!(loaded["ok"], true, "{loaded}");
        let id = format!("c{run}");
        let corpus = said(&engine.judge(&request(
            "corpus",
            json!({ "id": id, "ticket": loaded["ticket"] }),
        )));
        assert_eq!(corpus["ok"], true, "{corpus}");
        let mentions = judge(
            &id,
            json!([
                { "name": "mentions", "from": "@nielspeter/eess-md", "args": [{ "corpus": id },
                    { "pattern": { "regex": "\\b(?<kind>bug|plan)s?\\s+(?<n>\\d{4})\\b", "flags": "g" } }] },
                // Every document is scanned, and no mention is in this folder: a small answer.
                { "name": "that", "args": [] },
                { "name": "resideInFolder", "args": ["work/none/**"] },
                { "name": "should", "args": [] },
                { "name": "notExist", "args": [] },
            ]),
        );
        let fields = judge(
            &id,
            json!([
                { "name": "fields", "from": "@nielspeter/eess-md", "args": [{ "corpus": id },
                    { "label": "Status", "forms": ["bold"] }] },
                { "name": "should", "args": [] },
                { "name": "resolveAgainst", "args": [{ "regex": "open", "flags": "" }] },
            ]),
        );
        counts.push((mentions, fields));
        if run == 0 {
            warm = peak_mb();
        }
    }
    // Every run judged the same records alike (the probe holds no mention and no field).
    assert!(counts.iter().all(|c| *c == counts[0]), "{counts:?}");
    // The mentions rule scans every document (its source is not empty) and examines none in the
    // folder; the fields rule examines every record's status.
    assert_eq!(
        counts[0],
        ((0, json!(0), json!(false)), (0, json!(120), json!(false)))
    );
    let grown = peak_mb().saturating_sub(warm);
    eprintln!("held corpora: the peak grew by {grown} MB over 39 corpora, from {warm} MB");
    // Measured: 13 to 14 MB over the 39 corpora after the first (what a held corpus keeps of its
    // own, about 3 KB a document); before the fix, 3,136 MB (80 MB a corpus: its own mention scans,
    // its proposals' trees, and three copies of its texts).
    assert!(
        grown < 100,
        "39 more corpora held grew the peak by {grown} MB (from {warm} MB after the first)"
    );
}
