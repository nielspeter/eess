//! One handle to its host, several within: a request is judged on one that no request holds while a
//! host's function runs (plan 0686, task 84).
//!
//! A handle is held by the request it judges, the host's functions it calls included. A function
//! that judges on the same handle would wait for itself: on its own thread the handle refuses it by
//! name, and from a thread the function starts and waits for, neither would ever end (measured,
//! spike 0875). Whether a thread was started by the function cannot be told, so refusing every
//! thread's request meanwhile would turn an innocent rule red as its timing had it.
//!
//! eess's Node host keeps a handle for each depth of host calls (`packages/core/src/native-seam.ts`),
//! which is enough on one thread. Here is the same for every thread of a process: a request is
//! judged on the first handle that is free, and where each one is inside a function of the host, on
//! one more. It waits only while a handle is judging outside any function, which ends, or comes to
//! one, by itself. So a thread that was already waiting when the function that waits for it began is
//! judged too.
//!
//! The price is that each handle keeps its own: the second reads a project the first has read. The
//! handles are kept, as the depths' are, so it is paid once. What a request loads by name (eess-md's
//! `corpus`) is held by the handle that answered it: a request made inside a function loads it again.
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use crate::{Engine, HostFn};

/// What a handle is doing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Doing {
    /// Nothing: the next request may have it.
    Nothing,
    /// Judging, or being cleared.
    Judging,
    /// Waiting for a function of the host to answer.
    Asking,
}

struct Handle {
    engine: Arc<Engine>,
    doing: Doing,
    /// Asked to forget what it keeps while a request held it: done when the request is judged.
    forget: bool,
}

impl Handle {
    fn new(engine: Engine) -> Handle {
        Handle {
            engine: Arc::new(engine),
            doing: Doing::Nothing,
            forget: false,
        }
    }
}

/// The handles a host has as one: [`Engine`]'s doors, none of which waits for itself.
pub struct Handles {
    /// Never empty: the first is made with it.
    handles: Mutex<Vec<Handle>>,
    /// Told when a handle becomes free, and when one comes to a function of the host.
    changed: Condvar,
    threads: usize,
}

impl Handles {
    /// The first is `engine`; the others judge on as many threads, in the same pool.
    pub fn new(engine: Engine) -> Handles {
        Handles {
            threads: engine.threads(),
            handles: Mutex::new(vec![Handle::new(engine)]),
            changed: Condvar::new(),
        }
    }

    /// How many threads each judges on.
    pub fn threads(&self) -> usize {
        self.threads
    }

    /// [`Engine::judge`] and its three siblings: `texts` beside the request, and the `host` its
    /// functions are called by, where it has them.
    pub fn judge(
        &self,
        request: &str,
        texts: Option<Vec<String>>,
        host: Option<&mut HostFn<'_>>,
    ) -> String {
        let held = self.held();
        let Some(host) = host else {
            return held.engine.judged(request, texts, None);
        };
        let mut asked = |call: String| {
            let _asking = held.asking();
            host(call)
        };
        held.engine.judged(request, texts, Some(&mut asked))
    }

    /// Every handle forgets what it keeps ([`Engine::clear`]): one that a request holds, when that
    /// is judged, and before another has it. So it never waits, and may be asked by a function of
    /// the host.
    pub fn clear(&self) {
        let free: Vec<Held<'_>> = {
            let mut handles = self.lock();
            let free = |handle: &Handle| handle.doing == Doing::Nothing;
            let at: Vec<usize> = (0..handles.len()).filter(|i| free(&handles[*i])).collect();
            for handle in handles.iter_mut() {
                handle.forget = true;
            }
            at.into_iter()
                .map(|at| self.hold(&mut handles, at))
                .collect()
        };
        drop(free);
    }

    /// The first free handle, held; one more where every one waits for a function of the host.
    fn held(&self) -> Held<'_> {
        let mut handles = self.lock();
        loop {
            if let Some(at) = handles.iter().position(|h| h.doing == Doing::Nothing) {
                return self.hold(&mut handles, at);
            }
            if handles.iter().all(|h| h.doing == Doing::Asking) {
                let beside = handles[0].engine.beside();
                handles.push(Handle::new(beside));
                continue;
            }
            handles = self
                .changed
                .wait(handles)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn hold(&self, handles: &mut [Handle], at: usize) -> Held<'_> {
        handles[at].doing = Doing::Judging;
        Held {
            of: self,
            at,
            engine: Arc::clone(&handles[at].engine),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Handle>> {
        self.handles.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn says(&self, at: usize, doing: Doing) {
        self.lock()[at].doing = doing;
        self.changed.notify_all();
    }

    /// The handle `at` made free; not where it was asked to forget, which is its holder's to do.
    fn freed(&self, at: usize) -> bool {
        let handle = &mut self.lock()[at];
        if std::mem::take(&mut handle.forget) {
            return false;
        }
        handle.doing = Doing::Nothing;
        self.changed.notify_all();
        true
    }
}

/// A handle a request holds: free again when dropped, also on unwind.
struct Held<'h> {
    of: &'h Handles,
    at: usize,
    engine: Arc<Engine>,
}

impl Held<'_> {
    /// Inside a function of the host until what is answered is dropped, also on unwind.
    fn asking(&self) -> Asking<'_> {
        self.of.says(self.at, Doing::Asking);
        Asking(self)
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        // Free in the same step as nothing is left to forget, so none asked for meanwhile is lost.
        while !self.of.freed(self.at) {
            // Refused only from inside a request of this handle, and that is judged.
            let _ = self.engine.clear();
        }
    }
}

struct Asking<'h>(&'h Held<'h>);

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        self.0.of.says(self.0.at, Doing::Judging);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::sync::mpsc;
    use std::time::Duration;

    /// What `work` answers, or a failure where it does not within a bound of time: a request that
    /// waits for itself would never end.
    fn within<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
        let (done, ended) = mpsc::channel();
        std::thread::spawn(move || done.send(work()));
        ended
            .recv_timeout(Duration::from_secs(60))
            .expect("it ends")
    }

    fn cases() -> Value {
        serde_json::from_str(include_str!("../tests/seam/host-callback.json")).unwrap()
    }

    /// eess-md's corpus of the recorded host calls, and its first rule, whose predicate is the host's.
    fn requests() -> (String, String) {
        let cases = cases();
        (
            cases["corpus"].to_string(),
            cases["cases"][0]["request"].to_string(),
        )
    }

    /// The first rule's predicate: the notes.
    fn notes(call: &str) -> Result<String, String> {
        let call: Value = serde_json::from_str(call).map_err(|e| e.to_string())?;
        let is_a_note = |e: &Value| e.as_str().is_some_and(|e| e.starts_with("notes/"));
        let values: Vec<bool> = call["elements"]
            .as_array()
            .map(|all| all.iter().map(is_a_note).collect())
            .unwrap_or_default();
        Ok(json!({ "values": values }).to_string())
    }

    /// What was judged, without how long it took: the answer's own text read, or why it was not.
    fn judged(answer: &str) -> Value {
        let answer: Value = serde_json::from_str(answer).unwrap();
        let Some(said) = answer["stdout"].as_str() else {
            return answer;
        };
        let mut said: Value = serde_json::from_str(said).unwrap();
        said.as_object_mut().unwrap().remove("ms");
        said
    }

    fn handles() -> Arc<Handles> {
        Arc::new(Handles::new(Engine::new()))
    }

    /// The corpus loaded and its rule judged, `meanwhile` run inside the host's function.
    fn rule(handles: &Handles, meanwhile: &mut dyn FnMut()) -> Value {
        let (corpus, rule) = requests();
        handles.judge(&corpus, None, None);
        judged(&handles.judge(
            &rule,
            None,
            Some(&mut |call: String| {
                meanwhile();
                notes(&call)
            }),
        ))
    }

    /// A function that judges is answered on another handle, at each depth, and those are kept for
    /// the next that does.
    #[test]
    fn a_request_inside_a_function_is_judged_on_another_handle() {
        let (alone, nested, kept) = within(|| {
            let handles = handles();
            let alone = rule(&handles, &mut || {});
            let mut nested = Vec::new();
            for _ in 0..2 {
                nested.push(rule(&handles, &mut || {
                    let inner = rule(&handles, &mut || {
                        rule(&handles, &mut || {});
                    });
                    assert_eq!(inner["judged"], true, "{inner}");
                }));
            }
            let kept = handles.lock().len();
            (alone, nested, kept)
        });
        assert_eq!(alone["judged"], true, "{alone}");
        assert_eq!(nested, [alone.clone(), alone]);
        assert_eq!(kept, 3);
    }

    /// A function that starts a thread which judges, and waits for it, is answered.
    #[test]
    fn a_thread_a_function_waits_for_is_judged_on_another_handle() {
        let said = within(|| {
            let handles = handles();
            rule(&handles, &mut || {
                let started = Arc::clone(&handles);
                let inner = std::thread::spawn(move || rule(&started, &mut || {}));
                assert_eq!(inner.join().unwrap()["judged"], true);
            })
        });
        assert_eq!(said["judged"], true, "{said}");
    }

    /// The rule asked of `handles` on another thread, which waits, no handle made for it.
    fn waiting(handles: &Arc<Handles>) -> mpsc::Receiver<Value> {
        let (done, ended) = mpsc::channel();
        let asks = Arc::clone(handles);
        std::thread::spawn(move || done.send(rule(&asks, &mut || {})));
        assert!(ended.recv_timeout(Duration::from_millis(200)).is_err());
        assert_eq!(handles.lock().len(), 1);
        ended
    }

    fn goes_on(ended: &mpsc::Receiver<Value>) {
        let said = ended
            .recv_timeout(Duration::from_secs(60))
            .expect("it ends");
        assert_eq!(said["judged"], true, "{said}");
    }

    /// A request that waited for a handle which was judging goes on when that handle comes to a
    /// function of the host: the function may be waiting for it.
    #[test]
    fn a_request_already_waiting_goes_on_when_the_handle_comes_to_a_function() {
        let handles = handles();
        let first = handles.held();
        let ended = waiting(&handles);
        let asking = first.asking();
        goes_on(&ended);
        drop(asking);
    }

    /// A handle whose function has answered is judging again: a request waits for it, and goes on when
    /// it is free.
    #[test]
    fn a_request_waits_for_a_handle_that_judges_and_goes_on_when_it_is_free() {
        let handles = handles();
        let first = handles.held();
        drop(first.asking());
        let ended = waiting(&handles);
        drop(first);
        goes_on(&ended);
        assert_eq!(handles.lock().len(), 1, "no handle was made for it");
    }

    /// A handle asked to forget inside a function of the request it judges answers that request, and
    /// has forgotten before the next; a free one has at once.
    #[test]
    fn a_handle_asked_to_forget_while_it_judges_forgets_before_the_next_request() {
        let (during, after, free) = within(|| {
            let handles = handles();
            let during = rule(&handles, &mut || handles.clear());
            let (corpus, rule) = requests();
            let again = || judged(&handles.judge(&rule, None, Some(&mut |c: String| notes(&c))));
            let after = again();
            handles.judge(&corpus, None, None);
            assert_eq!(again()["judged"], true, "held again");
            handles.clear();
            (during, after, again())
        });
        assert_eq!(during["judged"], true, "{during}");
        assert_eq!(after["judged"], false, "{after}");
        assert_eq!(free, after);
    }

    /// A function that panics leaves its handle free: the next request is answered, by the fault that
    /// handle now has.
    #[test]
    fn a_function_that_panics_frees_its_handle() {
        let (said, kept) = within(|| {
            let handles = handles();
            rule(&handles, &mut || panic!("the function broke"));
            let said = judged(&handles.judge(&requests().1, None, None));
            let kept = handles.lock().len();
            (said, kept)
        });
        assert!(said.to_string().contains("the function broke"), "{said}");
        assert_eq!(kept, 1);
    }
}
