//! A panic the seam catches prints nothing on the host's stderr (finding 4159).
//!
//! Rust's default panic hook writes `thread '…' panicked at …` to the process's stderr before the
//! unwind reaches the seam's `catch_unwind`: in a host, that is Node's or Python's stderr, in the
//! middle of a test run's output. The seam installs, once, a hook that stays silent for a panic of
//! a seam call and keeps where it happened for the fault answer, and hands every other panic to the
//! hook it found, which then prints as before (ADR-025 clause 15: no panic hook beyond its own call).
//!
//! The hook is this library's own: a Rust library a host loads carries its own copy of the standard
//! library, so its hook sees only its own panics, never another library's or the host's.
//!
//! A panic is a seam call's when it happens on the thread that called the seam, or on one of the
//! library's rayon threads while a seam call is running (the engines judge in parallel there, and
//! rayon hands such a panic back to the calling thread), or on a thread the call started and waits
//! for ([`on_its_own_thread`]: eess-py's, for its stack). Where is kept for a panic on the calling
//! thread or on such a thread; a rayon worker's could belong to another handle's call, so it is not
//! guessed at.
use std::cell::Cell;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How many seam calls are running, on any thread.
static CALLS: AtomicUsize = AtomicUsize::new(0);
static HOOKED: Once = Once::new();

thread_local! {
    /// How deep in seam calls this thread is.
    static DEPTH: Cell<usize> = const { Cell::new(0) };
    /// Where the last silenced panic on this thread happened: `file:line:column`.
    static WHERE: Cell<Option<String>> = const { Cell::new(None) };
}

/// A panic caught: its message, and where it happened when that is known.
pub(crate) struct Caught {
    pub detail: String,
    pub at: Option<String>,
}

/// Runs `work`, catching a panic in it without a word on stderr.
pub(crate) fn guarded<T>(work: impl FnOnce() -> T) -> Result<T, Caught> {
    HOOKED.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if ours() {
                let at = info.location().map(ToString::to_string);
                let _ = WHERE.try_with(|w| w.set(at));
            } else {
                previous(info);
            }
        }));
    });
    CALLS.fetch_add(1, Ordering::SeqCst);
    DEPTH.with(|d| d.set(d.get() + 1));
    WHERE.with(|w| w.set(None));
    let result = panic::catch_unwind(AssertUnwindSafe(work));
    DEPTH.with(|d| d.set(d.get() - 1));
    CALLS.fetch_sub(1, Ordering::SeqCst);
    result.map_err(|payload| Caught {
        detail: payload
            .downcast_ref::<&str>()
            .map(|s| (*s).to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "a panic with no message".to_string()),
        at: WHERE.with(Cell::take),
    })
}

/// Runs `work` on the thread `thread` starts, which the seam call waits for: a panic there is the
/// call's, silent, and goes on to the calling thread's [`guarded`] with where it happened.
/// `resume_unwind` calls no hook, so the panic is not printed a second time.
pub(crate) fn on_its_own_thread<T: Send + 'static>(
    thread: std::thread::Builder,
    work: impl FnOnce() -> T + Send + 'static,
) -> std::io::Result<T> {
    let joined = thread.spawn(move || guarded(work))?.join();
    match joined {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(caught)) => {
            WHERE.with(|w| w.set(caught.at));
            panic::resume_unwind(Box::new(caught.detail))
        }
        // `guarded` caught the work's panic: the thread can end in one only if the hook panicked.
        Err(payload) => panic::resume_unwind(payload),
    }
}

/// Whether the panic happening on this thread is a seam call's.
fn ours() -> bool {
    DEPTH.try_with(Cell::get).unwrap_or(0) > 0
        || (CALLS.load(Ordering::SeqCst) > 0 && rayon::current_thread_index().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a seam call panicked with is its message, whatever its payload; a panic outside a seam
    /// call, after the hook is in place, is handed to the hook found before it.
    #[test]
    fn a_panic_is_caught_with_its_message_whatever_its_payload() {
        let text = guarded::<()>(|| panic::panic_any(String::from("a String")));
        assert_eq!(text.err().map(|c| c.detail), Some("a String".to_string()));
        let number = guarded::<()>(|| panic::panic_any(7_u8));
        assert_eq!(
            number.err().map(|c| c.detail),
            Some("a panic with no message".to_string())
        );
        assert!(panic::catch_unwind(|| panic!("outside a seam call")).is_err());
    }
}
