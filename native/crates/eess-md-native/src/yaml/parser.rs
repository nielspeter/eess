//! The `yaml` package's CST parser (`parse/parser.js`): it turns the lexer's sources into the
//! documents, directives and errors the composer reads, and records where each line starts as the
//! package's `LineCounter` does (only the newlines the parser reports, as there).
use super::Declined;
use super::cst::{Item, Src, St, Text, Tok, Ty, find_non_empty_index, includes_token, token_type};
use crate::num::{i64_of, usize_of};

/// How deep the parser's stack may grow before the port declines (one entry per level of nesting,
/// and two or three for the document). The package has no limit of its own: it recurses per level
/// while composing and, where the stack runs out, reports `RESOURCE_EXHAUSTION` at a depth that
/// depends on its caller's stack and on how far the JavaScript engine has compiled it (finding
/// 4764: from 606 to 905 levels cold, by shape, under a caller 100 or 2,000 frames deep). Below
/// that the package's verdict is the text's own, and the port gives it; this bound stays clear of
/// the earliest stop measured.
pub const MAX_DEPTH: usize = 500;

pub struct Parsed {
    pub tokens: Vec<Tok>,
    pub line_starts: Vec<i64>,
    /// The deepest the parser's stack grew.
    pub deepest: usize,
}

struct Parser<'a> {
    text: &'a Text,
    at_new_line: bool,
    at_scalar: bool,
    indent: i64,
    offset: usize,
    on_key_line: bool,
    stack: Vec<Tok>,
    deepest: usize,
    source: Src,
    ty: Ty,
    out: Vec<Tok>,
    line_starts: Vec<i64>,
}

type R = Result<(), Declined>;

/// `new Parser(lineCounter.addNewLine).parse(source)`, run to the end.
pub fn parse(text: &Text, lexemes: &[Src]) -> Result<Parsed, Declined> {
    let mut p = Parser {
        text,
        at_new_line: true,
        at_scalar: false,
        indent: 0,
        offset: 0,
        on_key_line: false,
        stack: Vec::new(),
        deepest: 0,
        source: Src::Slice(0, 0),
        ty: Ty::Newline,
        out: Vec::new(),
        line_starts: vec![0],
    };
    for &lexeme in lexemes {
        p.next(lexeme)?;
    }
    while !p.stack.is_empty() {
        p.pop(None)?;
    }
    Ok(Parsed {
        tokens: p.out,
        line_starts: p.line_starts,
        deepest: p.deepest,
    })
}

/// `getFirstKeyStartProps(prev)`: removes and returns the props after the last indicator or
/// newline in `prev` (spaces right after it stay).
fn first_key_start_props(prev: &mut Vec<St>) -> Vec<St> {
    if prev.is_empty() {
        return Vec::new();
    }
    let mut i = i64_of(prev.len());
    loop {
        i -= 1;
        if i < 0 {
            break;
        }
        let ty = prev.get(usize_of(i)).map(|st| st.ty);
        if matches!(
            ty,
            Some(
                Ty::DocStart | Ty::ExplicitKeyInd | Ty::MapValueInd | Ty::SeqItemInd | Ty::Newline
            )
        ) {
            break;
        }
    }
    loop {
        i += 1;
        if prev.get(usize_of(i)).map(|st| st.ty) != Some(Ty::Space) {
            break;
        }
    }
    let at = usize::try_from(i).unwrap_or(0).min(prev.len());
    prev.split_off(at)
}

/// `getPrevProps(parent)`: the props array a new block value's key props are taken from.
fn prev_props(parent: &mut Tok) -> Option<&mut Vec<St>> {
    match parent {
        Tok::Document { start, .. } => Some(start),
        Tok::BlockMap { items, .. } => items.last_mut().map(|it| match it.sep {
            Some(ref mut sep) => sep,
            None => &mut it.start,
        }),
        Tok::BlockSeq { items, .. } => items.last_mut().map(|it| &mut it.start),
        _ => None,
    }
}

fn take_first_key_start_props(parent: &mut Tok) -> Vec<St> {
    prev_props(parent).map_or_else(Vec::new, first_key_start_props)
}

/// `fixFlowSeqItems`.
fn fix_flow_seq_items(fc: &mut Tok) {
    let Tok::FlowCollection { start, items, .. } = fc else {
        return;
    };
    if start.ty != Ty::FlowSeqStart {
        return;
    }
    for it in items.iter_mut() {
        let Some(sep) = it.sep.as_ref() else {
            continue;
        };
        if it.value.is_none()
            && !includes_token(&it.start, Ty::ExplicitKeyInd)
            && !includes_token(sep, Ty::MapValueInd)
        {
            if it.key.is_some() {
                it.value = it.key.take();
            }
            it.key = None;
            let sep = it.sep.take().unwrap_or_default();
            match it.value.as_deref_mut() {
                Some(value) if value.is_flow_token() => match value.end_mut() {
                    Some(end) => end.extend(sep),
                    None => {
                        if let Tok::FlowScalar { end, .. } = value {
                            *end = Some(sep);
                        }
                    }
                },
                _ => it.start.extend(sep),
            }
        }
    }
}

fn is_block_collection(tok: &Tok) -> bool {
    matches!(tok, Tok::BlockMap { .. } | Tok::BlockSeq { .. })
}

/// A newline in a block map: it ends the last value's trailing comment, opens a new item after
/// a value, or joins the separator or the start of the item being read.
fn map_newline(items: &mut Vec<Item>, st: St) {
    let Some(it) = items.last_mut() else {
        return;
    };
    if let Some(value) = it.value.as_deref_mut() {
        match value.end_mut() {
            Some(end) if end.last().map(|st| st.ty) == Some(Ty::Comment) => end.push(st),
            _ => items.push(Item::start(vec![st])),
        }
    } else if let Some(sep) = it.sep.as_mut() {
        sep.push(st);
    } else {
        it.start.push(st);
    }
}

/// A space or comment in a block map; a comment indented past the map, alone on its lines, is
/// moved to the end of the previous item's value (`indented_comment`: it is a comment indented
/// past the map).
fn map_space(items: &mut Vec<Item>, st: St, indented_comment: bool) {
    let n_items = items.len();
    let Some(it) = items.last_mut() else {
        return;
    };
    if it.value.is_some() {
        items.push(Item::start(vec![st]));
    } else if let Some(sep) = it.sep.as_mut() {
        sep.push(st);
    } else {
        if indented_comment
            && it
                .start
                .iter()
                .all(|st| matches!(st.ty, Ty::Newline | Ty::Space))
            && n_items >= 2
        {
            let moved = std::mem::take(&mut it.start);
            let prev_end = items
                .get_mut(n_items - 2)
                .and_then(|prev| prev.value.as_deref_mut())
                .and_then(Tok::end_mut);
            if let Some(end) = prev_end {
                end.extend(moved);
                end.push(st);
                items.pop();
                return;
            }
            // Not moved: put the start back.
            if let Some(it) = items.last_mut() {
                it.start = moved;
                it.start.push(st);
            }
            return;
        }
        it.start.push(st);
    }
}

/// For empty nodes, the newline-separated, not indented empty tokens of the separator go to the
/// following node: what is taken off the separator for it.
fn next_item_start(it: &mut Item, at_next_item: bool, map_indent: i64) -> Vec<St> {
    let mut start: Vec<St> = Vec::new();
    if at_next_item
        && it.value.is_none()
        && let Some(sep) = it.sep.as_mut()
    {
        let mut nl: Vec<usize> = Vec::new();
        for (i, st) in sep.iter().enumerate() {
            match st.ty {
                Ty::Newline => nl.push(i),
                Ty::Space => {}
                Ty::Comment => {
                    if st.indent > map_indent {
                        nl.clear();
                    }
                }
                _ => nl.clear(),
            }
        }
        if let Some(&at) = nl.get(1) {
            start = sep.split_off(at);
        }
    }
    start
}

impl Parser<'_> {
    fn len(&self, s: Src) -> usize {
        self.text.src(s).len()
    }

    fn source_token(&self) -> St {
        St {
            ty: self.ty,
            offset: self.offset,
            indent: self.indent,
            src: self.source,
        }
    }

    fn push(&mut self, tok: Tok) -> R {
        if self.stack.len() >= MAX_DEPTH {
            return Err(Declined::TooDeep);
        }
        self.stack.push(tok);
        self.deepest = self.deepest.max(self.stack.len());
        Ok(())
    }

    fn top_ty(&self) -> Option<Ty> {
        self.stack.last().map(Tok::ty)
    }

    fn top(&mut self) -> Result<&mut Tok, Declined> {
        self.stack.last_mut().ok_or(Declined::Internal)
    }

    /// Records the start of each line inside the current source (`onNewLine`).
    fn new_lines_in_source(&mut self) {
        let offset = i64_of(self.offset);
        let src = self.text.src(self.source);
        for (i, &c) in src.iter().enumerate() {
            if c == u16::from(b'\n') {
                self.line_starts.push(offset + i64_of(i) + 1);
            }
        }
    }

    fn next(&mut self, source: Src) -> R {
        self.source = source;
        let len = self.len(source);
        if self.at_scalar {
            self.at_scalar = false;
            self.step()?;
            self.offset += len;
            return Ok(());
        }
        match token_type(self.text.src(source)) {
            None => {
                let error = Tok::Error {
                    offset: self.offset,
                    src: source,
                };
                self.pop(Some(error))?;
                self.offset += len;
            }
            Some(Ty::Scalar) => {
                self.at_new_line = false;
                self.at_scalar = true;
                self.ty = Ty::Scalar;
            }
            Some(ty) => {
                self.ty = ty;
                self.step()?;
                match ty {
                    Ty::Newline => {
                        self.at_new_line = true;
                        self.indent = 0;
                        self.line_starts.push(i64_of(self.offset + len));
                    }
                    Ty::Space => {
                        if self.at_new_line && self.text.src(source).first() == Some(&32) {
                            self.indent += i64_of(len);
                        }
                    }
                    Ty::ExplicitKeyInd | Ty::MapValueInd | Ty::SeqItemInd => {
                        if self.at_new_line {
                            self.indent += i64_of(len);
                        }
                    }
                    Ty::DocMode | Ty::FlowErrorEnd => return Ok(()),
                    _ => self.at_new_line = false,
                }
                self.offset += len;
            }
        }
        Ok(())
    }

    fn step(&mut self) -> R {
        let top = self.top_ty();
        if self.ty == Ty::DocEnd && top != Some(Ty::DocEnd) {
            while !self.stack.is_empty() {
                self.pop(None)?;
            }
            self.push(Tok::DocEnd {
                offset: self.offset,
                src: self.source,
                end: None,
            })?;
            return Ok(());
        }
        match top {
            None => self.stream(),
            Some(Ty::Document) => self.document(),
            Some(Ty::Alias | Ty::Scalar | Ty::SingleQuotedScalar | Ty::DoubleQuotedScalar) => {
                self.scalar()
            }
            Some(Ty::BlockScalar) => self.block_scalar(),
            Some(Ty::BlockMap) => self.block_map(),
            Some(Ty::BlockSeq) => self.block_sequence(),
            Some(Ty::FlowCollection) => self.flow_collection(),
            Some(Ty::DocEnd) => self.document_end(),
            Some(_) => self.pop(None),
        }
    }

    fn pop(&mut self, error: Option<Tok>) -> R {
        let mut token = match error {
            Some(error) => error,
            None => match self.stack.pop() {
                Some(token) => token,
                None => {
                    self.out.push(Tok::Error {
                        offset: self.offset,
                        src: Src::Slice(0, 0),
                    });
                    return Ok(());
                }
            },
        };
        let Some(top) = self.stack.last_mut() else {
            self.out.push(token);
            return Ok(());
        };
        if let Tok::BlockScalar { .. } = token {
            token.set_indent(top.indent().unwrap_or(0));
        } else if matches!(token, Tok::FlowCollection { .. }) && top.ty() == Ty::Document {
            token.set_indent(0);
        }
        if matches!(token, Tok::FlowCollection { .. }) {
            fix_flow_seq_items(&mut token);
        }
        // Where the token goes, and whether the package then moves a trailing empty item of a
        // block collection up to `top`.
        let lifts = matches!(top.ty(), Ty::Document | Ty::BlockMap | Ty::BlockSeq)
            && is_block_collection(&token);
        match top {
            Tok::Document { value, end, .. } => {
                let lifted = if lifts { lift_last(&mut token) } else { None };
                *value = Some(Box::new(token));
                if let Some(start) = lifted {
                    *end = Some(start);
                }
            }
            Tok::BlockScalar { props, .. } => props.push(token),
            Tok::BlockMap { items, .. } => {
                let Some(it) = items.last_mut() else {
                    return Err(Declined::Internal);
                };
                if it.value.is_some() {
                    items.push(Item {
                        key: Some(Box::new(token)),
                        sep: Some(Vec::new()),
                        ..Item::default()
                    });
                    self.on_key_line = true;
                    return Ok(());
                } else if it.sep.is_some() {
                    let lifted = if lifts { lift_last(&mut token) } else { None };
                    it.value = Some(Box::new(token));
                    if let Some(start) = lifted {
                        items.push(Item::start(start));
                    }
                } else {
                    it.key = Some(Box::new(token));
                    it.sep = Some(Vec::new());
                    self.on_key_line = !it.explicit_key;
                    return Ok(());
                }
            }
            Tok::BlockSeq { items, .. } => {
                let lifted = if lifts { lift_last(&mut token) } else { None };
                match items.last_mut() {
                    Some(it) if it.value.is_none() => it.value = Some(Box::new(token)),
                    _ => items.push(Item {
                        value: Some(Box::new(token)),
                        ..Item::default()
                    }),
                }
                if let Some(start) = lifted {
                    items.push(Item::start(start));
                }
            }
            Tok::FlowCollection { items, .. } => {
                match items.last_mut() {
                    Some(it) if it.value.is_none() => {
                        if it.sep.is_some() {
                            it.value = Some(Box::new(token));
                        } else {
                            it.key = Some(Box::new(token));
                            it.sep = Some(Vec::new());
                        }
                    }
                    _ => items.push(Item {
                        key: Some(Box::new(token)),
                        sep: Some(Vec::new()),
                        ..Item::default()
                    }),
                }
                return Ok(());
            }
            _ => {
                self.pop(None)?;
                self.pop(Some(token))?;
            }
        }
        Ok(())
    }

    fn stream(&mut self) -> R {
        match self.ty {
            Ty::DirectiveLine => self.out.push(Tok::Directive {
                offset: self.offset,
                src: self.source,
            }),
            Ty::ByteOrderMark | Ty::Space | Ty::Comment | Ty::Newline => {
                self.out.push(Tok::Source(self.source_token()))
            }
            Ty::DocMode | Ty::DocStart => {
                let mut start = Vec::new();
                if self.ty == Ty::DocStart {
                    start.push(self.source_token());
                }
                self.push(Tok::Document {
                    offset: self.offset,
                    start,
                    value: None,
                    end: None,
                })?;
            }
            _ => self.out.push(Tok::Error {
                offset: self.offset,
                src: self.source,
            }),
        }
        Ok(())
    }

    fn document(&mut self) -> R {
        let st = self.source_token();
        let ty = self.ty;
        let Tok::Document { start, value, .. } = self.stack.last_mut().ok_or(Declined::Internal)?
        else {
            return Err(Declined::Internal);
        };
        if value.is_some() {
            return self.line_end();
        }
        match ty {
            Ty::DocStart => {
                if find_non_empty_index(start).is_some() {
                    self.pop(None)?;
                    self.step()?;
                } else {
                    start.push(st);
                }
                return Ok(());
            }
            Ty::Anchor | Ty::Tag | Ty::Space | Ty::Comment | Ty::Newline => {
                start.push(st);
                return Ok(());
            }
            _ => {}
        }
        match self.start_block_value()? {
            Some(bv) => self.push(bv)?,
            None => self.out.push(Tok::Error {
                offset: self.offset,
                src: self.source,
            }),
        }
        Ok(())
    }

    fn scalar(&mut self) -> R {
        if self.ty == Ty::MapValueInd {
            let n = self.stack.len();
            let start = match n.checked_sub(2).and_then(|i| self.stack.get_mut(i)) {
                Some(parent) => take_first_key_start_props(parent),
                None => return Err(Declined::Internal),
            };
            let st = self.source_token();
            let Some(mut scalar) = self.stack.pop() else {
                return Err(Declined::Internal);
            };
            let sep = match scalar.end_mut() {
                Some(_) => {
                    let mut sep = take_end(&mut scalar);
                    sep.push(st);
                    sep
                }
                None => vec![st],
            };
            let (offset, indent) = (scalar.offset(), scalar.indent().unwrap_or(0));
            self.stack.push(Tok::BlockMap {
                offset,
                indent,
                items: vec![Item {
                    start,
                    key: Some(Box::new(scalar)),
                    sep: Some(sep),
                    ..Item::default()
                }],
            });
            self.on_key_line = true;
            Ok(())
        } else {
            self.line_end()
        }
    }

    fn block_scalar(&mut self) -> R {
        let st = self.source_token();
        let ty = self.ty;
        let source = self.source;
        let Tok::BlockScalar { props, src, .. } =
            self.stack.last_mut().ok_or(Declined::Internal)?
        else {
            return Err(Declined::Internal);
        };
        match ty {
            Ty::Space | Ty::Comment | Ty::Newline => {
                props.push(Tok::Source(st));
                Ok(())
            }
            Ty::Scalar => {
                *src = source;
                self.at_new_line = true;
                self.indent = 0;
                self.new_lines_in_source();
                self.pop(None)
            }
            _ => {
                self.pop(None)?;
                self.step()
            }
        }
    }

    fn block_map(&mut self) -> R {
        let st = self.source_token();
        let ty = self.ty;
        let this_indent = self.indent;
        let on_key_line = self.on_key_line;
        let Tok::BlockMap {
            indent: map_indent,
            items,
            ..
        } = self.stack.last_mut().ok_or(Declined::Internal)?
        else {
            return Err(Declined::Internal);
        };
        let map_indent = *map_indent;
        if items.is_empty() {
            return Err(Declined::Internal);
        }
        match ty {
            Ty::Newline => {
                self.on_key_line = false;
                map_newline(items, st);
                return Ok(());
            }
            Ty::Space | Ty::Comment => {
                map_space(items, st, ty == Ty::Comment && this_indent > map_indent);
                return Ok(());
            }
            _ => {}
        }
        let Some(it) = items.last_mut() else {
            return Err(Declined::Internal);
        };
        if this_indent >= map_indent {
            let at_map_indent = !on_key_line && this_indent == map_indent;
            let at_next_item =
                at_map_indent && (it.sep.is_some() || it.explicit_key) && ty != Ty::SeqItemInd;
            let mut start = next_item_start(it, at_next_item, map_indent);
            match ty {
                Ty::Anchor | Ty::Tag => {
                    if at_next_item || it.value.is_some() {
                        start.push(st);
                        items.push(Item::start(start));
                        self.on_key_line = true;
                    } else if let Some(sep) = it.sep.as_mut() {
                        sep.push(st);
                    } else {
                        it.start.push(st);
                    }
                    return Ok(());
                }
                Ty::ExplicitKeyInd => return self.map_explicit_key(st, start, at_next_item),
                Ty::MapValueInd => return self.map_value_indicator(st, start, at_next_item),
                Ty::Alias | Ty::Scalar | Ty::SingleQuotedScalar | Ty::DoubleQuotedScalar => {
                    return self.map_scalar(start, at_next_item);
                }
                _ => {
                    let explicit_key = it.explicit_key;
                    let same_line_key = it
                        .sep
                        .as_deref()
                        .is_some_and(|sep| !includes_token(sep, Ty::Newline));
                    // `start` is used only below; hold it while `startBlockValue` reads `self`.
                    if let Some(bv) = self.start_block_value()? {
                        if bv.ty() == Ty::BlockSeq {
                            if !explicit_key && same_line_key {
                                let error = Tok::Error {
                                    offset: self.offset,
                                    src: self.source,
                                };
                                return self.pop(Some(error));
                            }
                        } else if at_map_indent
                            && let Some(Tok::BlockMap { items, .. }) = self.stack.last_mut()
                        {
                            items.push(Item::start(start));
                        }
                        return self.push(bv);
                    }
                }
            }
        }
        self.pop(None)?;
        self.step()
    }

    /// A scalar in a block map: the key of a new item, a value, or the key of the item being read.
    fn map_scalar(&mut self, start: Vec<St>, at_next_item: bool) -> R {
        let fs = self.flow_scalar_token();
        // Re-borrow the map: `flow_scalar_token` read `self`.
        let Some(Tok::BlockMap { items, .. }) = self.stack.last_mut() else {
            return Err(Declined::Internal);
        };
        let Some(it) = items.last_mut() else {
            return Err(Declined::Internal);
        };
        if at_next_item || it.value.is_some() {
            items.push(Item {
                start,
                key: Some(Box::new(fs)),
                sep: Some(Vec::new()),
                ..Item::default()
            });
            self.on_key_line = true;
        } else if it.sep.is_some() {
            self.push(fs)?;
        } else {
            it.key = Some(Box::new(fs));
            it.sep = Some(Vec::new());
            self.on_key_line = true;
        }
        Ok(())
    }

    /// A block map of one item opened at the current indentation (a key with its separator).
    fn push_map_of(&mut self, offset: usize, item: Item) -> R {
        let indent = self.indent;
        self.push(Tok::BlockMap {
            offset,
            indent,
            items: vec![item],
        })
    }

    /// `?` in a block map: an explicit key, opening an item (or a map of its own).
    fn map_explicit_key(&mut self, st: St, mut start: Vec<St>, at_next_item: bool) -> R {
        let this_indent = self.indent;
        let Some(Tok::BlockMap { items, .. }) = self.stack.last_mut() else {
            return Err(Declined::Internal);
        };
        let Some(it) = items.last_mut() else {
            return Err(Declined::Internal);
        };
        if it.sep.is_none() && !it.explicit_key {
            it.start.push(st);
            it.explicit_key = true;
        } else if at_next_item || it.value.is_some() {
            start.push(st);
            items.push(Item {
                start,
                explicit_key: true,
                ..Item::default()
            });
        } else {
            self.push(Tok::BlockMap {
                offset: self.offset,
                indent: this_indent,
                items: vec![Item {
                    start: vec![st],
                    explicit_key: true,
                    ..Item::default()
                }],
            })?;
        }
        self.on_key_line = true;
        Ok(())
    }

    /// `:` in a block map: the separator of the key read so far, or of a new item, or a map of
    /// its own.
    fn map_value_indicator(&mut self, st: St, start: Vec<St>, at_next_item: bool) -> R {
        let offset = self.offset;
        let Some(Tok::BlockMap { items, .. }) = self.stack.last_mut() else {
            return Err(Declined::Internal);
        };
        let Some(it) = items.last_mut() else {
            return Err(Declined::Internal);
        };
        if it.explicit_key {
            if it.sep.is_none() {
                if includes_token(&it.start, Ty::Newline) {
                    it.key = None;
                    it.sep = Some(vec![st]);
                } else {
                    let start = first_key_start_props(&mut it.start);
                    self.push_map_of(
                        offset,
                        Item {
                            start,
                            key: None,
                            sep: Some(vec![st]),
                            ..Item::default()
                        },
                    )?;
                }
            } else if it.value.is_some() {
                items.push(Item {
                    key: None,
                    sep: Some(vec![st]),
                    ..Item::default()
                });
            } else if it
                .sep
                .as_deref()
                .is_some_and(|sep| includes_token(sep, Ty::MapValueInd))
            {
                self.push_map_of(
                    offset,
                    Item {
                        start,
                        key: None,
                        sep: Some(vec![st]),
                        ..Item::default()
                    },
                )?;
            } else if it.key.as_deref().is_some_and(Tok::is_flow_token)
                && !it
                    .sep
                    .as_deref()
                    .is_some_and(|sep| includes_token(sep, Ty::Newline))
            {
                let start = first_key_start_props(&mut it.start);
                let key = it.key.take();
                let mut sep = it.sep.take().unwrap_or_default();
                sep.push(st);
                self.push_map_of(
                    offset,
                    Item {
                        start,
                        key,
                        sep: Some(sep),
                        ..Item::default()
                    },
                )?;
            } else if !start.is_empty() {
                // Not actually at the next item.
                if let Some(sep) = it.sep.as_mut() {
                    sep.extend(start);
                    sep.push(st);
                }
            } else if let Some(sep) = it.sep.as_mut() {
                sep.push(st);
            }
        } else if it.sep.is_none() {
            it.key = None;
            it.sep = Some(vec![st]);
        } else if it.value.is_some() || at_next_item {
            items.push(Item {
                start,
                key: None,
                sep: Some(vec![st]),
                ..Item::default()
            });
        } else if it
            .sep
            .as_deref()
            .is_some_and(|sep| includes_token(sep, Ty::MapValueInd))
        {
            self.push_map_of(
                offset,
                Item {
                    start: Vec::new(),
                    key: None,
                    sep: Some(vec![st]),
                    ..Item::default()
                },
            )?;
        } else if let Some(sep) = it.sep.as_mut() {
            sep.push(st);
        }
        self.on_key_line = true;
        Ok(())
    }

    fn block_sequence(&mut self) -> R {
        let st = self.source_token();
        let ty = self.ty;
        let this_indent = self.indent;
        let Tok::BlockSeq {
            indent: seq_indent,
            items,
            ..
        } = self.stack.last_mut().ok_or(Declined::Internal)?
        else {
            return Err(Declined::Internal);
        };
        let seq_indent = *seq_indent;
        let n_items = items.len();
        let Some(it) = items.last_mut() else {
            return Err(Declined::Internal);
        };
        match ty {
            Ty::Newline => {
                if let Some(value) = it.value.as_deref_mut() {
                    match value.end_mut() {
                        Some(end) if end.last().map(|st| st.ty) == Some(Ty::Comment) => {
                            end.push(st)
                        }
                        _ => items.push(Item::start(vec![st])),
                    }
                } else {
                    it.start.push(st);
                }
                return Ok(());
            }
            Ty::Space | Ty::Comment => {
                if it.value.is_some() {
                    items.push(Item::start(vec![st]));
                } else {
                    let indented_comment = ty == Ty::Comment
                        && this_indent > seq_indent
                        && it
                            .start
                            .iter()
                            .all(|st| matches!(st.ty, Ty::Newline | Ty::Space));
                    if indented_comment && n_items >= 2 {
                        let has_end = items
                            .get_mut(n_items - 2)
                            .and_then(|prev| prev.value.as_deref_mut())
                            .and_then(Tok::end_mut)
                            .is_some();
                        if has_end {
                            let moved = items.pop().map(|it| it.start).unwrap_or_default();
                            if let Some(end) = items
                                .last_mut()
                                .and_then(|prev| prev.value.as_deref_mut())
                                .and_then(Tok::end_mut)
                            {
                                end.extend(moved);
                                end.push(st);
                            }
                            return Ok(());
                        }
                    }
                    if let Some(it) = items.last_mut() {
                        it.start.push(st);
                    }
                }
                return Ok(());
            }
            Ty::Anchor | Ty::Tag => {
                if it.value.is_none() && this_indent > seq_indent {
                    it.start.push(st);
                    return Ok(());
                }
            }
            Ty::SeqItemInd if this_indent == seq_indent => {
                if it.value.is_some() || includes_token(&it.start, Ty::SeqItemInd) {
                    items.push(Item::start(vec![st]));
                } else {
                    it.start.push(st);
                }
                return Ok(());
            }
            _ => {}
        }
        if this_indent > seq_indent
            && let Some(bv) = self.start_block_value()?
        {
            return self.push(bv);
        }
        self.pop(None)?;
        self.step()
    }

    fn flow_collection(&mut self) -> R {
        let st = self.source_token();
        let ty = self.ty;
        if ty == Ty::FlowErrorEnd {
            loop {
                self.pop(None)?;
                if self.top_ty() != Some(Ty::FlowCollection) {
                    break;
                }
            }
            return Ok(());
        }
        let Tok::FlowCollection { end, .. } = self.stack.last_mut().ok_or(Declined::Internal)?
        else {
            return Err(Declined::Internal);
        };
        if end.is_empty() {
            self.open_flow_collection(st, ty)
        } else {
            self.closed_flow_collection(st, ty)
        }
    }

    /// A token inside a flow collection that has not closed: joins its last item, opens a new
    /// one, closes it, or starts a value of its own.
    fn open_flow_collection(&mut self, st: St, ty: Ty) -> R {
        let Tok::FlowCollection { items, end, .. } =
            self.stack.last_mut().ok_or(Declined::Internal)?
        else {
            return Err(Declined::Internal);
        };
        let it = items.last_mut();
        match ty {
            Ty::Comma | Ty::ExplicitKeyInd => {
                match it {
                    Some(it) if it.sep.is_none() => it.start.push(st),
                    _ => items.push(Item::start(vec![st])),
                }
                return Ok(());
            }
            Ty::MapValueInd => {
                match it {
                    Some(it) if it.value.is_none() => match it.sep.as_mut() {
                        Some(sep) => sep.push(st),
                        None => {
                            it.key = None;
                            it.sep = Some(vec![st]);
                        }
                    },
                    _ => items.push(Item {
                        key: None,
                        sep: Some(vec![st]),
                        ..Item::default()
                    }),
                }
                return Ok(());
            }
            Ty::Space | Ty::Comment | Ty::Newline | Ty::Anchor | Ty::Tag => {
                match it {
                    Some(it) if it.value.is_none() => match it.sep.as_mut() {
                        Some(sep) => sep.push(st),
                        None => it.start.push(st),
                    },
                    _ => items.push(Item::start(vec![st])),
                }
                return Ok(());
            }
            Ty::Alias | Ty::Scalar | Ty::SingleQuotedScalar | Ty::DoubleQuotedScalar => {
                let fs = self.flow_scalar_token();
                let Some(Tok::FlowCollection { items, .. }) = self.stack.last_mut() else {
                    return Err(Declined::Internal);
                };
                match items.last_mut() {
                    Some(it) if it.value.is_none() => {
                        if it.sep.is_some() {
                            return self.push(fs);
                        }
                        it.key = Some(Box::new(fs));
                        it.sep = Some(Vec::new());
                    }
                    _ => items.push(Item {
                        key: Some(Box::new(fs)),
                        sep: Some(Vec::new()),
                        ..Item::default()
                    }),
                }
                return Ok(());
            }
            Ty::FlowMapEnd | Ty::FlowSeqEnd => {
                end.push(st);
                return Ok(());
            }
            _ => {}
        }
        match self.start_block_value()? {
            Some(bv) => self.push(bv),
            None => {
                self.pop(None)?;
                self.step()
            }
        }
    }

    /// A token after a flow collection closed: it ends the collection, makes it the key of a
    /// block map (`:`), or ends the line.
    fn closed_flow_collection(&mut self, st: St, ty: Ty) -> R {
        let n = self.stack.len();
        let Some(parent) = n.checked_sub(2).and_then(|i| self.stack.get(i)) else {
            return Err(Declined::Internal);
        };
        let (parent_ty, parent_indent) = (parent.ty(), parent.indent());
        let fc_indent = self.stack.last().and_then(Tok::indent);
        let parent_last_has_sep = match parent {
            Tok::BlockMap { items, .. } => items.last().is_some_and(|it| it.sep.is_some()),
            _ => false,
        };
        if parent_ty == Ty::BlockMap
            && ((ty == Ty::MapValueInd && parent_indent == fc_indent)
                || (ty == Ty::Newline && !parent_last_has_sep))
        {
            self.pop(None)?;
            self.step()
        } else if ty == Ty::MapValueInd && parent_ty != Ty::FlowCollection {
            let start = match self.stack.get_mut(n - 2) {
                Some(parent) => take_first_key_start_props(parent),
                None => return Err(Declined::Internal),
            };
            let Some(mut fc) = self.stack.pop() else {
                return Err(Declined::Internal);
            };
            fix_flow_seq_items(&mut fc);
            let mut sep = match &mut fc {
                Tok::FlowCollection { end, .. } => end.split_off(1.min(end.len())),
                _ => Vec::new(),
            };
            sep.push(st);
            let (offset, indent) = (fc.offset(), fc.indent().unwrap_or(0));
            self.stack.push(Tok::BlockMap {
                offset,
                indent,
                items: vec![Item {
                    start,
                    key: Some(Box::new(fc)),
                    sep: Some(sep),
                    ..Item::default()
                }],
            });
            self.on_key_line = true;
            Ok(())
        } else {
            self.line_end()
        }
    }

    /// `flowScalar(this.type)`.
    fn flow_scalar_token(&mut self) -> Tok {
        self.new_lines_in_source();
        Tok::FlowScalar {
            ty: self.ty,
            offset: self.offset,
            indent: self.indent,
            src: self.source,
            end: None,
        }
    }

    /// `startBlockValue(parent)`, where the parent is the top of the stack.
    fn start_block_value(&mut self) -> Result<Option<Tok>, Declined> {
        let st = self.source_token();
        Ok(Some(match self.ty {
            Ty::Alias | Ty::Scalar | Ty::SingleQuotedScalar | Ty::DoubleQuotedScalar => {
                self.flow_scalar_token()
            }
            Ty::BlockScalarHeader => Tok::BlockScalar {
                offset: self.offset,
                indent: self.indent,
                props: vec![Tok::Source(st)],
                src: Src::Slice(0, 0),
            },
            Ty::FlowMapStart | Ty::FlowSeqStart => Tok::FlowCollection {
                offset: self.offset,
                indent: self.indent,
                start: st,
                items: Vec::new(),
                end: Vec::new(),
            },
            Ty::SeqItemInd => Tok::BlockSeq {
                offset: self.offset,
                indent: self.indent,
                items: vec![Item::start(vec![st])],
            },
            Ty::ExplicitKeyInd => {
                self.on_key_line = true;
                let mut start = take_first_key_start_props(self.top()?);
                start.push(st);
                Tok::BlockMap {
                    offset: self.offset,
                    indent: self.indent,
                    items: vec![Item {
                        start,
                        explicit_key: true,
                        ..Item::default()
                    }],
                }
            }
            Ty::MapValueInd => {
                self.on_key_line = true;
                let start = take_first_key_start_props(self.top()?);
                Tok::BlockMap {
                    offset: self.offset,
                    indent: self.indent,
                    items: vec![Item {
                        start,
                        key: None,
                        sep: Some(vec![st]),
                        ..Item::default()
                    }],
                }
            }
            _ => return Ok(None),
        }))
    }

    fn document_end(&mut self) -> R {
        let st = self.source_token();
        let ty = self.ty;
        if ty != Ty::DocMode {
            self.top()?.push_end(st);
            if ty == Ty::Newline {
                self.pop(None)?;
            }
        }
        Ok(())
    }

    fn line_end(&mut self) -> R {
        match self.ty {
            Ty::Comma
            | Ty::DocStart
            | Ty::DocEnd
            | Ty::FlowSeqEnd
            | Ty::FlowMapEnd
            | Ty::MapValueInd => {
                self.pop(None)?;
                self.step()
            }
            ty => {
                if ty == Ty::Newline {
                    self.on_key_line = false;
                }
                let st = self.source_token();
                self.top()?.push_end(st);
                if ty == Ty::Newline {
                    self.pop(None)?;
                }
                Ok(())
            }
        }
    }
}

/// `scalar.end`, removed (`delete scalar.end`).
fn take_end(tok: &mut Tok) -> Vec<St> {
    match tok {
        Tok::FlowScalar { end, .. } | Tok::Document { end, .. } | Tok::DocEnd { end, .. } => {
            end.take().unwrap_or_default()
        }
        Tok::FlowCollection { end, .. } => std::mem::take(end),
        _ => Vec::new(),
    }
}

/// The trailing empty item of a popped block collection that the package moves up to its parent:
/// removed from `token`, its start returned.
fn lift_last(token: &mut Tok) -> Option<Vec<St>> {
    let indent = token.indent().unwrap_or(0);
    let items = token.items_mut()?;
    let last = items.last()?;
    let lifts = last.sep.is_none()
        && last.value.is_none()
        && !last.start.is_empty()
        && find_non_empty_index(&last.start).is_none()
        && (indent == 0
            || last
                .start
                .iter()
                .all(|st| st.ty != Ty::Comment || st.indent < indent));
    if lifts {
        items.pop().map(|it| it.start)
    } else {
        None
    }
}
