//! The TypeScript dialect of eess, native: the project a tsconfig loads, each file's facts, and
//! the engine that judges recorded rules, and the request handling of `serve`, `check` and `baseline`
//! (finding 4152). The binary (`main.rs`) is the command line over it.
// Only `reader::json` parses a file (`oxc_parser::Parser` in `clippy.toml`): the parser hands back an empty
// program for one it gives up on, and each place that took it for the file passed over what is in it.
#![cfg_attr(not(test), deny(clippy::disallowed_types))]
pub mod at_import;
pub mod called;
pub mod calls;
pub mod check;
pub mod class_params;
pub mod cli_args;
mod computed_key;
pub mod cross_project;
pub mod deferred;
pub mod disk;
pub mod element_at;
pub mod element_reads;
pub mod elements_only;
pub mod eval;
pub mod eval_rest;
pub mod exported;
pub mod fn_eval;
pub mod functions;
pub mod glob_eval;
pub mod graphql;
pub mod held;
pub mod host_view;
pub mod hosted;
pub mod judging;
/// `JSON.stringify` as JavaScript writes it: the kernel's (`eess_kernel::js_json`).
pub use eess_kernel::js_json as json_text;
pub mod loading;
pub mod made;
pub mod match_identity;
pub mod matchers;
pub mod misread;
mod node_names;
pub mod outside;
mod package_names;
/// Where the parallel parts run: the kernel's, shared with the other engines (finding 6036).
pub use eess_kernel::pool;
pub mod presets;
pub mod project;
pub mod reader;
pub mod rest;
pub mod rule_file_findings;
pub mod runner_imports;
pub mod serve;
pub mod shapes;
pub mod smells;
pub mod syntax_kinds;
pub mod triple_slash;
pub mod ts_kinds;
pub mod tsconfig;
pub mod type_reads;
pub mod unused;
pub mod vacuity;
pub mod words;

// The glob dialect and JavaScript's regular expressions are the kernel's.
pub(crate) use eess_kernel::{glob, jsre};
