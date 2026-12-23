//! The Markdown dialect of eess, native. One crate: the parser hand-off, the document model, the
//! link, pointer, mention and record rules, and the two gates (`check:corpus`, `check:ledger`).
#![expect(
    dead_code,
    reason = "ported functions of eess are kept whole, including ones no native caller reaches yet"
)]
/// Whether the engine mutant `$m` (`mutants.rs`) is on for the judgement this thread is making.
/// Without the `nonvacuity-mutants` feature it is `false`, and no mutant's code is compiled
/// (finding 4850).
#[cfg(feature = "nonvacuity-mutants")]
macro_rules! mutant {
    ($m:ident) => {
        crate::mutants::mutant(crate::mutants::Mutant::$m)
    };
}
#[cfg(not(feature = "nonvacuity-mutants"))]
macro_rules! mutant {
    ($m:ident) => {
        false
    };
}
pub mod adr;
pub mod adr_rule;
pub mod agree_rule;
pub mod builder;
pub mod calls;
pub mod code_blocks_rule;
pub mod corpus_rule;
pub mod docs;
pub mod docs_rule;
pub mod field_reading;
pub mod fields;
pub mod front_matter;
/// The gates' globs: the kernel's, one pattern or any of several.
pub mod host;
pub mod judge;
pub mod lift;
pub mod link_rule;
pub mod mention_fix;
pub mod mentions_rule;
pub mod pointers_rule;
pub mod rows_rule;
pub mod sections_rule;
pub mod stand_in;
pub mod tasks_rule;
pub mod terms_rule;
pub mod glob {
    pub use eess_kernel::glob::AnyOf as Glob;
}
pub mod findings;
pub mod html;
pub mod linkgate;
pub mod links;
pub mod mention;
pub mod model;
/// Conversions between the integer types this crate counts in (finding 4804).
pub(crate) mod num;
pub mod piece;
pub mod pointers;
pub mod prose;
pub mod queries;
pub mod weight;
/// JavaScript patterns over UTF-16 text: the kernel's.
pub mod re {
    pub use eess_kernel::jsre16::*;
}
pub mod corpus_load;
pub mod ledger;
pub mod ledger_findings;
pub mod ledger_lanes;
pub mod ledger_preset;
#[cfg(feature = "nonvacuity-mutants")]
pub mod mutants;
pub mod parse;
pub mod receipt;
pub mod resolve;
pub mod rule_ids;
pub mod rules;
pub mod rules2;
pub mod sabotage;
pub mod tables;
pub mod tasks;
/// The `yaml` package's reading of a front-matter block: its first error, or whether it is a map.
mod yaml;
/// What the parser hand-off is made of: the tree adapted to the shape eess-md's parser gives,
/// HTML inside Markdown, and the mentions of a pattern in running text.
pub mod handoff {
    pub mod adapt;
    pub mod html;
    pub mod mentions;
    pub mod tree;
}
pub use handoff::adapt;
/// One module per subcommand of the binary.
pub mod cmd {
    pub mod corpus;
    pub mod corpus_rest;
    pub mod documents;
    pub mod ledger;
    pub mod links;
    pub mod loaded;
    pub mod mention_rule;
    pub mod model;
    pub mod named;
    pub mod ready;
    pub mod serve;
}

pub use cmd::corpus::{RuleOut, World, line, rel_to};
pub use mention::{in_roots, read_text};

/// A JSON value with each object's keys in order. The nine programs this crate was made from wrote
/// their JSON that way (their `serde_json` kept objects sorted); the workspace's keeps the order of
/// insertion, so what is written for a comparison or handed to JavaScript is sorted first.
pub fn sorted(mut value: serde_json::Value) -> serde_json::Value {
    value.sort_all_objects();
    value
}

/// An mdast node as JSON: its `Serialize` is derived, with string keys only, so it cannot fail.
pub fn node_json(node: &markdown::mdast::Node) -> serde_json::Value {
    #[expect(
        clippy::expect_used,
        reason = "an mdast node's Serialize is derived, with string keys only: it serialises by construction"
    )]
    serde_json::to_value(node).expect("an mdast node serialises")
}

/// A regular expression written in this program's source: it compiles, and every test that runs
/// its reader would fail if it did not.
pub fn fixed_regex(source: &'static str, flags: &'static str) -> regress::Regex {
    #[expect(
        clippy::expect_used,
        reason = "a pattern written in this program's source compiles; every test runs it"
    )]
    regress::Regex::with_flags(source, flags).expect("a pattern in this program's source compiles")
}

/// Reads a file by its path below the corpus root: its text, or `None` where it cannot.
pub type ReadFile<'a> = dyn Fn(&str) -> Option<String> + Send + Sync + 'a;

/// A test of a path.
pub type PathTest = dyn Fn(&str) -> bool + Send + Sync;
