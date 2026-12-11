//! What a `calls().select()` answer costs in memory while it is written (finding 4920). The answer
//! carries the view of every file a selected call lies in: about seven numbers a node, tens of
//! megabytes of text for an adopter's test program. Made a JSON value tree first, each number was a
//! 32-byte value and the process climbed by some 30 times the answer's size before it was written
//! (the second adopter's `crossvalidate:check`: 249 to about 1,450 MB for a 43 MB answer). Written
//! as text, the request needs a few times the answer's size.
//!
//! One test in its own process: it reads the process's peak resident size (`VmHWM`, reset through
//! `/proc/self/clear_refs`), which another test running beside it would move.
//!
//!   cargo test --offline -p eess-ts-native --test select_memory -- --nocapture
#![cfg(target_os = "linux")]

use eess_kernel::Invocation;
use eess_ts_native::serve::Link;
use serde_json::json;

#[test]
fn a_selection_s_views_are_written_as_text_not_built_as_values() {
    // A field of `/proc/self/status`, in kB.
    let status_kb = |field: &str| -> u64 {
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let line = status.lines().find(|l| l.starts_with(field)).unwrap();
        line.split_whitespace().nth(1).unwrap().parse().unwrap()
    };
    let dir = std::env::temp_dir().join(format!("eess-ts-select-memory-{}", std::process::id()));
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
    // 12 files of 1,500 calls each: a selection whose views are about 30 MB of text.
    for f in 0..12 {
        let mut text = String::new();
        for i in 0..1500 {
            text.push_str(&format!(
                "app.get('/route/{f}/{i}', handler(request.params.id, [1, 2, 3], {{ a: 'b' }}))\n"
            ));
        }
        std::fs::write(src.join(format!("f{f}.ts")), text).unwrap();
    }
    let real = std::fs::canonicalize(&dir).unwrap();
    let select = |head: &str| {
        json!({ "id": "(select)", "select": true, "plan": { "chain": [
            { "name": head, "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
            ] }] },
        ] } })
    };
    // The project is read once, by another link (the process shares it between links): what is
    // measured below is the selection alone, its views sent to a link that holds none.
    let mut loading = Link::new(Invocation::at(real.to_string_lossy()));
    let loaded = loading.answer(&select("modules"));
    assert_eq!(loaded["judged"], true, "{loaded}");
    drop(loaded);
    let mut link = Link::new(Invocation::at(real.to_string_lossy()));
    std::fs::write("/proc/self/clear_refs", "5").unwrap();
    let before = status_kb("VmRSS:");
    let answer = link.answer_text_with(&select("calls"), None);
    let peak = status_kb("VmHWM:");
    let size = answer.len() as u64 / 1024;
    let climb = peak.saturating_sub(before);
    eprintln!(
        "answer {} MB; resident {} MB before, peak {} MB while it was made: {:.1} times its size",
        size / 1024,
        before / 1024,
        peak / 1024,
        climb as f64 / size as f64
    );
    assert!(
        answer.starts_with(r#"{"judged":true,"select":"#),
        "{}",
        &answer[..200]
    );
    assert!(
        size > 20 * 1024,
        "a selection of {size} kB measures nothing"
    );
    // The answer and what one file's view needs while it is written, beside the selection's
    // elements (here one call every 85 bytes of source): 3.8 times its size, where values took 26.
    assert!(
        climb < 8 * size,
        "the selection climbed {climb} kB for an answer of {size} kB"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
