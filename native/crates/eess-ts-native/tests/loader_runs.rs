//! Which files the loaded project holds, in its order, and what that decides, replayed from
//! recorded cases with no Node (`native/conformance/cases/ts-loader/loader.json`, schema
//! `eess-run-cases/1`): per case, `calls()` over the project (compare `value`) and
//! `noUnusedExports()` over its modules (compare `rules`), each against what the real eess-ts
//! answered. The cases: files reached only through `/// <reference path>` and `typeof import()`
//! (finding 0300), exports used only through a dynamic `import()` (finding 0200), and the files
//! the compiler reads that no import names (finding 3850: type roots, `types`, `/// <reference
//! types>`, `checkJs`, the order of a JavaScript file's `require()`, project references; a
//! JavaScript file's JSDoc imports, finding 5777), and with
//! `allowJs` or `checkJs` the JavaScript files an import resolves to (finding 5540).
//! Re-record with `node proto/conformance/record/ts-loader.mjs`.
//!
//!   cargo test --offline -p eess-ts-native --test loader_runs -- --nocapture
//!   (RUNS_BIN, RUNS_ONLY, RUNS_KEEP, RUNS_STAGE: see native/conformance/replay/runs.rs)
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

#[path = "../../../conformance/replay/runs.rs"]
mod runs;

#[test]
fn ts_loader_replayed() {
    let outcome = runs::replay(
        "ts-loader",
        "loader",
        env!("CARGO_BIN_EXE_eess-ts-native"),
        None,
    );
    runs::assert_clean(&outcome);
}
