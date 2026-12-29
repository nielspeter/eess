//! The seam's integration tests: the plan schema (finding 4161), how a plan writes its values, the API
//! schema, handles judging side by side (finding 4175), and the host callbacks (eess-md's, eess-ts's
//! views) driven from Rust. One test program, so the support module is all used.
#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]
mod answers_of_another_kind;
mod api_schema;
mod diagnose;
mod disk_sets;
mod elements;
mod env_read;
mod faulted;
mod held_files;
mod host_callback;
mod kernel;
mod kernel_cases;
mod loaded;
mod md_words;
mod mentions_resolve;
mod mermaid_verdicts;
mod mutants;
mod named_corpora;
mod outside;
mod plan_schema;
mod plan_values;
mod py;
mod recorded_context;
mod refused;
mod routed;
mod row_function;
mod support;
mod ts_view;
mod two_handles;
