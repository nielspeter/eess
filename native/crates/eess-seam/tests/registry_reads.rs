//! A handle keeps the projects it judged, and the process's registry hands each out again only while
//! its read holds (bug 0720): asserted by the registry's own read numbers. That registry is
//! process-wide and bounded, so this target runs alone in its process, as `parse_count.rs` does: in
//! the seam's one test program a test listing more projects beside it evicted these and read them
//! again (the no-hacks audit of bug 0716's bundle: one failure in seven runs).
#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]
#[path = "seam/support/mod.rs"]
#[expect(
    dead_code,
    reason = "the seam's support module, shared with its one test program; this target uses part of it"
)]
mod support;

use eess_seam::Engine;
use serde_json::json;

use crate::support::{blank, request, scratch, strict_plan, ts_project};

fn answers(engine: &Engine, requests: &[String]) -> Vec<String> {
    requests.iter().map(|r| blank(&engine.judge(r))).collect()
}

/// A handle keeps the projects a suite judges its rules over in turn (finding 4541): sixteen
/// projects judged one after another, and again, are each read once while they stay as they were. A
/// file added to the first meanwhile is seen by the second round, which reads that project again and
/// no other (bug 0720; before it, a link that held a project saw no change to it, finding 4379). At
/// eight, the earliest-read went first and each was read again.
#[test]
fn a_handle_keeps_sixteen_projects_judged_round_and_round() {
    let dir = scratch("round");
    let projects: Vec<std::path::PathBuf> = (0..16)
        .map(|i| {
            let project = dir.join(format!("p{i}"));
            ts_project(&project, 1, true);
            std::fs::canonicalize(&project).unwrap()
        })
        .collect();
    let rules: Vec<String> = projects
        .iter()
        .map(|project| {
            request(
                "eess-ts",
                "rule",
                Some(project),
                json!({ "id": "t/strict", "plan": strict_plan() }),
            )
            .to_string()
        })
        .collect();
    let reads = || -> Vec<u64> {
        projects
            .iter()
            .map(|p| {
                let tsconfig = p.join("tsconfig.json").to_string_lossy().into_owned();
                // The number of the read the project is shared from now: one number, one read.
                eess_ts_native::loading::listed(vec![tsconfig], false)
                    .unwrap()
                    .read
            })
            .collect()
    };
    // A read of files changed less than two seconds before is never kept.
    std::thread::sleep(std::time::Duration::from_millis(2100));
    let engine = Engine::new();
    let first = answers(&engine, &rules);
    let read_once = reads();
    std::fs::write(dir.join("p0/src/added.ts"), "export const added = 1\n").unwrap();
    let again = answers(&engine, &rules);
    let read_again = reads();
    assert_eq!(again[1..], first[1..], "every other project as it was");
    assert_ne!(again[0], first[0], "the changed project read again");
    assert_eq!(
        blank(&eess_seam::judge(&rules[0])),
        again[0],
        "as a fresh read sees the added file"
    );
    // The changed project is read again (more than once while its new file is under two seconds
    // old: a read of it is not kept until then); no other is.
    assert!(read_again[0] > read_once[0], "{read_again:?}");
    assert_eq!(
        read_again[1..],
        read_once[1..],
        "only the changed project read again"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
