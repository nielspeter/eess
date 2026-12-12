//! Where the ledger command's time goes, one thread (finding 4621): each document's load
//! (`Doc::load_for`), a lane's reader (`Ctx::new`) and each lane's reading of its documents
//! (`Ctx::analyse`), timed apart.
//!
//! Then the lanes read on the pool's threads (`RAYON_NUM_THREADS`), three rounds each: as the
//! command read them before that finding (a reader made per rayon split), as it reads them now
//! (one reader a lane, made before the threads read), and with a reader a lane and thread; with
//! the wall time and the sum of the calls' times (`ROUNDS` sets the rounds of the second).
//!
//!   ledger_stages <repository root>
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use rayon::prelude::*;

use eess_md_native::ledger::{Ctx, Doc};
use eess_md_native::ledger_lanes;
use eess_md_native::mention::{read_text, walk};

fn in_folder(dir: &str, rel: &str) -> bool {
    rel.strip_prefix(dir)
        .and_then(|r| r.strip_prefix('/'))
        .is_some_and(|rest| !rest.is_empty() && !rest.split('/').any(|s| s.starts_with('.')))
}

fn main() {
    let Some(root) = std::env::args().nth(1) else {
        eprintln!("usage: ledger_stages <repository root>");
        std::process::exit(2);
    };
    let root = Path::new(&root);
    let Ok(config) = ledger_lanes::read(root) else {
        eprintln!("cannot read the lanes");
        std::process::exit(2);
    };
    let mut paths = Vec::new();
    walk(&root.join("work"), "work", &mut paths);
    paths.retain(|p| p.ends_with(".md"));
    let texts: Vec<(String, String)> = paths
        .into_iter()
        .filter_map(|rel| read_text(root, &rel).map(|t| (rel, t)))
        .collect();
    let started = Instant::now();
    let docs: Vec<Doc> = texts
        .iter()
        .map(|(rel, text)| {
            let marks: Vec<&[(String, String)]> = config
                .lanes
                .iter()
                .filter(|lane| in_folder(&lane.dir, rel))
                .map(|lane| lane.marks.as_slice())
                .collect();
            Doc::load_for("/r", rel.clone(), text.clone(), &marks)
        })
        .collect();
    println!(
        "load {} documents: {:.0} ms",
        docs.len(),
        started.elapsed().as_secs_f64() * 1e3
    );
    for lane in &config.lanes {
        let started = Instant::now();
        let ctx = Ctx::new(lane);
        let made = started.elapsed();
        let started = Instant::now();
        let mut n = 0;
        let mut slowest: Vec<(f64, &str)> = Vec::new();
        for doc in docs.iter().filter(|d| in_folder(&lane.dir, &d.rel)) {
            let one = Instant::now();
            std::hint::black_box(ctx.analyse(doc));
            slowest.push((one.elapsed().as_secs_f64() * 1e3, &doc.rel));
            n += 1;
        }
        slowest.sort_by(|a, b| b.0.total_cmp(&a.0));
        slowest.truncate(3);
        println!(
            "lane {}: Ctx::new {:.1} ms, analyse {n} documents {:.1} ms, slowest {slowest:?}",
            lane.name,
            made.as_secs_f64() * 1e3,
            started.elapsed().as_secs_f64() * 1e3
        );
    }
    // As the command read them before finding 4621: each lane a parallel pass, a reader made per
    // rayon split.
    for round in 0..3 {
        let started = Instant::now();
        for lane in &config.lanes {
            let inits = AtomicUsize::new(0);
            let one = Instant::now();
            let lane_docs: Vec<&Doc> = docs
                .iter()
                .filter(|d| in_folder(&lane.dir, &d.rel))
                .collect();
            let read: Vec<_> = lane_docs
                .par_iter()
                .map_init(
                    || {
                        inits.fetch_add(1, Ordering::Relaxed);
                        Ctx::new(lane)
                    },
                    |ctx, doc| ctx.analyse(doc),
                )
                .collect();
            std::hint::black_box(read);
            println!(
                "round {round} parallel lane {}: {:.1} ms, {} readers made",
                lane.name,
                one.elapsed().as_secs_f64() * 1e3,
                inits.load(Ordering::Relaxed)
            );
        }
        println!(
            "round {round} parallel lanes: {:.1} ms",
            started.elapsed().as_secs_f64() * 1e3
        );
    }
    // As the command reads them now: one reader a lane, shared by the threads.
    let rounds = std::env::var("ROUNDS")
        .ok()
        .and_then(|r| r.parse().ok())
        .unwrap_or(3);
    for round in 0..rounds {
        let spent = AtomicUsize::new(0);
        let started = Instant::now();
        for lane in &config.lanes {
            let ctx = Ctx::new(lane);
            let lane_docs: Vec<&Doc> = docs
                .iter()
                .filter(|d| in_folder(&lane.dir, &d.rel))
                .collect();
            let read: Vec<_> = lane_docs
                .par_iter()
                .map(|doc| {
                    let one = Instant::now();
                    let read = ctx.analyse(doc);
                    spent.fetch_add(one.elapsed().as_nanos() as usize, Ordering::Relaxed);
                    read
                })
                .collect();
            std::hint::black_box(read);
        }
        println!(
            "round {round} parallel lanes, one reader a lane: {:.1} ms, the calls {:.1} ms",
            started.elapsed().as_secs_f64() * 1e3,
            spent.load(Ordering::Relaxed) as f64 / 1e6
        );
    }
    // One reader a lane and thread.
    for round in 0..3 {
        let spent = AtomicUsize::new(0);
        let started = Instant::now();
        for lane in &config.lanes {
            let ctxs: Vec<Ctx> = (0..rayon::current_num_threads())
                .map(|_| Ctx::new(lane))
                .collect();
            let lane_docs: Vec<&Doc> = docs
                .iter()
                .filter(|d| in_folder(&lane.dir, &d.rel))
                .collect();
            let read: Vec<_> = lane_docs
                .par_iter()
                .map(|doc| {
                    let one = Instant::now();
                    let ctx = &ctxs[rayon::current_thread_index().unwrap_or(0)];
                    let read = ctx.analyse(doc);
                    spent.fetch_add(one.elapsed().as_nanos() as usize, Ordering::Relaxed);
                    read
                })
                .collect();
            std::hint::black_box(read);
        }
        println!(
            "round {round} parallel lanes, one reader a lane and thread: {:.1} ms, the calls {:.1} ms",
            started.elapsed().as_secs_f64() * 1e3,
            spent.load(Ordering::Relaxed) as f64 / 1e6
        );
    }
}
