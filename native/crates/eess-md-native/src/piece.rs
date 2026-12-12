//! A string a held document keeps of its text (a heading's name, a table cell, a code block's
//! value, a link's URL and text, a block's first line): a range of the text, shared, wherever the
//! text holds it as written, and its own copy only where it does not (an escape, an entity, a
//! code span's backticks). A held corpus kept every such string as a copy: about half of the
//! model's and the links' bytes, and an allocation each among the parse's freed ones (finding 4312).
use std::fmt;
use std::ops::{Deref, Range};
use std::sync::Arc;

/// A piece of a document's text: reads as the `str` it is.
#[derive(Clone)]
pub struct Piece(Repr);

#[derive(Clone)]
enum Repr {
    /// `text[at..at + len]`.
    Of {
        text: Arc<str>,
        at: u32,
        len: u32,
    },
    Own(Box<str>),
}

impl Piece {
    /// `value`, as a range of `text` when `text[within]` holds it (its first occurrence there),
    /// else as its own copy. `within` is where the node it was read from was written.
    pub fn found(text: &Arc<str>, within: Range<usize>, value: &str) -> Piece {
        let at = text
            .get(within.clone())
            .and_then(|span| memchr::memmem::find(span.as_bytes(), value.as_bytes()))
            .map(|i| within.start + i);
        match at {
            Some(at) => Piece::range(text, at, value.len()).unwrap_or_else(|| Piece::own(value)),
            None => Piece::own(value),
        }
    }

    /// `text[at..at + len]`, when that is a range of it on characters' boundaries that a `u32`
    /// counts.
    pub fn range(text: &Arc<str>, at: usize, len: usize) -> Option<Piece> {
        text.get(at..at.checked_add(len)?)?;
        Some(Piece(Repr::Of {
            text: Arc::clone(text),
            at: u32::try_from(at).ok()?,
            len: u32::try_from(len).ok()?,
        }))
    }

    /// `value`'s own copy.
    pub fn own(value: &str) -> Piece {
        Piece(Repr::Own(value.into()))
    }

    /// Whether it is a range of a text, not its own copy.
    pub fn is_range(&self) -> bool {
        matches!(self.0, Repr::Of { .. })
    }

    pub fn as_str(&self) -> &str {
        match &self.0 {
            Repr::Of { text, at, len } => {
                let (at, len) = (*at as usize, *len as usize);
                // A range is made only where the text holds it (`Piece::range`).
                text.get(at..at + len).unwrap_or_default()
            }
            Repr::Own(own) => own,
        }
    }
}

impl Deref for Piece {
    type Target = str;
    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl PartialEq for Piece {
    fn eq(&self, other: &Piece) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for Piece {}

impl PartialEq<&str> for Piece {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl fmt::Debug for Piece {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl fmt::Display for Piece {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), f)
    }
}

impl From<&Piece> for serde_json::Value {
    fn from(p: &Piece) -> serde_json::Value {
        serde_json::Value::String(p.as_str().to_string())
    }
}

/// Pieces as the strings they are, for a JSON answer.
pub fn strs(pieces: &[Piece]) -> Vec<&str> {
    pieces.iter().map(Piece::as_str).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_the_text_holds_is_a_range_of_it_else_a_copy() {
        let text: Arc<str> = Arc::from("# Héading\n\n`code` and \\*x\n");
        let found = Piece::found(&text, 0..10, "Héading");
        assert!(matches!(found.0, Repr::Of { at: 2, .. }), "a range");
        assert_eq!(&*found, "Héading");
        let escaped = Piece::found(&text, 11..28, "*x");
        assert!(matches!(escaped.0, Repr::Own(_)), "not as written: a copy");
        assert_eq!(&*escaped, "*x");
        let past = Piece::found(&text, 3..999, "code");
        assert!(
            matches!(past.0, Repr::Own(_)),
            "a range past the text: a copy"
        );
        assert_eq!(&*past, "code");
        assert!(Piece::range(&text, 3, 1).is_none(), "inside é");
        assert_eq!(&*Piece::found(&text, 0..0, ""), "");
        assert_eq!(Piece::own("a"), Piece::found(&text, 0..28, "a"));
        assert_eq!(
            format!("{:?} {}", Piece::own("q\""), Piece::own("w")),
            "\"q\\\"\" w"
        );
        assert_eq!(serde_json::Value::from(&Piece::own("v")), "v");
        assert_eq!(strs(&[Piece::own("a"), found]), ["a", "Héading"]);
        assert!(std::mem::size_of::<Piece>() <= 32);
    }
}
