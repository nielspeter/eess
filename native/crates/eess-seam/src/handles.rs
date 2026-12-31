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
//! one more. While a handle is judging outside any function, a request waits for it. That one goes
//! on by itself, to its end or to a function, for nothing is judged on top of it: a request with a
//! host is judged on no thread of the pool here ([`Waits::Apart`]). So a thread that was already
//! waiting when the function that waits for it began is judged too.
//!
//! One thread's requests are at most [`DEEPEST`] deep inside one another's functions, and one more is
//! refused by name: each takes of that thread's stack, which a recursion without an end would run
//! through, and the process would end.
//!
//! The price is that each handle keeps its own: the second reads a project the first has read. The
//! handles are kept, as the depths' are, so it is paid once a handle.
//!
//! What it cannot do, and Node's host can, since a caller here does not say which handle it means:
//!
//! 1. Keep what belongs together on one handle. What a request loads by name (eess-md's `corpus`) is
//!    held by the handle that answered it. A request that names it and reaches another is refused by
//!    name where that one never held it, and judged on what it held then where it did, which may be
//!    older than what was loaded last. Node's host reads a corpus with the handle that holds it.
//! 2. Keep the run's reporting state on a handle of its own, as `reporterHandle()` does there: what
//!    is recorded while a function runs is not in the state read outside it.
//!
//! Each is owed to the first task that needs it (plan 0686: 82 and 99). With the two, these handles
//! do all that Node's do, and one of the two ways should go.
//!
//! A handle whose engine faulted has a new one before the next request has it, as Node's host drops
//! its own (`dropFaulted`): what a panic left half-written is read by nobody, and one request's fault
//! is not the next one's (bug 0886). What the engine held goes with it, the run's reporting state too.
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use crate::{Declined, Engine, HostFn, Judging, Waits};

/// How deep one thread's requests may be inside one another's functions. Each takes of the thread's
/// stack: at most 34 kB, a rule of eess-md's judged on it and a Python function of one line (release,
/// 2026-12-22). The smallest stack known of a host's threads is 1 MB (Python's in its Alpine images,
/// which no library is built for yet): 31 such requests ran through one, and so many leave the last
/// half of it.
const DEEPEST: usize = 16;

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

/// The handles a host has as one: [`Engine`]'s doors, a request that a function of the host makes
/// judged on a handle of its own.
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
        if Judging::depth() >= DEEPEST {
            return Declined::HandleAlreadyJudging.answer(format!(
                "this thread's requests are {DEEPEST} deep inside one another's functions, the most \
                 that are judged: a function that judges the rule it is a function of never ends"
            ));
        }
        let held = self.held();
        let Some(host) = host else {
            return held.engine.judged(request, texts, None, Waits::Apart);
        };
        let mut asked = |call: String| {
            let _asking = held.asking();
            host(call)
        };
        held.engine
            .judged(request, texts, Some(&mut asked), Waits::Apart)
    }

    /// Every handle forgets what it keeps ([`Engine::clear`]): one that a request holds, when that
    /// is judged, and before another has it. So it waits for no request, and may be asked by a
    /// function of the host.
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

    /// The handle `at` made free, with a new engine where its own faulted; not where it was asked to
    /// forget, which is its holder's to do.
    fn freed(&self, at: usize, faulted: bool) -> bool {
        let handle = &mut self.lock()[at];
        if faulted {
            *handle = Handle::new(handle.engine.beside());
        } else if std::mem::take(&mut handle.forget) {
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
        let faulted = self.engine.faulted();
        // Free in the same step as nothing is left to forget, so none asked for meanwhile is lost.
        while !self.of.freed(self.at, faulted) {
            // Refused only from inside a request of this handle, and that is judged.
            let _ = self.engine.clear();
            crate::trim::give_back();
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
    use crate::{Kept, Lazy};
    use serde_json::{Value, json};
    use std::sync::{OnceLock, mpsc};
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

    /// Handles that judge in a pool of `threads` threads, no other test's, which is built already or
    /// not: a request of eess-md's has its place in the pool once it is, and on the calling thread
    /// until then.
    fn handles_of(threads: usize, built: bool) -> Arc<Handles> {
        let pool: &'static Lazy = Box::leak(Box::new(Lazy {
            threads,
            built: OnceLock::new(),
        }));
        assert!(!built || pool.get().is_some());
        Arc::new(Handles::new(Engine {
            kept: Mutex::new(Kept::default()),
            own: Some(pool),
        }))
    }

    /// Handles whose pool is not built, and handles whose pool is: which of the two a test has must
    /// not turn on what the tests before it asked.
    fn both() -> [Arc<Handles>; 2] {
        [handles_of(2, false), handles_of(2, true)]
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
    /// the next that does, each judging in the pool of the first.
    #[test]
    fn a_request_inside_a_function_is_judged_on_another_handle() {
        for handles in [handles_of(3, false), handles_of(3, true)] {
            let (alone, nested, threads) = within(move || {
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
                let threads: Vec<usize> =
                    handles.lock().iter().map(|h| h.engine.threads()).collect();
                (alone, nested, threads)
            });
            assert_eq!(alone["judged"], true, "{alone}");
            assert_eq!(nested, [alone.clone(), alone]);
            assert_eq!(threads, [3, 3, 3]);
        }
    }

    /// A function that starts a thread which judges, and waits for it, is answered.
    #[test]
    fn a_thread_a_function_waits_for_is_judged_on_another_handle() {
        for handles in both() {
            let said = within(move || {
                rule(&handles, &mut || {
                    let started = Arc::clone(&handles);
                    let inner = std::thread::spawn(move || rule(&started, &mut || {}));
                    assert_eq!(inner.join().unwrap()["judged"], true);
                })
            });
            assert_eq!(said["judged"], true, "{said}");
        }
    }

    /// Two threads whose functions each judge are both answered, where the second is asked while the
    /// first waits for its function, in a pool of one thread: were it judged on top of the first, on
    /// that thread, the first could not go on, and the second's function would wait for its handle.
    #[test]
    fn two_threads_whose_functions_judge_are_both_answered() {
        let handles = handles_of(1, true);
        let (first, second) = (Arc::clone(&handles), Arc::clone(&handles));
        let (begun, began) = mpsc::channel();
        let (go, gone) = mpsc::channel();
        let (done, ended) = mpsc::channel();
        let also = done.clone();
        std::thread::spawn(move || {
            also.send(rule(&first, &mut || {
                go.send(()).unwrap();
                began.recv().unwrap();
            }))
        });
        std::thread::spawn(move || {
            gone.recv().unwrap();
            done.send(rule(&second, &mut || {
                begun.send(()).unwrap();
                // The first's function has answered.
                while second.lock()[0].doing == Doing::Asking {
                    std::thread::yield_now();
                }
                assert_eq!(rule(&second, &mut || {})["judged"], true);
            }))
        });
        goes_on(&ended);
        goes_on(&ended);
    }

    /// A function that judges its own rule without an end is refused by name at [`DEEPEST`], and the
    /// handles answer after.
    #[test]
    fn a_recursion_without_an_end_is_refused_by_name() {
        /// What the innermost request is answered, where each function asks for one more; ended by
        /// itself where nothing refuses it.
        fn innermost(handles: &Handles, asked: &mut usize) -> Value {
            *asked += 1;
            if *asked > 2 * DEEPEST {
                return Value::Null;
            }
            let mut inner = None;
            let said = rule(handles, &mut || inner = Some(innermost(handles, asked)));
            inner.unwrap_or(said)
        }
        for handles in both() {
            let asks = Arc::clone(&handles);
            let (said, asked, after) = within(move || {
                // With the room a debug build's frames take.
                let roomy = std::thread::Builder::new().stack_size(16 << 20);
                let asking = roomy.spawn(move || {
                    let mut asked = 0;
                    let said = innermost(&asks, &mut asked);
                    (said, asked, rule(&asks, &mut || {}))
                });
                asking.unwrap().join().unwrap()
            });
            assert_eq!(said["declined"], "handle-already-judging", "{said}");
            assert_eq!((asked, handles.lock().len()), (DEEPEST + 1, DEEPEST));
            assert_eq!(after["judged"], true, "{after}");
        }
    }

    /// How deep a request is asked is its own thread's: more threads than [`DEEPEST`], all inside
    /// functions at once, are each judged.
    #[test]
    fn threads_inside_functions_at_once_are_each_judged() {
        let request = json!({
            "version": "eess-plan/1", "dialect": "eess", "op": "rule", "cwd": "/", "plan": {
                "kind": "rule", "class": "Rules", "describe": { "rule": "r", "id": "r" }, "id": "r",
                "hooks": [], "elements": 1, "predicates": [], "misplaced": [], "reachedShould": true,
                "conditions": [{ "description": "not exist", "cardinality": true }],
            },
        })
        .to_string();
        let handles = handles_of(2, true);
        let all = Arc::new(std::sync::Barrier::new(DEEPEST + 4));
        let (done, ended) = mpsc::channel();
        for _ in 0..DEEPEST + 4 {
            let (request, handles) = (request.clone(), Arc::clone(&handles));
            let (all, done) = (Arc::clone(&all), done.clone());
            std::thread::spawn(move || {
                let mut asked = |_: String| {
                    all.wait();
                    Ok(json!({ "admitted": [], "undecided": [] }).to_string())
                };
                done.send(judged(&handles.judge(&request, None, Some(&mut asked))))
            });
        }
        (0..DEEPEST + 4).for_each(|_| goes_on(&ended));
    }

    /// A request of an engine that never judges in parallel asks for no pool, however it is written:
    /// Python's `json.dumps` writes a space where Node's `JSON.stringify` writes none.
    #[test]
    fn a_request_of_an_engine_of_one_thread_builds_no_pool() {
        for dialect in ["eess", "eess-gherkin", "eess-mermaid", "eess-py"] {
            let handles = handles_of(2, false);
            let written = format!(
                r#"{{"version": "eess-plan/1", "dialect": "{dialect}", "op": "call", "cwd": "/"}}"#
            );
            let said = handles.judge(&written, None, None);
            let pool = handles.lock()[0].engine.own.unwrap();
            assert!(pool.built.get().is_none(), "{dialect}: {said}");
        }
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
        for handles in both() {
            let first = handles.held();
            let ended = waiting(&handles);
            let asking = first.asking();
            goes_on(&ended);
            drop(asking);
        }
    }

    /// A handle whose function has answered is judging again: a request waits for it, and goes on when
    /// it is free.
    #[test]
    fn a_request_waits_for_a_handle_that_judges_and_goes_on_when_it_is_free() {
        for handles in both() {
            let first = handles.held();
            drop(first.asking());
            let ended = waiting(&handles);
            drop(first);
            goes_on(&ended);
            assert_eq!(handles.lock().len(), 1, "no handle was made for it");
        }
    }

    /// A handle asked to forget inside a function of the request it judges answers that request, and
    /// has forgotten before the next; a free one has at once.
    #[test]
    fn a_handle_asked_to_forget_while_it_judges_forgets_before_the_next_request() {
        for handles in both() {
            let (during, after, free) = within(move || {
                let during = rule(&handles, &mut || handles.clear());
                let (corpus, rule) = requests();
                let again =
                    || judged(&handles.judge(&rule, None, Some(&mut |c: String| notes(&c))));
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
    }

    /// A panic is its own request's fault: the next is judged as if there had been none, by a new
    /// engine in the faulted one's place, which has nothing of what that one held.
    #[test]
    fn a_fault_is_its_own_requests() {
        for handles in both() {
            let (alone, fault, without, next, threads) = within(move || {
                let alone = rule(&handles, &mut || {});
                let fault = rule(&handles, &mut || panic!("the function broke"));
                let without = judged(&handles.judge(&requests().1, None, None));
                let next = rule(&handles, &mut || {});
                let threads: Vec<usize> =
                    handles.lock().iter().map(|h| h.engine.threads()).collect();
                (alone, fault, without, next, threads)
            });
            assert_eq!(fault["fault"], "panic", "{fault}");
            assert_eq!(fault["detail"], "the function broke", "{fault}");
            // The corpus went with the engine that held it: said, and never judged as an empty one.
            assert_ne!(without["judged"], true, "{without}");
            assert!(without.get("fault").is_none(), "{without}");
            assert_eq!(next, alone);
            assert_eq!(threads, [2]);
        }
    }

    /// The kernel's own operation, in the folder every test has.
    fn kernel(handles: &Handles, more: Value) -> Value {
        let mut request = json!({ "version": "eess-plan/1", "dialect": "eess", "cwd": "/" });
        for (key, value) in more.as_object().into_iter().flatten() {
            request[key] = value.clone();
        }
        judged(&handles.judge(&request.to_string(), None, None))
    }

    /// The handle that ends the rules of a Python run (`eess._engine`): after a fault it reports the
    /// next one, and what the run had counted went with the engine that faulted, as eess says.
    #[test]
    fn a_run_after_a_fault_is_reported_and_counted_anew() {
        for handles in both() {
            let waived =
                json!({ "op": "state", "record": [{ "ruleId": "a/b", "file": "/t/a.md" }] });
            let counted = kernel(&handles, waived);
            assert_eq!(
                counted["suppressions"].as_array().map(Vec::len),
                Some(1),
                "{counted}"
            );
            let planted = json!({ "version": "eess-plan/1", "dialect": "eess-seam", "op": "panic", "cwd": "/" });
            let fault = judged(&handles.judge(&planted.to_string(), None, None));
            assert_eq!(fault["fault"], "panic", "{fault}");
            let ended = kernel(
                &handles,
                json!({ "op": "terminal", "terminal": "violations", "env": {}, "rule": { "id": "a/b" },
                    "receipt": { "violations": [], "evidence": { "examined": 1 } } }),
            );
            assert_eq!(ended["result"]["evidence"]["examined"], 1, "{ended}");
            let after = kernel(&handles, json!({ "op": "state", "read": true }));
            assert_eq!(after["suppressions"], json!([]), "{after}");
        }
    }

    /// What a rule's comments waived, taken in from a terminal judged apart, tells the run which waivers are in use
    /// (ADR-028 clause 7): another rule's finding that one of them waives nothing is dropped at the run's end, and stays
    /// where no waiver is said to have made the suppression. A waiver that is not one is refused.
    #[test]
    fn a_waiver_spent_in_a_terminal_apart_is_in_use_at_the_end_of_the_run() {
        let stale = json!({ "rule": "a/b", "ruleId": "a/b", "element": "a/b@/t/a.ts:1", "file": "/t/a.ts", "line": 1,
            "message": "This waiver waives nothing: 'a/b' has no finding on the line under it.",
            "severity": "error", "bypassFilters": true });
        for (waivers, thrown) in [
            (json!([["a/b", 1]]), 0),
            (json!([["a/b", 2]]), 1),
            (json!([]), 1),
        ] {
            for handles in both() {
                let spent = json!({ "ruleId": "a/b", "file": "/t/a.ts", "waivers": waivers });
                let counted = kernel(&handles, json!({ "op": "state", "record": [spent] }));
                // What the run says of a suppression is as it was: the waivers are not in it.
                assert_eq!(
                    counted["suppressions"],
                    json!([{ "ruleId": "a/b", "file": "/t/a.ts" }]),
                    "{counted}"
                );
                let ended = kernel(
                    &handles,
                    json!({ "op": "run", "run": "checkAll", "env": {}, "aggregating": false,
                    "receipt": { "violations": [stale], "evidence": { "examined": 1 } } }),
                );
                let left = ended["threw"]["violations"].as_array().map_or(0, Vec::len);
                assert_eq!(left, thrown, "{waivers}: {ended}");
                let refused = kernel(
                    &handles,
                    json!({ "op": "state", "record": [{ "ruleId": "a/b", "file": "/t/a.ts", "waivers": 1 }] }),
                );
                assert_ne!(refused["judged"], true, "{refused}");
            }
        }
    }

    /// The same of an entry of `.excluding()` a rule judged apart used (`excluded`): another rule's finding that it matches
    /// nothing is dropped at the run's end, the run counts no comment for it, and one that is none is refused.
    #[test]
    fn an_exclusion_used_in_a_terminal_apart_is_in_use_at_the_end_of_the_run() {
        let unused = json!({ "rule": "a/b", "ruleId": "a/b", "element": "'x'", "file": "", "line": 0,
            "message": "This exclusion excludes nothing: 'x' matches no finding of 'a/b'.", "bypassFilters": true });
        for (entry, thrown) in [("'x'", 0), ("'y'", 1)] {
            for handles in both() {
                let used = json!({ "ruleId": "a/b", "excluded": entry });
                let counted = kernel(&handles, json!({ "op": "state", "record": [used] }));
                assert_eq!(counted["suppressions"], json!([]), "{counted}");
                let ended = kernel(
                    &handles,
                    json!({ "op": "run", "run": "checkAll", "env": {}, "aggregating": false,
                    "receipt": { "violations": [unused], "evidence": { "examined": 1 } } }),
                );
                let left = ended["threw"]["violations"].as_array().map_or(0, Vec::len);
                assert_eq!(left, thrown, "{entry}: {ended}");
                let none = json!({ "ruleId": "a/b", "excluded": 1 });
                let refused = kernel(&handles, json!({ "op": "state", "record": [none] }));
                assert_ne!(refused["judged"], true, "{refused}");
            }
        }
    }

    /// eess-mermaid's run begins one, as every command does: under `check --watch` one process holds many, and an entry of
    /// `.excluding()` or a comment that a rule of an earlier run used is not in use in the next for that.
    #[test]
    fn a_run_of_eess_mermaids_forgets_what_an_earlier_run_used() {
        let of = |element: &str, file: &str, line: u32, message: &str| {
            json!({ "rule": "a/b", "ruleId": "a/b", "element": element, "file": file, "line": line,
                "message": message, "severity": "error", "bypassFilters": true })
        };
        let unused = of(
            "'x'",
            "",
            0,
            "This exclusion excludes nothing: 'x' matches no finding of 'a/b'.",
        );
        let stale = of(
            "a/b@/t/a.mmd:1",
            "/t/a.mmd",
            1,
            "This waiver waives nothing: 'a/b' has no finding on the line under it.",
        );
        for handles in both() {
            let run = |used: &Value| {
                let ask = |mut more: Value| {
                    more["op"] = json!("run");
                    more["run"] = json!("eess-mermaid");
                    more["format"] = json!("terminal");
                    kernel(&handles, more)
                };
                ask(json!({ "begin": true }));
                kernel(&handles, json!({ "op": "state", "record": used }));
                for found in [&unused, &stale] {
                    let receipt = json!({ "violations": [found], "evidence": { "examined": 1 } });
                    ask(json!({ "file": "/a.rules.ts", "receipt": receipt }));
                }
                ask(json!({ "finish": { "files": 1, "started": 0 } }))["count"].clone()
            };
            let used = json!([
                { "ruleId": "a/b", "excluded": "'x'" },
                { "ruleId": "a/b", "file": "/t/a.mmd", "waivers": [["a/b", 1]] }
            ]);
            assert_eq!(run(&used), 0);
            assert_eq!(run(&json!([])), 2);
            assert_eq!(run(&used), 0);
        }
    }

    /// ADR-028 clause 7 at the two calls that see several rules' findings and end no run: `collectViolations`' fold keeps, by
    /// its place, all but a waiver a rule of the run spent, or one of an id of which a rule did not judge; and what
    /// `dispatchRule` writes of a `'warn'` rule leaves such a waiver to the preset's end, whose finding it keeps.
    #[test]
    fn a_door_that_ends_no_run_folds_and_a_warning_rule_leaves_the_waiver_to_the_presets_end() {
        let stale = |line: u32| {
            json!({ "rule": "a/b", "ruleId": "a/b", "element": format!("a/b@/t/a.ts:{line}"), "file": "/t/a.ts", "line": line,
                "message": "This waiver waives nothing: 'a/b' has no finding on the line under it.",
                "severity": "error", "bypassFilters": true })
        };
        let cause = |id: &str| {
            json!({ "rule": id, "ruleId": id, "element": id, "file": "", "line": 0,
                "message": "the selector matched nothing", "bypassFilters": true })
        };
        for handles in both() {
            let call = |function: &str, given: Vec<Value>| {
                let asked = json!({ "op": "call", "function": function, "args": [given] });
                kernel(&handles, asked)
            };
            let kept = |given: Vec<Value>| call("withoutWaiversInUse", given)["value"].clone();
            assert_eq!(kept(vec![stale(1), cause("other")]), json!([0, 1]));
            assert_eq!(kept(vec![stale(1), cause("a/b")]), json!([1]));
            let spent = json!({ "ruleId": "a/b", "file": "/t/a.ts", "waivers": [["a/b", 1]] });
            kernel(&handles, json!({ "op": "state", "record": [spent] }));
            assert_eq!(kept(vec![stale(1), stale(4)]), json!([1]));
            let warned = call("dispatchRule.warn", vec![stale(1), cause("a/b")]);
            assert_eq!(warned["value"]["kept"], json!([0, 1]), "{warned}");
            let written = warned["writes"].to_string();
            assert!(
                written.contains("the selector matched nothing")
                    && !written.contains("waives nothing"),
                "{written}"
            );
        }
    }

    /// What another handle holds stays where one faults.
    #[test]
    fn a_fault_takes_nothing_from_another_handle() {
        for handles in both() {
            let (outer, held) = within(move || {
                let outer = rule(&handles, &mut || {
                    let inner = rule(&handles, &mut || panic!("the inner one broke"));
                    assert_eq!(inner["fault"], "panic", "{inner}");
                });
                let held = judged(&handles.judge(
                    &requests().1,
                    None,
                    Some(&mut |call: String| notes(&call)),
                ));
                (outer, held)
            });
            assert_eq!(outer["judged"], true, "{outer}");
            assert_eq!(held, outer);
        }
    }
}
