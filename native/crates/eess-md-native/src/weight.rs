//! What the engine holds for its hosts, in bytes, so a host whose collector decides when a corpus is
//! given back can count it (finding 4391: V8 collects a corpus's ticket by its own heap's growth,
//! and did not see the engine's memory).
//!
//! Each document's parse weighs what its parts allocate, as the system allocator sizes them (a
//! chunk of at least 32 bytes, its size and 8 rounded up to 16), counted once however many corpora
//! share it: the parse holds a [`Weight`], which adds to the process's count while any copy of the
//! parse lives. The count is an estimate by structure, not the allocator's own: what freed memory
//! the allocator keeps is not in it (finding 4390).
use std::mem::size_of;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::links::{Block, Doc, DocLinks, Link, Unread};
use crate::model;
use crate::piece::Piece;

static HELD: AtomicUsize = AtomicUsize::new(0);

/// The bytes the process's parses weigh now: every [`Weight`] alive.
pub fn held() -> usize {
    HELD.load(Ordering::Relaxed)
}

/// A share of [`held`] while it lives.
pub struct Weight(usize);

impl Weight {
    pub fn of(bytes: usize) -> Arc<Weight> {
        HELD.fetch_add(bytes, Ordering::Relaxed);
        Arc::new(Weight(bytes))
    }

    pub fn bytes(&self) -> usize {
        self.0
    }
}

impl Drop for Weight {
    fn drop(&mut self) {
        HELD.fetch_sub(self.0, Ordering::Relaxed);
    }
}

/// What the system allocator gives for `n` bytes asked: a chunk of at least 32 bytes, `n` and its
/// 8-byte header rounded up to 16.
pub fn chunk(n: usize) -> usize {
    if n == 0 {
        0
    } else {
        ((n + 8 + 15) & !15).max(32)
    }
}

fn vec<T>(v: &[T], capacity: usize) -> usize {
    let _ = v;
    chunk(capacity * size_of::<T>())
}

/// An `Arc<[T]>`'s block: its two counts and its items.
fn arc_slice<T>(v: &[T]) -> usize {
    if v.is_empty() {
        chunk(16)
    } else {
        chunk(16 + std::mem::size_of_val(v))
    }
}

fn string(s: &str) -> usize {
    chunk(s.len())
}

/// A piece's own copy; a range of the text weighs nothing more.
fn piece(p: &Piece) -> usize {
    if p.is_range() { 0 } else { chunk(p.len()) }
}

/// Section paths, each counted once though consecutive holders share one.
fn paths<'a>(all: impl Iterator<Item = &'a model::Path>) -> usize {
    let mut last: Option<&model::Path> = None;
    let mut bytes = 0;
    for p in all {
        if last.is_none_or(|l| !Arc::ptr_eq(l, p)) {
            bytes += arc_slice(p) + p.iter().map(piece).sum::<usize>();
        }
        last = Some(p);
    }
    bytes
}

/// What a document's model allocates.
pub fn of_model(m: &model::Document) -> usize {
    let sections = vec(&m.sections, m.sections.capacity())
        + m.sections.iter().map(|s| piece(&s.name)).sum::<usize>()
        + paths(m.sections.iter().map(|s| &s.section_path));
    let tables = vec(&m.tables, m.tables.capacity())
        + m.tables
            .iter()
            .map(|t| {
                vec(&t.header, t.header.capacity())
                    + t.header.iter().map(piece).sum::<usize>()
                    + vec(&t.rows, t.rows.capacity())
                    + t.rows
                        .iter()
                        .map(|r| vec(r, r.capacity()) + r.iter().map(piece).sum::<usize>())
                        .sum::<usize>()
                    + vec(&t.row_lines, t.row_lines.capacity())
            })
            .sum::<usize>()
        + paths(m.tables.iter().map(|t| &t.section_path));
    let code = vec(&m.code_blocks, m.code_blocks.capacity())
        + m.code_blocks
            .iter()
            .map(|c| piece(&c.value) + c.lang.as_ref().map_or(0, piece))
            .sum::<usize>();
    let contained = vec(&m.contained, m.contained.capacity())
        + m.contained.iter().map(|c| piece(&c.name)).sum::<usize>();
    sections + tables + code + contained
}

fn of_link(l: &Link) -> usize {
    string(&l.url)
        + string(&l.text)
        + l.definition.as_ref().map_or(0, |(label, _)| string(label))
        + vec(&l.block_path, l.block_path.capacity())
}

fn of_unread(u: &Unread) -> usize {
    u.attributes.as_ref().map_or(0, |a| {
        vec(a, a.capacity()) + a.iter().map(|s| string(s)).sum::<usize>()
    }) + vec(&u.block_path, u.block_path.capacity())
}

/// What a document's links allocate.
pub fn of_links(l: &DocLinks) -> usize {
    let links = vec(&l.links, l.links.capacity())
        + vec(&l.one_reading, l.one_reading.capacity())
        + l.links
            .iter()
            .chain(&l.one_reading)
            .map(of_link)
            .sum::<usize>()
        + paths(
            l.links
                .iter()
                .chain(&l.one_reading)
                .map(|x| &x.section_path),
        );
    let unread = vec(&l.unread, l.unread.capacity())
        + l.unread.iter().map(of_unread).sum::<usize>()
        + paths(l.unread.iter().map(|u| &u.section_path));
    // Each block once: an `Arc` of its line and text.
    let blocks = vec(&l.blocks, l.blocks.capacity())
        + l.blocks
            .iter()
            .map(|b| chunk(16 + size_of::<Block>()) + piece(&b.text))
            .sum::<usize>();
    let rest = vec(&l.unread_labels, l.unread_labels.capacity())
        + l.unread_labels
            .iter()
            .map(|u| string(&u.label))
            .sum::<usize>()
        + vec(&l.picked_unread_paths, l.picked_unread_paths.capacity())
        + l.picked_unread_paths
            .iter()
            .map(|p| vec(p, p.capacity()))
            .sum::<usize>()
        + l.error.as_deref().map_or(0, string);
    links + unread + blocks + rest
}

/// What a document's text, section index and unit map allocate.
pub fn of_doc(d: &Doc) -> usize {
    chunk(16 + d.text.len())
        + arc_slice(&d.sections)
        + d.sections.iter().map(|s| piece(&s.name)).sum::<usize>()
        + d.units_weight()
}

/// What a document's facts, list items and code pointers allocate.
pub fn of_facts(
    facts: &crate::prose::Facts,
    list_items: &[usize],
    pointers: &[crate::pointers::Pointer],
) -> usize {
    chunk(16 + size_of::<crate::prose::Facts>())
        + vec(&facts.blocks, facts.blocks.capacity())
        + vec(&facts.html, facts.html.capacity())
        + arc_slice(list_items)
        + arc_slice(pointers)
        + pointers
            .iter()
            .map(|p| string(&p.path) + string(&p.raw))
            .sum::<usize>()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A weight counts while it lives, once however many hold it.
    #[test]
    fn a_weight_counts_while_any_holder_lives() {
        let w = Weight::of(1000);
        let shared = Arc::clone(&w);
        // Other tests make parses on other threads; theirs only add.
        assert!(held() >= 1000);
        assert_eq!(w.bytes(), 1000);
        drop(w);
        assert_eq!(shared.bytes(), 1000);
        drop(shared);
        assert_eq!(chunk(0), 0);
        assert_eq!(chunk(1), 32);
        assert_eq!(chunk(24), 32);
        assert_eq!(chunk(25), 48);
    }

    /// A parse weighs its parts, and a copy of it weighs nothing more.
    #[test]
    fn a_parse_weighs_its_parts_once() {
        let text = "# A\n\n| x | y |\n| - | - |\n| 1 | a\\*b |\n\n```ts\nlet a\n```\n\nSee [b](b.md) and [c][c].\n\n[c]: c.md\n";
        let p = crate::link_rule::Parsed::of(text);
        let parts = of_doc(&p.doc)
            + of_model(&p.model)
            + of_links(&p.links)
            + of_facts(&p.facts, &p.list_items, &p.pointers)
            + p.anchor.as_ref().map_or(0, |a| a.weight());
        assert_eq!(p.weight.bytes(), parts);
        // Its one heading, "A", by the model: the `Arc`'s block, the list of one name, the name.
        let anchors = chunk(16 + size_of::<crate::resolve::AnchorSource>())
            + chunk(size_of::<String>())
            + chunk(1);
        assert_eq!(p.anchor.as_ref().map(|a| a.weight()), Some(anchors));
        assert!(parts > text.len(), "{parts}");
        let copy = p.clone();
        assert!(Arc::ptr_eq(&copy.weight, &p.weight));
        // The cell `a\*b` is not as written: its own copy; the others are ranges of the text.
        let cells: Vec<bool> = p.model.tables[0].rows[0]
            .iter()
            .map(Piece::is_range)
            .collect();
        assert_eq!(cells, [true, false]);
        assert!(p.model.code_blocks[0].value.is_range());
        assert!(p.model.sections[0].name.is_range());
    }
}
