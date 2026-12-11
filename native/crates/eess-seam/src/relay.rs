//! A request with a host, judged in the handle's pool while the host's functions run on the calling
//! thread (finding 4522, ADR-025 clause 15).
//!
//! A host's functions (Node's, a test's closure) run only on the thread that called the seam, and
//! the engines judge in parallel: judged on the calling thread, a request's parallel loops ran in
//! rayon's global pool, whose size is the host's (the machine's cores), and the project read pool
//! took that size too. Here the request is judged on one of the pool's threads, and each call it
//! makes to the host is handed to the calling thread, which answers it and hands the answer back.
//! The calling thread does nothing else meanwhile, as before.
//!
//! While the judging thread waits for an answer it takes the pool's other work: a host function
//! may judge on another handle meanwhile (eess does, a handle per depth), and that request is
//! judged in the same pool, whose every thread may be waiting for an answer.
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::time::Duration;

use crate::HostFn;
use crate::quiet::{self, Caught};
use crate::trim;

/// What the judging thread hands the calling thread.
enum Up {
    /// A call for the host.
    Call(String),
    /// The request is judged.
    Done,
}

/// How long a judging thread waiting for the host's answer sleeps when the pool has no other work.
const POLL: Duration = Duration::from_millis(1);

/// What the judging thread is answered when the calling thread no longer answers.
const GONE: &str = "the host's thread stopped answering";

/// `judge(host)` in `pool`, every call to `host` answered on this thread. A host that panics is
/// answered as one that could not answer, and the request's answer is that panic, as when the
/// request was judged on this thread.
pub(crate) fn judged_in<T: Send>(
    pool: &rayon::ThreadPool,
    host: &mut HostFn<'_>,
    judge: impl FnOnce(&mut HostFn<'_>) -> Result<T, Caught> + Send,
) -> Result<T, Caught> {
    let (up, calls) = mpsc::channel::<Up>();
    let (answer, answers) = mpsc::channel::<Result<String, String>>();
    let mut judged: Option<Result<T, Caught>> = None;
    let mut panicked: Option<Caught> = None;
    pool.in_place_scope(|scope| {
        let judged = &mut judged;
        scope.spawn(move |_| {
            let mut asked = |text: String| -> Result<String, String> {
                up.send(Up::Call(text)).map_err(|_| GONE.to_string())?;
                waited(&answers)
            };
            *judged = Some(judge(&mut asked));
            let _ = up.send(Up::Done);
        });
        // Until the request is judged, or its thread ended without saying so (then every sender
        // is dropped and the calls end).
        for said in calls.iter() {
            let Up::Call(text) = said else { break };
            // A call with views: what the project's read and the views' writing freed is given
            // back before the host's function runs, the moment its process peaks (finding 4610).
            if text.len() >= trim::LARGE_CALL {
                trim::give_back();
            }
            let given = quiet::guarded(|| host(text)).unwrap_or_else(|caught| {
                let why = Err(format!("the host panicked: {}", caught.detail));
                panicked.get_or_insert(caught);
                why
            });
            if answer.send(given).is_err() {
                break;
            }
        }
    });
    match (panicked, judged) {
        (Some(caught), _) => Err(caught),
        (None, Some(judged)) => judged,
        (None, None) => Err(Caught {
            detail: "the request ended without an answer".to_string(),
            at: None,
        }),
    }
}

/// The host's answer, the pool's other work taken while it is not there.
fn waited(answers: &Receiver<Result<String, String>>) -> Result<String, String> {
    loop {
        match answers.try_recv() {
            Ok(given) => return given,
            Err(TryRecvError::Disconnected) => return Err(GONE.to_string()),
            Err(TryRecvError::Empty) => {}
        }
        if !matches!(rayon::yield_now(), Some(rayon::Yield::Executed)) {
            match answers.recv_timeout(POLL) {
                Ok(given) => return given,
                Err(RecvTimeoutError::Disconnected) => return Err(GONE.to_string()),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool(threads: usize) -> rayon::ThreadPool {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
    }

    /// The request is judged on a thread of the pool; the host is called on the calling thread,
    /// and its answers reach the request in order.
    #[test]
    fn the_request_is_judged_in_the_pool_and_the_host_called_here() {
        let pool = pool(2);
        let here = std::thread::current().id();
        let mut host = |text: String| -> Result<String, String> {
            assert_eq!(std::thread::current().id(), here, "the host runs here");
            Ok(format!("{text}!"))
        };
        let judged = judged_in(&pool, &mut host, |asked: &mut HostFn<'_>| {
            assert!(
                rayon::current_thread_index().is_some(),
                "judged in the pool"
            );
            Ok((asked("a".into()), asked("b".into())))
        });
        let (a, b) = judged.map_err(|c| c.detail).unwrap();
        assert_eq!(
            (a.unwrap(), b.unwrap()),
            ("a!".to_string(), "b!".to_string())
        );
    }

    /// A host function that judges in the same pool meanwhile, three deep in a pool of one thread:
    /// the waiting thread takes the inner request.
    #[test]
    fn a_host_that_judges_in_the_same_pool_meanwhile_is_answered() {
        let pool = pool(1);
        fn nested(pool: &rayon::ThreadPool, depth: usize) -> String {
            let mut host = |text: String| -> Result<String, String> {
                Ok(if depth == 0 {
                    text
                } else {
                    format!("{text}<{}>", nested(pool, depth - 1))
                })
            };
            judged_in(pool, &mut host, |asked: &mut HostFn<'_>| {
                Ok(asked("d".into()))
            })
            .map_err(|c| c.detail)
            .unwrap()
            .unwrap()
        }
        assert_eq!(nested(&pool, 3), "d<d<d<d>>>");
    }

    /// A host that panics is answered as one that could not answer, and the request's answer is
    /// that panic.
    #[test]
    fn a_host_that_panics_is_the_requests_fault() {
        let pool = pool(2);
        let mut host = |_: String| -> Result<String, String> { panic!("the host broke") };
        let mut told = None;
        let judged = judged_in(&pool, &mut host, |asked: &mut HostFn<'_>| {
            told = Some(asked("a".into()));
            Ok(())
        });
        assert_eq!(
            judged.err().map(|c| c.detail).as_deref(),
            Some("the host broke")
        );
        assert_eq!(
            told,
            Some(Err("the host panicked: the host broke".to_string()))
        );
    }
}
