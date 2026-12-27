//! What a host is told where a part runs with no pool named (plan 0686, task 82; bug 0887): it asks
//! rayon's global pool, whose threads stay, so a process forked from this one has none of them. An
//! engine that asks a part by mistake where it names no pool is then refused in such a process, and
//! does not wait there. Each door is asked in a process of its own: what is said is the process's.
use std::process::Command;

use eess_kernel::pool;

const DOOR: &str = "EESS_POOL_DOOR";
const DOORS: [(&str, fn()); 5] = [
    ("map", || drop(pool::map(&[1], |n| *n))),
    ("map_owned", || drop(pool::map_owned(vec![1], |n| n))),
    ("spawn", || pool::spawn(1, || {})),
    ("threads_for", || {
        pool::threads_for(1);
    }),
    ("threads", || {
        pool::threads();
    }),
];

#[test]
fn a_part_with_no_pool_named_says_that_its_threads_stay() {
    let asked = std::env::var(DOOR).ok();
    for (door, ask) in DOORS {
        match &asked {
            Some(asked) if asked == door => {
                assert!(!pool::started(), "{door}: nothing asked yet");
                ask();
                assert!(pool::started(), "{door}: said");
            }
            Some(_) => {}
            None => {
                let own = Command::new(std::env::current_exe().unwrap())
                    .env(DOOR, door)
                    .output()
                    .unwrap();
                let said = String::from_utf8_lossy(&own.stdout);
                assert!(own.status.success(), "{door}: {said}");
                assert!(said.contains("1 passed"), "{door}: {said}");
            }
        }
    }
}
