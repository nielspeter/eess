//! The Mermaid dialect of eess, native: the diagram model (class and ER), the rules over it, and
//! the command line. The binary (`main.rs`) is a thin door.
/// Whether the engine mutant `$m` (`mutants.rs`) is on for the answer this thread is making.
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
pub mod cli;
pub mod engine;
pub mod kind;
pub mod lex;
pub mod model;
#[cfg(feature = "nonvacuity-mutants")]
pub mod mutants;
pub mod plan;
pub mod rules;
pub mod tables;
pub mod verdict;
