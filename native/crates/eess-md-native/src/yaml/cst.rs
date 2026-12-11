//! The `yaml` package's concrete syntax tree (`parse/cst.js`, `parse/parser.js`'s token shapes), as
//! far as its composer reads it. Text is the input as UTF-16 code units, as JavaScript holds it, so
//! every offset is the package's own.

use crate::num::i64_of;

/// The input of one parse: UTF-16 code units, so offsets and lengths are JavaScript's.
pub struct Text {
    units: Vec<u16>,
}

/// The source of a lexical token: a slice of the input, or one of the lexer's control characters
/// (which are not in the input but have a length of one, as in the package).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Src {
    Slice(usize, usize),
    Ctl(u16),
}

pub const BOM: u16 = 0xFEFF;
pub const DOCUMENT: u16 = 0x02;
pub const FLOW_END: u16 = 0x18;
pub const SCALAR: u16 = 0x1F;

static CTL_DOCUMENT: [u16; 1] = [DOCUMENT];
static CTL_FLOW_END: [u16; 1] = [FLOW_END];
static CTL_SCALAR: [u16; 1] = [SCALAR];
static CTL_BOM: [u16; 1] = [BOM];

impl Text {
    pub fn new(text: &str) -> Text {
        Text {
            units: text.encode_utf16().collect(),
        }
    }

    pub fn len(&self) -> usize {
        self.units.len()
    }

    /// The code unit at `i`, or `None` past either end (JavaScript's `undefined`).
    pub fn at(&self, i: i64) -> Option<u16> {
        usize::try_from(i)
            .ok()
            .and_then(|i| self.units.get(i).copied())
    }

    /// `slice(from, to)`, clamped to the input.
    pub fn slice(&self, from: usize, to: usize) -> &[u16] {
        let to = to.min(self.units.len());
        let from = from.min(to);
        self.units.get(from..to).unwrap_or(&[])
    }

    /// The text of a token's source.
    pub fn src(&self, s: Src) -> &[u16] {
        match s {
            Src::Slice(from, to) => self.slice(from, to),
            Src::Ctl(DOCUMENT) => &CTL_DOCUMENT,
            Src::Ctl(FLOW_END) => &CTL_FLOW_END,
            Src::Ctl(SCALAR) => &CTL_SCALAR,
            Src::Ctl(_) => &CTL_BOM,
        }
    }

    /// `indexOf(ch, from)` over `[0, to)`.
    pub fn index_of(&self, ch: u16, from: i64, to: usize) -> i64 {
        let from = usize::try_from(from.max(0)).unwrap_or(0);
        let to = to.min(self.units.len());
        if from >= to {
            return -1;
        }
        self.units
            .get(from..to)
            .and_then(|s| s.iter().position(|&c| c == ch))
            .map_or(-1, |p| i64_of(p + from))
    }
}

/// Every token type of the CST, lexical and composite (the package's `type` strings).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    ByteOrderMark,
    DocMode,
    FlowErrorEnd,
    Scalar,
    DocStart,
    DocEnd,
    Newline,
    SeqItemInd,
    ExplicitKeyInd,
    MapValueInd,
    FlowMapStart,
    FlowMapEnd,
    FlowSeqStart,
    FlowSeqEnd,
    Comma,
    Space,
    Comment,
    DirectiveLine,
    Alias,
    Anchor,
    Tag,
    SingleQuotedScalar,
    DoubleQuotedScalar,
    BlockScalarHeader,
    // Composite and stream-level types.
    Directive,
    Document,
    BlockScalar,
    BlockMap,
    BlockSeq,
    FlowCollection,
    Error,
}

const fn u(c: u8) -> u16 {
    c as u16
}

/// `tokenType(source)`: the type of a lexical token, or `None` for an unknown one.
pub fn token_type(s: &[u16]) -> Option<Ty> {
    match s {
        [BOM] => return Some(Ty::ByteOrderMark),
        [DOCUMENT] => return Some(Ty::DocMode),
        [FLOW_END] => return Some(Ty::FlowErrorEnd),
        [SCALAR] => return Some(Ty::Scalar),
        [] => return Some(Ty::Newline),
        _ => {}
    }
    if s == [u(b'-'), u(b'-'), u(b'-')] {
        return Some(Ty::DocStart);
    }
    if s == [u(b'.'), u(b'.'), u(b'.')] {
        return Some(Ty::DocEnd);
    }
    if s == [u(b'\n')] || s == [u(b'\r'), u(b'\n')] {
        return Some(Ty::Newline);
    }
    if let [one] = s {
        let single = match u8::try_from(*one).unwrap_or(0) {
            b'-' => Some(Ty::SeqItemInd),
            b'?' => Some(Ty::ExplicitKeyInd),
            b':' => Some(Ty::MapValueInd),
            b'{' => Some(Ty::FlowMapStart),
            b'}' => Some(Ty::FlowMapEnd),
            b'[' => Some(Ty::FlowSeqStart),
            b']' => Some(Ty::FlowSeqEnd),
            b',' => Some(Ty::Comma),
            _ => None,
        };
        if single.is_some() {
            return single;
        }
    }
    let first = s.first().copied().and_then(|c| u8::try_from(c).ok())?;
    match first {
        b' ' | b'\t' => Some(Ty::Space),
        b'#' => Some(Ty::Comment),
        b'%' => Some(Ty::DirectiveLine),
        b'*' => Some(Ty::Alias),
        b'&' => Some(Ty::Anchor),
        b'!' => Some(Ty::Tag),
        b'\'' => Some(Ty::SingleQuotedScalar),
        b'"' => Some(Ty::DoubleQuotedScalar),
        b'|' | b'>' => Some(Ty::BlockScalarHeader),
        _ => None,
    }
}

/// A lexical token in the tree (`SourceToken`).
#[derive(Clone, Copy, Debug)]
pub struct St {
    pub ty: Ty,
    pub offset: usize,
    pub indent: i64,
    pub src: Src,
}

/// An item of a collection (`BlockMap`, `BlockSequence` or `FlowCollection` item). `sep` is `Some`
/// when the package's item has a `sep` array (an empty array is still "set").
#[derive(Debug, Default)]
pub struct Item {
    pub start: Vec<St>,
    pub explicit_key: bool,
    pub key: Option<Box<Tok>>,
    pub sep: Option<Vec<St>>,
    pub value: Option<Box<Tok>>,
}

impl Item {
    pub fn start(start: Vec<St>) -> Item {
        Item {
            start,
            ..Item::default()
        }
    }
}

/// A token of the tree: what the parser yields and nests.
#[derive(Debug)]
pub enum Tok {
    Source(St),
    Error {
        offset: usize,
        src: Src,
    },
    Directive {
        offset: usize,
        src: Src,
    },
    Document {
        offset: usize,
        start: Vec<St>,
        value: Option<Box<Tok>>,
        end: Option<Vec<St>>,
    },
    DocEnd {
        offset: usize,
        src: Src,
        end: Option<Vec<St>>,
    },
    /// `alias`, `scalar`, `single-quoted-scalar` or `double-quoted-scalar`.
    FlowScalar {
        ty: Ty,
        offset: usize,
        indent: i64,
        src: Src,
        end: Option<Vec<St>>,
    },
    BlockScalar {
        offset: usize,
        indent: i64,
        props: Vec<Tok>,
        src: Src,
    },
    BlockMap {
        offset: usize,
        indent: i64,
        items: Vec<Item>,
    },
    BlockSeq {
        offset: usize,
        indent: i64,
        items: Vec<Item>,
    },
    FlowCollection {
        offset: usize,
        indent: i64,
        start: St,
        items: Vec<Item>,
        end: Vec<St>,
    },
}

impl Tok {
    pub fn ty(&self) -> Ty {
        match self {
            Tok::Source(st) => st.ty,
            Tok::Error { .. } => Ty::Error,
            Tok::Directive { .. } => Ty::Directive,
            Tok::Document { .. } => Ty::Document,
            Tok::DocEnd { .. } => Ty::DocEnd,
            Tok::FlowScalar { ty, .. } => *ty,
            Tok::BlockScalar { .. } => Ty::BlockScalar,
            Tok::BlockMap { .. } => Ty::BlockMap,
            Tok::BlockSeq { .. } => Ty::BlockSeq,
            Tok::FlowCollection { .. } => Ty::FlowCollection,
        }
    }

    pub fn offset(&self) -> usize {
        match self {
            Tok::Source(st) => st.offset,
            Tok::Error { offset, .. }
            | Tok::Directive { offset, .. }
            | Tok::Document { offset, .. }
            | Tok::DocEnd { offset, .. }
            | Tok::FlowScalar { offset, .. }
            | Tok::BlockScalar { offset, .. }
            | Tok::BlockMap { offset, .. }
            | Tok::BlockSeq { offset, .. }
            | Tok::FlowCollection { offset, .. } => *offset,
        }
    }

    /// `'indent' in token ? token.indent : undefined`.
    pub fn indent(&self) -> Option<i64> {
        match self {
            Tok::Source(st) => Some(st.indent),
            Tok::FlowScalar { indent, .. }
            | Tok::BlockScalar { indent, .. }
            | Tok::BlockMap { indent, .. }
            | Tok::BlockSeq { indent, .. }
            | Tok::FlowCollection { indent, .. } => Some(*indent),
            _ => None,
        }
    }

    pub fn set_indent(&mut self, to: i64) {
        match self {
            Tok::Source(St { indent, .. })
            | Tok::FlowScalar { indent, .. }
            | Tok::BlockScalar { indent, .. }
            | Tok::BlockMap { indent, .. }
            | Tok::BlockSeq { indent, .. }
            | Tok::FlowCollection { indent, .. } => *indent = to,
            _ => {}
        }
    }

    /// `token.source`, where the token has one.
    pub fn src(&self) -> Option<Src> {
        match self {
            Tok::Source(st) => Some(st.src),
            Tok::Error { src, .. }
            | Tok::Directive { src, .. }
            | Tok::DocEnd { src, .. }
            | Tok::FlowScalar { src, .. }
            | Tok::BlockScalar { src, .. } => Some(*src),
            _ => None,
        }
    }

    /// `token.end` as an array, where the token has one.
    pub fn end_mut(&mut self) -> Option<&mut Vec<St>> {
        match self {
            Tok::FlowScalar { end, .. } | Tok::Document { end, .. } | Tok::DocEnd { end, .. } => {
                end.as_mut()
            }
            Tok::FlowCollection { end, .. } => Some(end),
            _ => None,
        }
    }

    /// `token.end ? token.end.push(st) : (token.end = [st])`, for a token that can have an end.
    pub fn push_end(&mut self, st: St) {
        match self {
            Tok::FlowScalar { end, .. } | Tok::Document { end, .. } | Tok::DocEnd { end, .. } => {
                end.get_or_insert_with(Vec::new).push(st);
            }
            Tok::FlowCollection { end, .. } => end.push(st),
            _ => {}
        }
    }

    pub fn items_mut(&mut self) -> Option<&mut Vec<Item>> {
        match self {
            Tok::BlockMap { items, .. }
            | Tok::BlockSeq { items, .. }
            | Tok::FlowCollection { items, .. } => Some(items),
            _ => None,
        }
    }

    pub fn is_flow_token(&self) -> bool {
        matches!(
            self.ty(),
            Ty::Alias
                | Ty::Scalar
                | Ty::SingleQuotedScalar
                | Ty::DoubleQuotedScalar
                | Ty::FlowCollection
        )
    }
}

pub fn includes_token(list: &[St], ty: Ty) -> bool {
    list.iter().any(|st| st.ty == ty)
}

/// `findNonEmptyIndex`: the first token that is not space, comment or newline.
pub fn find_non_empty_index(list: &[St]) -> Option<usize> {
    list.iter()
        .position(|st| !matches!(st.ty, Ty::Space | Ty::Comment | Ty::Newline))
}
