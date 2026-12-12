//! A caller's `and()`, `or()` and `not()`, `membership` and `partition` (ADR-025 amendment 3,
//! clause 17): the kernel compiles the trees a host's combinators made (`undecided::Program`'s
//! numbers) for one door into its instruction list, which holds every rule of combining them. Node
//! runs the list translated into JavaScript ([`javascript`]); a host whose functions the kernel calls
//! itself runs it through [`run`], over a [`Host`] that reads values with the host's own operators.
//! Numbers cross, never a caller's text: nothing here reads a file or the environment.
//!
//! `door` is 0 `partition`, 1 `membership` `all`, 2 `membership` `any`, 3 the root's `test`, 4 its
//! `undecided`; of one hand-written predicate, as the engines say a context reads it, 5 as
//! `membership` judges it, 6 as `not()` reads its input, 7 its `test`'s truthiness, and 8
//! `matchBy(l, r)`'s truthiness (finding 5956's E1).
use eess_kernel::undecided::Program;
use eess_kernel::undecided::javascript;
pub use eess_kernel::undecided::list::{Asked, Host, Ran, Stop, VERSION, run};

/// The program `program` compiled for `door`: the instruction list.
pub fn compile(program: &[i32], door: i32) -> Result<Vec<i32>, String> {
    let program = Program::read(program)?;
    eess_kernel::undecided::list::compile(&program, Asked::of_number(door)?)
}

/// The program `program` compiled for `door`, as the body of `function (L, S, refuse, walks)`
/// returning `run(E)`, or for a partition `[walk, step]` (`undecided::javascript`); `matcher` says
/// its leaves are matchers, called as functions.
pub fn javascript(program: &[i32], door: i32, matcher: bool) -> Result<String, String> {
    javascript::translate(&compile(program, door)?, matcher)
}
