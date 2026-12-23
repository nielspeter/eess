//! Freed memory given back to the system before a large host call (finding 4610), after a long
//! request (finding 4863) or one while which the process grew (finding 6021), and before a request
//! where the process grew since the last one ended (finding 6038).
//!
//! The library allocates on the host's allocator (glibc's, in Node and Python on Linux), and glibc
//! keeps what a thread frees in that thread's arena: a project read and a call's views free tens
//! of megabytes there, which the process then holds while the host's function runs, the moment an
//! adopter's test peaks. On the first adopter's two test files that peak above stock eess (finding
//! 4530), giving it back lowers each peak by 11 to 16 MB, in 0.3 to 2.3 ms a call.

/// The size of a call's text from which the freed memory is given back first: a call that carries
/// views (the api project's first: 27 MB). A call without views is a few hundred bytes, and is
/// never preceded by a trim.
pub(crate) const LARGE_CALL: usize = 1 << 20;

/// How long a request runs from which what it freed is given back once it is answered (finding
/// 4863): the host's own work follows, and on the second adopter's `eess:check` the process held
/// 150 MB of the requests' freed memory in glibc's arenas against 45 MB in use, 40 MB of its
/// peak. A shorter request frees little; a trim costs 0.3 to 2.3 ms, under 5% of such a request.
pub(crate) const LONG_REQUEST: std::time::Duration = std::time::Duration::from_millis(50);

/// How much the process's resident size may rise while a request runs, in kB, from which what it
/// freed is given back once it is answered, however short it was (finding 6021): on the second
/// adopter's `arch:explain` four requests of 10 to 36 ms (a project's file list, three batches of
/// file views) left 40 MB free in the threads' arenas, which the process held while the rule file
/// built its own TypeScript program, the moment it peaks.
pub(crate) const GREW_KB: u64 = 1024;

/// Whether a request that ran `took`, the process resident at `before` kB when it began and at
/// `now` kB when it ended, is followed by giving back what it freed.
pub(crate) fn after(took: std::time::Duration, before: u64, now: u64) -> bool {
    took >= LONG_REQUEST || now.saturating_sub(before) >= GREW_KB
}

/// How much the process's resident size may rise between the end of one request and the start of
/// the next, in kB, from which what the host freed meanwhile is given back first (finding 6038):
/// on the second adopter's `arch:explain` the host builds the rule file's TypeScript program
/// between requests, and what it freed stayed in glibc's arenas until a long request's trim, the
/// run's peak 18 MB higher (median 669 MB against 651).
pub(crate) const GREW_SINCE_KB: u64 = 8 * 1024;

/// The process's resident size in kB when the last request ended (after its trim, if it had one),
/// 0 before the first: the process's, as glibc's arenas are.
static LAST_END: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Whether a request that begins with the process resident at `now` kB, `last` kB when the last
/// request ended, is preceded by giving back what was freed since ([`GREW_SINCE_KB`]).
pub(crate) fn before(last: u64, now: u64) -> bool {
    now.saturating_sub(last) >= GREW_SINCE_KB
}

/// The process's resident size when the last request ended, in kB.
pub(crate) fn last_end() -> u64 {
    LAST_END.load(std::sync::atomic::Ordering::Relaxed)
}

/// Notes the process's resident size as a request ends, in kB.
pub(crate) fn ended(now: u64) {
    LAST_END.store(now, std::sync::atomic::Ordering::Relaxed);
}

/// The process's resident size in kB (`VmRSS`), where [`give_back`] gives anything back; 0 where it
/// cannot be read. Read from `/proc/self/statm`'s resident pages, the count `VmRSS` is made of, at
/// the page size the kernel gave the process (`AT_PAGESZ`): `/proc/self/status` writes some fifty
/// fields to say it, read twice a request (finding 6203).
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub(crate) fn resident_kb() -> u64 {
    let pages = std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|statm| statm.split_whitespace().nth(1)?.parse::<u64>().ok());
    match (pages, page_kb()) {
        (Some(pages), Some(kb)) => pages.saturating_mul(kb),
        _ => status_kb(),
    }
}

/// `VmRSS` as `/proc/self/status` says it, in kB: where the page size cannot be read.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn status_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status
                .lines()
                .find_map(|line| line.strip_prefix("VmRSS:"))
                .and_then(|kb| kb.split_whitespace().next())
                .and_then(|kb| kb.parse::<u64>().ok())
        })
        .unwrap_or(0)
}

/// The process's page size in kB, from its auxiliary vector (`AT_PAGESZ`, 6), read once.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn page_kb() -> Option<u64> {
    static PAGE_KB: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *PAGE_KB.get_or_init(|| {
        const AT_PAGESZ: u64 = 6;
        // Each entry is two words; read where a word is eight bytes.
        if !cfg!(target_pointer_width = "64") {
            return None;
        }
        let auxv = std::fs::read("/proc/self/auxv").ok()?;
        auxv.as_chunks::<16>().0.iter().find_map(|pair| {
            let (key, value) = pair.split_at(8);
            let key = u64::from_ne_bytes(key.try_into().ok()?);
            let value = u64::from_ne_bytes(value.try_into().ok()?);
            (key == AT_PAGESZ && value >= 1024).then_some(value / 1024)
        })
    })
}

/// Other platforms: nothing is given back, so nothing is read.
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
pub(crate) fn resident_kb() -> u64 {
    0
}

/// Gives back to the system every page glibc holds free, in every arena: what was freed is no
/// longer part of the process's resident memory. Whether any was given back.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[expect(
    unsafe_code,
    reason = "glibc's malloc_trim, which the libc crate declares unsafe as every foreign function"
)]
pub(crate) fn give_back() -> bool {
    // SAFETY: `malloc_trim` takes an integer and no pointer, and is MT-Safe (malloc_trim(3)): it
    // takes each arena's own lock while it walks it, so it is sound while other threads allocate.
    // It returns to the kernel only whole pages inside free chunks (and the top of each heap), so
    // no block the program or the host holds is moved or freed, and every pointer stays valid.
    unsafe { libc::malloc_trim(0) == 1 }
}

/// Other platforms' allocators: nothing to give back this way.
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
pub(crate) fn give_back() -> bool {
    false
}

/// `host`, what was freed given back before each call of it that carries views ([`LARGE_CALL`]):
/// for a request judged on the calling thread (finding 6026) what `relay` does for one judged in a
/// pool (finding 4610).
pub(crate) fn before_large_calls<'h>(
    host: &'h mut crate::HostFn<'_>,
) -> impl FnMut(String) -> Result<String, String> + 'h {
    move |text: String| {
        if text.len() >= LARGE_CALL {
            give_back();
        }
        host(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The resident size read from `statm` at the page size is `VmRSS`: the same count, read a
    /// moment apart (finding 6203).
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    #[test]
    fn the_resident_size_is_vmrss() {
        assert!(page_kb().is_some_and(|kb| kb >= 4));
        let (before, read, after) = (status_kb(), resident_kb(), status_kb());
        assert!(before > 0 && read > 0, "{before} {read}");
        let (low, high) = (before.min(after), before.max(after));
        assert!(
            read + 256 >= low && read <= high + 256,
            "statm {read} kB, status {before} and {after} kB"
        );
    }

    /// A request of 50 ms or more is followed by a trim; a shorter one is not, unless the process
    /// grew by a megabyte or more while it ran.
    #[test]
    fn a_long_request_or_one_that_grew_is_followed_by_giving_back() {
        use std::time::Duration;
        let short = Duration::from_millis(49);
        assert!(!after(short, 1000, 1000));
        assert!(after(Duration::from_millis(50), 1000, 1000));
        assert!(after(Duration::from_secs(3), 2000, 1000));
        assert!(!after(short, 1000, 1000 + GREW_KB - 1));
        assert!(after(short, 1000, 1000 + GREW_KB));
        assert!(
            !after(short, 5000, 1000),
            "a process that shrank did not grow"
        );
    }

    /// A request is preceded by a trim where the process grew by 8 MiB or more since the last
    /// request ended; not where it grew less, or shrank (finding 6038).
    #[test]
    fn a_request_after_the_process_grew_is_preceded_by_giving_back() {
        assert!(!before(10_000, 10_000));
        assert!(!before(10_000, 10_000 + GREW_SINCE_KB - 1));
        assert!(before(10_000, 10_000 + GREW_SINCE_KB));
        assert!(
            !before(50_000, 10_000),
            "a process that shrank did not grow"
        );
        ended(12_345);
        assert_eq!(last_end(), 12_345);
    }

    /// The resident size is read where the trim gives back.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    #[test]
    fn the_resident_size_is_read() {
        assert!(resident_kb() > 0);
    }

    /// Memory a thread freed between blocks it still holds stays resident until it is given back;
    /// then the process's resident memory falls by about what was freed. Linux with glibc only,
    /// where `give_back` trims.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    #[test]
    fn memory_freed_between_held_blocks_is_given_back() {
        fn resident_mb() -> u64 {
            std::fs::read_to_string("/proc/self/status")
                .unwrap()
                .lines()
                .find_map(|l| l.strip_prefix("VmRSS:"))
                .and_then(|v| v.split_whitespace().next())
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap()
                / 1024
        }
        // 64 MB in blocks of 1,000 bytes, each written so its page is resident and each below
        // glibc's mmap threshold, so they come from the thread's arena; one block in 64 is kept,
        // the last among them, so the arena cannot shrink by itself when the others are freed.
        let freed = || {
            std::thread::spawn(|| {
                let blocks: Vec<Vec<u8>> = (0..64 * 1024).map(|i| vec![i as u8; 1000]).collect();
                blocks
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| i % 64 == 63)
                    .map(|(_, b)| b)
                    .collect::<Vec<_>>()
            })
            .join()
            .unwrap()
        };
        // Whether something was given back, and the resident size before and after. A request that
        // another test asks meanwhile gives it back first, for the process has grown (`before`):
        // then it is freed again, and asked again.
        let mut tried = Vec::new();
        for _ in 0..20 {
            let kept = freed();
            let holding = resident_mb();
            let gave = give_back();
            let after = resident_mb();
            if gave && after + 32 < holding {
                return;
            }
            tried.push((gave, holding, after, kept.len()));
        }
        panic!("63 MB freed between held blocks was never given back: {tried:?}");
    }
}
