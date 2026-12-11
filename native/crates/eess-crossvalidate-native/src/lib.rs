//! The cross-dialect bindings of eess and its `check:crossval` gate, on the dialect libraries:
//! TypeScript projects from `eess-ts-native`, diagrams from `eess-mermaid-native`, feature files
//! from `eess-gherkin-native`, Markdown documents from `eess-md-native`, findings and reports from
//! the kernel crate.
#![expect(
    dead_code,
    reason = "ported functions of eess are kept whole, including ones no native caller reaches yet"
)]
pub mod call;
pub mod cases;
pub mod corr;
pub mod files;
pub mod gate;
pub mod gherkin_ts;
pub mod it_title;
pub mod md;
pub mod md_gherkin;
pub mod md_ts;
pub mod mermaid_bind;
pub mod numbers;
pub mod preset;
pub mod recorded;
pub mod ts;

// The Markdown reader is the Markdown dialect's.
pub use eess_md_native::{model, parse, prose, re};
