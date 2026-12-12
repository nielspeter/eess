//! A host that writes the members it holds but keeps no file a waiver applied to, and compares no
//! line it holds (`MemberWriter`'s own `within`, `keep`, `kept_text`, `kept_json`): each is refused
//! as a member with no host to write it (`unheld`), never answered on a guess (finding 5954). The
//! seam's host overrides all four; these are what any other writer answers.
use eess_kernel::violation::{MemberWriter, Thrown, Writing, unheld};
use serde_json::Value;

/// Writes every member it holds as `held <n>`, and nothing more.
struct Writes;

impl MemberWriter for Writes {
    fn text(&self, held: u64, _: Writing) -> Result<String, Thrown> {
        Ok(format!("held {held}"))
    }
    fn json(&self, _: u64, _: &str) -> Result<Option<Value>, Thrown> {
        Ok(None)
    }
    fn before(&self, _: &[(&'static str, &str)]) {}
}

#[test]
fn a_writer_that_keeps_nothing_refuses_what_it_does_not_hold() {
    let w = Writes;
    let refused = |r: Result<(), Thrown>| {
        let thrown = r.err().map(|t| (t.name, t.message));
        assert_eq!(thrown, Some((unheld().name, unheld().message)));
    };
    refused(w.within(0, 1, 2).map(|_| ()));
    refused(w.keep(0, 0));
    refused(w.kept_text(0, Writing::Template).map(|_| ()));
    refused(w.kept_json(0, "file").map(|_| ()));
    // A `file` the host holds, read by the waiver scan: what writing it threw, or nothing read.
    assert_eq!(w.read(3).ok(), Some(None));
}
