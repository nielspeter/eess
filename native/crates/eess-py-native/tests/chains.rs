//! Bug 0688: the chains Ruff's parser builds in a loop (`1 + 1 + …`, `f()()…`, `a.b.b…`,
//! `a[0][0]…`) nest the tree one level per link without recursing, so the depth guard of spike 0687
//! never saw them, and a long one aborted the process when its tree was dropped. Each kind, a
//! million links long, is declined on a thread of 512 KiB.
//!
//! In a file of its own: an abort takes the whole test binary with it, and the other tests' results.
#![expect(
    clippy::unwrap_used,
    reason = "an integration test: a thread that cannot start, or panics, fails it"
)]

use eess_py_native::{Declined, Parse, PyVersion, parse};

fn parse_on_small_stack(source: String) -> Parse {
    std::thread::Builder::new()
        .stack_size(512 << 10)
        .spawn(move || parse(&source, PyVersion::Py314))
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn a_chain_of_a_million_links_of_each_kind_is_declined_on_a_512_kib_thread() {
    for (start, link) in [("1", " + 1"), ("f", "()"), ("a", ".b"), ("a", "[0]")] {
        let source = format!("x = {start}{}\n", link.repeat(1_000_000));
        assert_eq!(
            parse_on_small_stack(source),
            Parse::Declined {
                reason: Declined::NestedTooDeeply
            },
            "a million links of `{link}`"
        );
    }
}
