//! Where the engines' parallel parts run (ADR-025 clause 15, findings 5691, 6026 and 6036).
//!
//! A host library judges a request of eess-ts on the calling thread, and one of eess-md or
//! eess-crossvalidate until its handle's pool is built, and names that pool here ([`judging_in`]),
//! a pool that is built the first time a part has work for more than one thread ([`Lazy`]): a run
//! whose parts are all small starts no thread. Each parallel part ([`map`], [`map_owned`]) asks
//! for threads by its number of items, never by the machine's cores: fewer than two threads' worth
//! ([`PER_THREAD`]) run on the calling thread; more run in the named pool, split so that each
//! thread that takes some takes at least that many, and the others stay asleep and allocate
//! nothing (each thread that allocates holds an arena of glibc's, finding 6026). A part already
//! running on a pool's thread runs there, as rayon splits it; a command line, which names no pool,
//! runs in rayon's global pool, its own. Work handed on to run after a request answers
//! ([`spawn`]) and a part that starts threads of its own ([`threads_for`]) follow the same rule.
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

use rayon::prelude::*;

/// A pool a host library's handle judges in, as the library keeps it: built when first asked,
/// kept while the library is loaded.
pub trait Lazy: Sync {
    /// How many threads it has, built or not.
    fn threads(&self) -> usize;
    /// The pool, built when first asked; `None` when it cannot be built.
    fn pool(&self) -> Option<&rayon::ThreadPool>;
}

/// A pool a library keeps while it is loaded, its threads named `<name>-<n>` so a process's threads
/// say whose they are; `None` when it cannot be built. Every such pool is built here, so that
/// [`started`] knows of each.
pub fn kept(name: &'static str, threads: usize) -> Option<rayon::ThreadPool> {
    // Said before the first thread starts: a process forked meanwhile has a part of them at most.
    STARTED.store(true, Ordering::Release);
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .thread_name(move |i| format!("{name}-{i}"))
        .build()
        .ok()
}

/// Whether a pool was [`kept`], or a part ran where none is named ([`of_rayon`]): its threads stay. A
/// process forked from this one has the pool in its memory and none of its threads, so what is handed
/// to it there is never taken (bug 0887). Read without a lock: one that another thread held at the
/// fork is held in the child for ever.
pub fn started() -> bool {
    STARTED.load(Ordering::Acquire)
}

static STARTED: AtomicBool = AtomicBool::new(false);

/// No pool is named, so rayon's global one is asked: its threads stay as a kept one's do.
fn of_rayon() {
    STARTED.store(true, Ordering::Release);
}

/// A handle's pool, as the library names it to the parts of a request.
pub type Pool = &'static dyn Lazy;

/// How many items each thread of a part takes at least: a part of fewer than twice as many runs on
/// the calling thread. A file read or judged is tens of microseconds to a millisecond, so a thread
/// woken for fewer would cost about as much as it saves (finding 4597: a loaded machine delays
/// each wake-up by up to milliseconds).
pub const PER_THREAD: usize = 16;

std::thread_local! {
    /// The pool of the request this thread judges now, where it judges one outside a pool.
    static ASKED: Cell<Option<Pool>> = const { Cell::new(None) };
}

/// `judge()` on this thread, its parallel parts in `pool`. The pool named before is named again
/// when it ends, also on unwind: a host function may judge on another handle meanwhile.
pub fn judging_in<R>(pool: Pool, judge: impl FnOnce() -> R) -> R {
    /// The pool named before, named again when dropped.
    struct Restored(Option<Pool>);
    impl Drop for Restored {
        fn drop(&mut self) {
            ASKED.set(self.0);
        }
    }
    let _restored = Restored(ASKED.replace(Some(pool)));
    judge()
}

/// Whether this thread judges a request outside a pool, its parts asking the pool it names: where
/// eess-ts reads a project it asks for too (`eess_ts_native::loading::shared_of`).
pub fn named() -> bool {
    rayon::current_thread_index().is_none() && ASKED.get().is_some()
}

/// Where a part of `items` items runs.
enum Where {
    /// On this thread, one item after another.
    Here,
    /// Where this thread is: a pool's thread, or a command line's, whose parts run in rayon's
    /// global pool.
    Current,
    /// In this pool, each thread taking at least [`PER_THREAD`] items.
    In(&'static rayon::ThreadPool),
}

fn place(items: usize) -> Where {
    if rayon::current_thread_index().is_some() {
        return Where::Current;
    }
    match ASKED.get() {
        None => {
            of_rayon();
            Where::Current
        }
        Some(asked) if items < 2 * PER_THREAD || asked.threads() < 2 => Where::Here,
        Some(asked) => asked.pool().map_or(Where::Here, Where::In),
    }
}

/// `f` of each of `items`, in their order: a parallel part ([`place`]).
pub fn map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync + Send) -> Vec<R> {
    match place(items.len()) {
        Where::Here => items.iter().map(f).collect(),
        Where::Current => items.par_iter().map(f).collect(),
        Where::In(pool) => {
            pool.install(|| items.par_iter().with_min_len(PER_THREAD).map(f).collect())
        }
    }
}

/// [`map`] of items it takes.
pub fn map_owned<T: Send, R: Send>(items: Vec<T>, f: impl Fn(T) -> R + Sync + Send) -> Vec<R> {
    match place(items.len()) {
        Where::Here => items.into_iter().map(f).collect(),
        Where::Current => items.into_par_iter().map(f).collect(),
        Where::In(pool) => pool.install(|| {
            items
                .into_par_iter()
                .with_min_len(PER_THREAD)
                .map(f)
                .collect()
        }),
    }
}

/// `job`, over `items` items, handed on to run after the request that asks it answers: in the
/// named pool where it has work for more than one thread (built then); not at all where it has
/// less, its caller doing the work when it is asked for; on a pool's thread in that pool, and a
/// command line's in rayon's global pool, its own.
pub fn spawn(items: usize, job: impl FnOnce() + Send + 'static) {
    match place(items) {
        Where::Here => {}
        Where::Current => rayon::spawn(job),
        Where::In(pool) => pool.spawn(job),
    }
}

/// How many threads of its own a part of `items` items may start, where it cannot run on a pool's
/// (a thread of the pool waiting for its tasks may take up another that waits on the same lock):
/// one, the calling thread, where [`map`] would run it here; else one per [`PER_THREAD`] items,
/// at most the named pool's threads; on a pool's thread or a command line's, the current pool's.
pub fn threads_for(items: usize) -> usize {
    if rayon::current_thread_index().is_some() {
        return rayon::current_num_threads();
    }
    match ASKED.get() {
        None => {
            of_rayon();
            rayon::current_num_threads()
        }
        Some(_) if items < 2 * PER_THREAD => 1,
        Some(asked) => asked.threads().min(items / PER_THREAD).max(1),
    }
}

/// How many threads this thread's parallel parts may run on: the named pool's, else the current
/// one's.
pub fn threads() -> usize {
    if rayon::current_thread_index().is_some() {
        return rayon::current_num_threads();
    }
    match ASKED.get() {
        Some(asked) => asked.threads(),
        None => {
            of_rayon();
            rayon::current_num_threads()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A pool of a number of threads, counting how often it was asked to be built.
    struct Counted {
        threads: usize,
        built: OnceLock<Option<rayon::ThreadPool>>,
        asked: AtomicUsize,
    }

    impl Lazy for Counted {
        fn threads(&self) -> usize {
            self.threads
        }
        fn pool(&self) -> Option<&rayon::ThreadPool> {
            self.asked.fetch_add(1, Ordering::Relaxed);
            self.built
                .get_or_init(|| {
                    rayon::ThreadPoolBuilder::new()
                        .num_threads(self.threads)
                        .build()
                        .ok()
                })
                .as_ref()
        }
    }

    fn lazy(threads: usize) -> &'static Counted {
        Box::leak(Box::new(Counted {
            threads,
            built: OnceLock::new(),
            asked: AtomicUsize::new(0),
        }))
    }

    /// Where each item of a part ran: its pool thread's index, `None` on a thread of no pool.
    fn ran_on(items: usize) -> Vec<Option<usize>> {
        let list: Vec<usize> = (0..items).collect();
        map(&list, |_| rayon::current_thread_index())
    }

    /// A small part of a request judged on the calling thread runs there and builds no pool; a
    /// part with work for more than one thread runs in the pool it names, built then, each thread
    /// taking at least `PER_THREAD` items; outside, where it is; the pool named before is named
    /// again after.
    #[test]
    fn a_part_runs_here_until_it_has_work_for_two_threads() {
        let own = lazy(3);
        let here = std::thread::current().id();
        judging_in(own, || {
            assert!(named());
            assert_eq!(threads(), 3);
            assert_eq!(ran_on(2 * PER_THREAD - 1), vec![None; 2 * PER_THREAD - 1]);
            assert_eq!(own.asked.load(Ordering::Relaxed), 0, "no pool built");
            assert_eq!(std::thread::current().id(), here, "judged here");
            let big = ran_on(2 * PER_THREAD);
            assert!(big.iter().all(Option::is_some), "in the pool");
            assert!(own.built.get().is_some_and(Option::is_some), "built");
            // In order, every item once.
            let list: Vec<usize> = (0..1000).collect();
            assert_eq!(
                map(&list, |i| i * 2),
                (0..1000).map(|i| i * 2).collect::<Vec<_>>()
            );
            assert_eq!(
                map_owned(list.clone(), |i| i + 1),
                (1..1001).collect::<Vec<_>>()
            );
            // At least PER_THREAD items a thread: a part of 2 * PER_THREAD runs on at most two.
            let mut used = ran_on(2 * PER_THREAD);
            used.sort_unstable();
            used.dedup();
            assert!(used.len() <= 2, "{used:?}");
            let inner = lazy(1);
            judging_in(inner, || {
                assert_eq!(threads(), 1);
                assert_eq!(ran_on(1000), vec![None; 1000], "one thread: here");
            });
            assert_eq!(inner.asked.load(Ordering::Relaxed), 0);
            assert_eq!(threads(), 3, "named again");
        });
        assert!(!named());
    }

    /// A pool of two threads is a pool: a part with work for both runs in it.
    #[test]
    fn a_two_thread_pool_takes_a_part_with_work_for_both() {
        let two = lazy(2);
        judging_in(two, || {
            assert!(
                ran_on(2 * PER_THREAD).iter().all(Option::is_some),
                "in the pool"
            );
        });
        assert!(two.built.get().is_some_and(Option::is_some), "built");
    }

    /// Work handed on and a part that starts threads of its own ask by their number as [`map`]
    /// does: too little for two threads is not handed on, and builds no pool.
    #[test]
    fn work_handed_on_and_threads_of_its_own_ask_by_their_number() {
        let own = lazy(3);
        judging_in(own, || {
            assert_eq!(threads_for(2 * PER_THREAD - 1), 1);
            assert_eq!(threads_for(2 * PER_THREAD), 2);
            assert_eq!(threads_for(1000), 3);
            let (tx, rx) = std::sync::mpsc::channel();
            let small = tx.clone();
            spawn(2 * PER_THREAD - 1, move || {
                small.send(rayon::current_thread_index()).unwrap();
            });
            assert_eq!(own.asked.load(Ordering::Relaxed), 0, "no pool built");
            spawn(2 * PER_THREAD, move || {
                tx.send(rayon::current_thread_index()).unwrap();
            });
            assert!(rx.recv().unwrap().is_some(), "in the pool");
            assert!(rx.recv().is_err(), "the small one never ran");
        });
    }

    /// A part already on a pool's thread runs where it is, as does a command line's, which names
    /// no pool (rayon's global pool, its own).
    #[test]
    fn a_part_on_a_pool_s_thread_runs_where_it_is() {
        let own = rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .build()
            .unwrap();
        let other = lazy(1);
        let used =
            own.install(|| judging_in(other, || map(&[0; 4], |_| rayon::current_num_threads())));
        assert_eq!(used, vec![2; 4]);
        assert_eq!(own.install(|| judging_in(other, threads)), 2);
        assert_eq!(other.asked.load(Ordering::Relaxed), 0);
        assert!(ran_on(4).iter().all(Option::is_some), "the global pool");
    }
}
