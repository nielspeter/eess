//! The planted panics of the panic proof (finding 4159), only in a library built with the
//! `planted-panic` feature, never in a published one (`version()` says `"planted": true`):
//!
//!   {"dialect":"eess-seam","op":"panic"}           panics on the thread that called the seam
//!   {"dialect":"eess-seam","op":"panic-in-pool"}   panics on a rayon worker, as an engine judging
//!                                                  in parallel would
//!   {"dialect":"eess-py","op":"panic","cwd"}       panics on the thread eess-py judges on, which
//!                                                  the seam call started for its stack
use crate::{Refused, Said};

/// A planted panic on the thread that runs it, which `what` names.
#[expect(
    clippy::panic,
    reason = "the planted panic the proof catches: built only with the planted-panic feature"
)]
pub fn on_this_thread(what: &str) -> ! {
    panic!("a planted panic on {what}")
}

#[expect(
    clippy::panic,
    reason = "the planted panic the proof catches: built only with the planted-panic feature"
)]
pub fn answer(op: &str) -> Option<Result<Said, Refused>> {
    match op {
        "panic" => panic!("a planted panic on the calling thread"),
        "panic-in-pool" => {
            let pool = match rayon::ThreadPoolBuilder::new().num_threads(2).build() {
                Ok(pool) => pool,
                Err(e) => return Some(Err(format!("no pool for the planted panic: {e}").into())),
            };
            pool.install(|| panic!("a planted panic on a rayon worker"))
        }
        _ => None,
    }
}
