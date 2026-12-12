//! What a loaded project costs (finding 4375), in RSS on the system allocator (the host libraries'
//! allocator): `/proc/self/status`'s `VmRSS` and `VmHWM`.
//!
//!   project_memory <tsconfig> [copies]
//!     the project read as a rule with no matcher reads it, `copies` times (default 1), each copy
//!     held: its files, its texts' bytes and the RSS each copy adds
use std::time::Instant;

use eess_ts_native::{project, reader, tsconfig};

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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.first() else {
        eprintln!("usage: project_memory <tsconfig> [copies]");
        return;
    };
    let copies: usize = args.get(1).and_then(|n| n.parse().ok()).unwrap_or(1);
    let config = match tsconfig::read(path) {
        Ok(config) => config,
        Err(why) => {
            eprintln!("{why}");
            return;
        }
    };
    let mut held = Vec::new();
    let start = status("VmRSS:");
    println!("start: rss {start} MB");
    for i in 0..copies {
        let before = status("VmRSS:");
        let started = Instant::now();
        let loaded = match project::load(
            std::slice::from_ref(&config),
            false,
            &reader::Matchers::none(),
        ) {
            Ok(loaded) => loaded,
            Err(why) => {
                eprintln!("{why}");
                return;
            }
        };
        let text: usize = loaded.files.iter().map(|f| f.facts.source.len()).sum();
        let now = status("VmRSS:");
        println!(
            "copy {i}: {} files, {:.1} MB of text, {:.0} ms, rss {now} MB ({:+} MB, {:.1} bytes per byte of text), peak {} MB",
            loaded.files.len(),
            text as f64 / 1e6,
            started.elapsed().as_secs_f64() * 1e3,
            now as i64 - before as i64,
            (now as f64 - before as f64) * 1048576.0 / text.max(1) as f64,
            status("VmHWM:")
        );
        held.push(loaded);
    }
    drop(held);
    println!(
        "all dropped: rss {} MB, peak {} MB",
        status("VmRSS:"),
        status("VmHWM:")
    );
}
