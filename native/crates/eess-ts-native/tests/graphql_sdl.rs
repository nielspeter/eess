//! The GraphQL schema corpus (`native/conformance/cases/graphql-sdl/corpus.json`, recorded by
//! `proto/conformance/record/graphql-sdl.mjs` from `graphql`'s `buildSchema`), replayed against the
//! native reader (`eess_ts_native::graphql::sdl::read`).
//!
//!   cargo test -p eess-ts-native --test graphql_sdl -- --nocapture
//!
//! A text the reader reads must give exactly the types graphql built; a text graphql rejects must be
//! declined (reading it would answer where eess-ts throws). A text graphql builds and the reader
//! declines is counted, not failed: the reader reads a subset.
#![expect(
    clippy::expect_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on a corpus they cannot read"
)]

use eess_ts_native::graphql::sdl;
use serde_json::{Value, json};

fn corpus() -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/graphql-sdl/corpus.json");
    let text = std::fs::read_to_string(&path).expect("the corpus reads");
    serde_json::from_str(&text).expect("the corpus is JSON")
}

/// A mutant's text: its seed with one character taken out, or a token put in at a blank.
fn text_of(entry: &Value, seeds: &[Value]) -> String {
    if let Some(sdl) = entry["sdl"].as_str() {
        return sdl.to_string();
    }
    let seed: Vec<char> = seeds[entry["seed"].as_u64().expect("a seed index") as usize]
        .as_str()
        .expect("a seed text")
        .chars()
        .collect();
    if let Some(at) = entry["del"].as_u64() {
        let at = at as usize;
        return seed[..at].iter().chain(&seed[at + 1..]).collect();
    }
    let at = entry["at"].as_u64().expect("an insertion point") as usize;
    let put = entry["put"].as_str().expect("a token");
    let mut out: String = seed[..at].iter().collect();
    out.push(' ');
    out.push_str(put);
    out.extend(&seed[at..]);
    out
}

fn as_recorded(types: &[sdl::TypeDef]) -> Value {
    Value::Array(
        types
            .iter()
            .map(|t| {
                json!([
                    t.name,
                    t.fields
                        .iter()
                        .map(|f| json!([f.name, f.ty, f.args]))
                        .collect::<Vec<_>>()
                ])
            })
            .collect(),
    )
}

#[test]
fn the_reader_answers_as_build_schema_or_declines() {
    let started = std::time::Instant::now();
    let doc = corpus();
    let seeds = doc["seeds"].as_array().expect("the seeds");
    let texts = doc["texts"].as_array().expect("the texts");
    let (mut identical, mut declined_built, mut declined_threw) = (0, 0, 0);
    let mut failures: Vec<String> = Vec::new();
    for entry in texts {
        let text = text_of(entry, seeds);
        match (sdl::read(&text), entry.get("types")) {
            (Ok(types), Some(recorded)) => {
                if as_recorded(&types) == *recorded {
                    identical += 1;
                } else {
                    failures.push(format!(
                        "{text:?}: read {} where graphql built {recorded}",
                        as_recorded(&types)
                    ));
                }
            }
            (Ok(_), None) => failures.push(format!(
                "{text:?}: read where graphql throws ({})",
                entry["threw"]
            )),
            (Err(_), Some(_)) => declined_built += 1,
            (Err(_), None) => declined_threw += 1,
        }
    }
    println!(
        "graphql_sdl: {} texts: {identical} read identically, {declined_built} built by graphql and declined, {declined_threw} rejected by graphql and declined, {} wrong; {:.2} s",
        texts.len(),
        failures.len(),
        started.elapsed().as_secs_f64()
    );
    assert!(
        failures.is_empty(),
        "{} text(s) read differently from graphql:\n{}",
        failures.len(),
        failures
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
