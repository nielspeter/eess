//! The Markdown parse's speed, single-threaded, by phase (finding 1500): `to_mdast` alone; the tree as
//! JSON (`node_json`); the adapter (`adapt`); `parse_full` (the tree eess-md gets: both readings when
//! front matter needs the plain one, the JSON tree, the adapter); and `model::build` after it.
//!
//!   parse-speed <file list> [runs] [phase]
//!
//! The file list holds one path per line (as `proto/md-api/compare-trees.mjs` reads it). Every run
//! reads every document once per phase; the first run is a warm-up and is not counted. With `phase`
//! (`mdast`, `full`, `model`), only that phase runs, so a sampling profiler sees it alone.
use std::error::Error;
use std::fs;
use std::time::{Duration, Instant};

use eess_md_native::{adapt, front_matter, model, node_json, parse};

// The allocator `eess-md-native` (the binary) runs with.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// This thread's time on a CPU, from `/proc/thread-self/schedstat` (nanoseconds), where it can be read.
fn cpu() -> Option<Duration> {
    let text = fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    let ns = text.split_whitespace().next()?.parse::<u64>().ok()?;
    Some(Duration::from_nanos(ns))
}

struct Clock {
    wall: Instant,
    cpu: Option<Duration>,
}

impl Clock {
    fn start() -> Self {
        Self {
            wall: Instant::now(),
            cpu: cpu(),
        }
    }
    /// Wall and CPU seconds since the start.
    fn stop(&self) -> (f64, f64) {
        let wall = self.wall.elapsed().as_secs_f64();
        let cpu = match (self.cpu, cpu()) {
            (Some(a), Some(b)) => (b - a).as_secs_f64(),
            _ => f64::NAN,
        };
        (wall, cpu)
    }
}

fn summary(label: &str, bytes: usize, runs: &[(f64, f64)]) {
    let mb = bytes as f64 / 1e6;
    let mut rates: Vec<f64> = runs.iter().map(|(_, cpu)| mb / cpu).collect();
    rates.sort_by(f64::total_cmp);
    let mut walls: Vec<f64> = runs.iter().map(|(wall, _)| mb / wall).collect();
    walls.sort_by(f64::total_cmp);
    let median = |v: &[f64]| v.get(v.len() / 2).copied().unwrap_or(f64::NAN);
    println!(
        "{label:<28} MB/s on CPU min {:6.2} median {:6.2} max {:6.2} | wall median {:6.2} | {} runs",
        rates.first().copied().unwrap_or(f64::NAN),
        median(&rates),
        rates.last().copied().unwrap_or(f64::NAN),
        median(&walls),
        runs.len()
    );
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let list = args
        .next()
        .ok_or("usage: parse-speed <file list> [runs] [phase]")?;
    let runs: usize = args.next().map_or(Ok(5), |n| n.parse())?;
    let only = args.next();
    let texts: Vec<String> = fs::read_to_string(&list)?
        .lines()
        .filter_map(|path| fs::read_to_string(path).ok())
        .collect();
    let bytes: usize = texts.iter().map(String::len).sum();
    println!(
        "{} documents, {} bytes ({:.2} MB), {} counted runs",
        texts.len(),
        bytes,
        bytes as f64 / 1e6,
        runs
    );
    let wants = |phase: &str| only.as_deref().is_none_or(|o| o == phase);
    let mut checksum = 0usize;

    if wants("mdast") {
        let mut times = Vec::new();
        for run in 0..=runs {
            let clock = Clock::start();
            for text in &texts {
                let options = front_matter::options(text, true);
                if let Ok(node) = markdown::to_mdast(text, &options) {
                    checksum += node.children().map_or(0, Vec::len);
                }
            }
            if run > 0 {
                times.push(clock.stop());
            }
        }
        summary("(b) to_mdast", bytes, &times);
    }

    if wants("phases") {
        // One pass, each phase timed on its own, document by document.
        let mut totals = [0f64; 4];
        for run in 0..=runs {
            let mut these = [0f64; 4];
            for text in &texts {
                let options = front_matter::options(text, true);
                let clock = Instant::now();
                let node = markdown::to_mdast(text, &options);
                let t1 = Instant::now();
                let Ok(node) = node else { continue };
                let mut value = node_json(&node);
                let t2 = Instant::now();
                adapt::adapt(&mut value, text);
                let t3 = Instant::now();
                let document = model::build_of(&value, text);
                let t4 = Instant::now();
                checksum += document.sections.len();
                for (k, (a, b)) in [(clock, t1), (t1, t2), (t2, t3), (t3, t4)]
                    .into_iter()
                    .enumerate()
                {
                    these[k] += (b - a).as_secs_f64();
                }
            }
            if run > 0 {
                for k in 0..4 {
                    totals[k] += these[k];
                }
            }
        }
        let all: f64 = totals.iter().sum();
        for (k, name) in ["to_mdast", "node_json", "adapt", "model::build"]
            .iter()
            .enumerate()
        {
            println!(
                "  phase {name:<14} {:7.1} ms a run  {:5.1}%",
                totals[k] * 1e3 / runs as f64,
                totals[k] * 100.0 / all
            );
        }
    }

    if wants("full") {
        let mut times = Vec::new();
        for run in 0..=runs {
            let clock = Clock::start();
            for text in &texts {
                let parsed = parse::parse_full(text);
                checksum += usize::from(parsed.not_read.is_some());
            }
            if run > 0 {
                times.push(clock.stop());
            }
        }
        summary("(c) parse_full (adapted)", bytes, &times);
    }

    if wants("model") {
        let mut times = Vec::new();
        for run in 0..=runs {
            let clock = Clock::start();
            for text in &texts {
                let parsed = parse::parse_full(text);
                let document = model::build_of(&parsed.root, text);
                checksum += document.sections.len();
            }
            if run > 0 {
                times.push(clock.stop());
            }
        }
        summary("(d) parse_full + model", bytes, &times);
    }
    println!("checksum {checksum}");
    Ok(())
}
