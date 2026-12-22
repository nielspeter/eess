//! A request with a host, judged on another thread while the host's functions run on the calling
//! thread (finding 4522, ADR-025 clause 15).
//!
//! A host's functions (Node's, a test's closure, a pytest test's) run only on the thread that called
//! the seam. A request is judged on another for one of two reasons: its parallel loops belong in the
//! handle's pool, where judged on the calling thread they ran in rayon's global pool, whose size is
//! the host's (the machine's cores), and the project read pool took that size too ([`judged_in`]);
//! or its thread must take no other request while it waits, or needs a stack of a size its engine
//! knows ([`judged_on`]: Python's requests, and eess-py's from any host). Each call the request makes to the host is handed to the calling
//! thread, which answers it and hands the answer back. The calling thread does nothing else
//! meanwhile, as before.
//!
//! While a thread of the pool waits for an answer it takes the pool's other work: a host function
//! may judge on another handle meanwhile (eess does, a handle per depth), and that request is
//! judged in the same pool, whose every thread may be waiting for an answer. The request it takes
//! runs on top of the one that waits, which goes on only when that has ended, its host's answer there
//! or not: so a host whose threads wait for each other is judged on a thread of its own
//! (`Waits::Apart`).
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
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
    let (asking, answering) = line();
    let mut judged: Option<Result<T, Caught>> = None;
    let mut panicked: Option<Caught> = None;
    pool.in_place_scope(|scope| {
        let judged = &mut judged;
        scope.spawn(move |_| *judged = Some(asking.judged(judge)));
        panicked = answering.until_judged(host);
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

/// `judge(host)` on the thread `thread` starts, which this one waits for, every call to `host`
/// answered here as [`judged_in`] answers it; with no `host`, `judge` is given none. A panic of
/// `judge` is the request's, silent. `Err`: the thread could not be started.
pub(crate) fn judged_on<T: Send>(
    thread: std::thread::Builder,
    host: Option<&mut HostFn<'_>>,
    judge: impl FnOnce(Option<&mut HostFn<'_>>) -> T + Send,
) -> std::io::Result<Result<T, Caught>> {
    std::thread::scope(|scope| {
        let Some(host) = host else {
            let started = thread.spawn_scoped(scope, || quiet::guarded(|| judge(None)))?;
            return Ok(joined(started));
        };
        let (asking, answering) = line();
        let started = thread.spawn_scoped(scope, move || {
            asking.judged(|asked| quiet::guarded(|| judge(Some(asked))))
        })?;
        let panicked = answering.until_judged(host);
        let judged = joined(started);
        Ok(panicked.map_or(judged, Err))
    })
}

/// What a thread that caught its own panics ended with: it ends in one only if the hook panicked.
fn joined<T>(started: std::thread::ScopedJoinHandle<'_, Result<T, Caught>>) -> Result<T, Caught> {
    started
        .join()
        .unwrap_or_else(|payload| std::panic::resume_unwind(payload))
}

/// The two ends of a request's calls: the judging thread's and the calling thread's.
fn line() -> (Asking, Answering) {
    let (up, calls) = mpsc::channel();
    let (answer, answers) = mpsc::channel();
    (Asking { up, answers }, Answering { calls, answer })
}

/// The judging thread's end.
struct Asking {
    up: Sender<Up>,
    answers: Receiver<Result<String, String>>,
}

impl Asking {
    /// `judge` given a host that asks the calling thread, which is told when it is done.
    fn judged<T>(self, judge: impl FnOnce(&mut HostFn<'_>) -> T) -> T {
        let judged = judge(&mut |text: String| {
            self.up.send(Up::Call(text)).map_err(|_| GONE.to_string())?;
            waited(&self.answers)
        });
        let _ = self.up.send(Up::Done);
        judged
    }
}

/// The calling thread's end.
struct Answering {
    calls: Receiver<Up>,
    answer: Sender<Result<String, String>>,
}

impl Answering {
    /// Every call answered by `host` on this thread, until the request is judged, or its thread
    /// ended without saying so (then every sender is dropped and the calls end). The first panic of
    /// `host`, if it had one.
    fn until_judged(self, host: &mut HostFn<'_>) -> Option<Caught> {
        let mut panicked: Option<Caught> = None;
        // A call with views: what the project's read and the views' writing freed is given back
        // before the host's function runs, the moment its process peaks (finding 4610).
        let mut host = trim::before_large_calls(host);
        for said in self.calls.iter() {
            let Up::Call(text) = said else { break };
            let given = quiet::guarded(|| host(text)).unwrap_or_else(|caught| {
                let why = Err(format!("the host panicked: {}", caught.detail));
                panicked.get_or_insert(caught);
                why
            });
            if self.answer.send(given).is_err() {
                break;
            }
        }
        panicked
    }
}

/// The host's answer, the pool's other work taken while it is not there; a thread that is not the
/// pool's has none to take, and sleeps until it is.
fn waited(answers: &Receiver<Result<String, String>>) -> Result<String, String> {
    loop {
        match answers.try_recv() {
            Ok(given) => return given,
            Err(TryRecvError::Disconnected) => return Err(GONE.to_string()),
            Err(TryRecvError::Empty) => {}
        }
        match rayon::yield_now() {
            Some(rayon::Yield::Executed) => {}
            Some(rayon::Yield::Idle) => match answers.recv_timeout(POLL) {
                Ok(given) => return given,
                Err(RecvTimeoutError::Disconnected) => return Err(GONE.to_string()),
                Err(RecvTimeoutError::Timeout) => {}
            },
            None => return answers.recv().unwrap_or_else(|_| Err(GONE.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host that runs on this thread alone.
    fn here() -> impl FnMut(String) -> Result<String, String> {
        let here = std::thread::current().id();
        move |text: String| {
            assert_eq!(std::thread::current().id(), here, "the host runs here");
            Ok(format!("{text}!"))
        }
    }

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
        let mut host = here();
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

    /// A request judged on a thread of its own: on that thread, with the stack it was given, the
    /// host called here, its answers in order; with no host, the request is given none.
    #[test]
    fn the_request_is_judged_on_its_own_thread_and_the_host_called_here() {
        let own = || {
            std::thread::Builder::new()
                .name("own".into())
                .stack_size(3 << 20)
        };
        let mut host = here();
        let judged = judged_on(own(), Some(&mut host), |asked| {
            assert_eq!(std::thread::current().name(), Some("own"));
            asked.map(|asked| [asked("a".into()), asked("b".into())])
        });
        let said = judged.unwrap().map_err(|c| c.detail).unwrap();
        assert_eq!(said, Some([Ok("a!".into()), Ok("b!".into())]));
        let alone = judged_on(own(), None, |asked| asked.is_none()).unwrap();
        assert_eq!(alone.map_err(|c| c.detail), Ok(true));
    }

    /// The request's own panic, and its host's, is the request's fault with where it happened: the
    /// host's is what the calls before the end are answered with, and the first is kept.
    #[test]
    fn a_panic_of_the_thread_or_of_its_host_is_the_requests_fault() {
        let thread = std::thread::Builder::new;
        let broke = judged_on(thread(), None, |_| -> () { panic!("the engine broke") });
        let caught = broke.unwrap().err().unwrap();
        assert_eq!(caught.detail, "the engine broke");
        assert!(caught.at.is_some_and(|at| at.contains("relay.rs")));
        let mut calls = 0;
        let mut host = |_: String| -> Result<String, String> {
            calls += 1;
            panic!("the host broke, {calls}")
        };
        let mut told = Vec::new();
        let judged = judged_on(thread(), Some(&mut host), |asked| {
            let asked = asked.unwrap();
            told = vec![asked("a".into()), asked("b".into())];
        });
        assert_eq!(
            judged.unwrap().err().map(|c| c.detail).as_deref(),
            Some("the host broke, 1")
        );
        assert_eq!(
            told,
            [1, 2].map(|n| Err(format!("the host panicked: the host broke, {n}")))
        );
    }
}
