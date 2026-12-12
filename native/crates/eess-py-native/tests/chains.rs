//! Bug 0688: the chains Ruff's parser builds in a loop (`1 + 1 + …`, `f()()…`, `a.b.b…`,
//! `a[0][0]…`, and `a.b.b…` in a `match` pattern) nest the tree one level per link without
//! recursing, so the depth guard of spike 0687 never saw them, and a long one aborted the process
//! when its tree was dropped. Each, a million links long, is declined on a thread of 512 KiB; an
//! invalid or-pattern of a million alternatives, which the parser recovers as an expression, is a
//! syntax error there.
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

#[test]
fn an_attribute_chain_of_a_million_links_in_a_pattern_is_declined_on_a_512_kib_thread() {
    let chain = format!("a{}", ".b".repeat(1_000_000));
    for pattern in [
        chain.clone(),
        format!("{chain}()"),
        format!("{{{chain}: 1}}"),
    ] {
        assert_eq!(
            parse_on_small_stack(format!("match x:\n    case {pattern}:\n        pass\n")),
            Parse::Declined {
                reason: Declined::NestedTooDeeply
            },
            "{}",
            &pattern[pattern.len() - 8..]
        );
    }
}

/// An or-pattern where a class or a complex number belongs is invalid, and the parser recovers it
/// as an expression: a million alternatives give a syntax error, not an abort.
#[test]
fn a_recovered_or_pattern_of_a_million_alternatives_is_a_syntax_error_on_a_512_kib_thread() {
    let alternatives = vec!["1"; 1_000_000].join(" | ");
    for pattern in [
        format!("({alternatives})()"),
        format!("({alternatives}) + 2j"),
    ] {
        let answer = parse_on_small_stack(format!("match x:\n    case {pattern}:\n        pass\n"));
        assert!(matches!(answer, Parse::SyntaxError { .. }), "{answer:?}");
    }
}
