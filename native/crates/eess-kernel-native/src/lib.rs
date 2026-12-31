//! The kernel of eess (`packages/core/src`, `@nielspeter/eess`), ported once.
//!
//! What a dialect's native program needs that is not about the language it checks: the violation
//! and its three report formats, the summary line, waiver comments, `.excluding()`, severity,
//! the evidence receipt and its gate, baselines and diff-aware mode, globs and file walking.
//!
//! JavaScript keeps run state in module variables (the suppressed-by-comment list, the edge
//! coverage tally, what was written to stderr). Here that state is a [`session::Session`] the
//! caller owns and passes in.
/// The kernel by the name that the case runners' shared files know it by: this crate's own tests include one of them (`filters.rs`).
#[cfg(test)]
extern crate self as eess_kernel;

pub mod apply_fixes;
pub mod baseline;
pub mod bounded;
pub mod budget;
pub mod carried;
pub mod cli;
pub mod cli_config;
pub mod code_frame;
pub mod collect_result;
pub mod config_error;
pub mod dedupe;
pub mod derived;
pub mod diff_aware;
pub mod door;
pub mod emitter;
pub mod exclusion_comments;
pub mod fail;
pub mod file_walk;
pub mod filters;
pub mod format;
pub mod format_github;
pub mod format_json;
pub mod glob;
pub mod glob_site;
pub mod glob_syntax;
pub mod hand_written;
pub mod held;
pub mod host_rule;
pub mod invocation;
pub mod js;
pub mod js_json;
pub mod json_parse;
pub mod jsre;
pub mod jsre16;
pub mod mask;
pub mod matching;
pub mod missing;
pub mod notes;
pub mod path_suffix;
pub mod path_universe;
pub mod paths;
pub mod picomatch;
pub mod pool;
pub mod recorded_rule;
pub mod report;
pub mod rows;
pub mod rule_file;
pub mod session;
pub mod source_roots;
pub mod stamp;
pub mod terminal;
pub mod undecided;
pub mod unique_by;
pub mod vacuity;
pub mod violation;
pub mod words;

pub use collect_result::{CollectResult, Evidence};
pub use invocation::Invocation;
pub use session::Session;
pub use violation::{Severity, Violation};
