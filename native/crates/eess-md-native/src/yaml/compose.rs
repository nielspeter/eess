//! The `yaml` package's composer (`compose/*.js`), as far as it decides the errors it reports and
//! the shape of the document: nodes keep their ranges, scalar values (for key equality), and the
//! few comment and tag facts a tag's resolve reads.
use super::Declined;
use super::cst::{Item, Src, St, Text, Tok, Ty};
use super::directives::{Directives, Version};
use super::schema::{self, CollLookup, CollTag, ScalarTag, StrVal, Value};
use crate::num::{i64_of, usize_of};

/// The `yaml` package's error codes a front-matter block can produce.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    AliasProps,
    BadAlias,
    BadDirective,
    BadDqEscape,
    BadIndent,
    BadPropOrder,
    BadScalarStart,
    BlockAsImplicitKey,
    BlockInFlow,
    DuplicateKey,
    Impossible,
    KeyOver1024Chars,
    MissingChar,
    MultilineImplicitKey,
    MultipleAnchors,
    MultipleDocs,
    MultipleTags,
    TabAsIndent,
    TagResolveFailed,
    UnexpectedToken,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Code::AliasProps => "ALIAS_PROPS",
            Code::BadAlias => "BAD_ALIAS",
            Code::BadDirective => "BAD_DIRECTIVE",
            Code::BadDqEscape => "BAD_DQ_ESCAPE",
            Code::BadIndent => "BAD_INDENT",
            Code::BadPropOrder => "BAD_PROP_ORDER",
            Code::BadScalarStart => "BAD_SCALAR_START",
            Code::BlockAsImplicitKey => "BLOCK_AS_IMPLICIT_KEY",
            Code::BlockInFlow => "BLOCK_IN_FLOW",
            Code::DuplicateKey => "DUPLICATE_KEY",
            Code::Impossible => "IMPOSSIBLE",
            Code::KeyOver1024Chars => "KEY_OVER_1024_CHARS",
            Code::MissingChar => "MISSING_CHAR",
            Code::MultilineImplicitKey => "MULTILINE_IMPLICIT_KEY",
            Code::MultipleAnchors => "MULTIPLE_ANCHORS",
            Code::MultipleDocs => "MULTIPLE_DOCS",
            Code::MultipleTags => "MULTIPLE_TAGS",
            Code::TabAsIndent => "TAB_AS_INDENT",
            Code::TagResolveFailed => "TAG_RESOLVE_FAILED",
            Code::UnexpectedToken => "UNEXPECTED_TOKEN",
        }
    }
}

/// A parse error: its code and the offset it points at (`pos[0]`).
#[derive(Clone, Copy, Debug)]
pub struct YamlError {
    pub pos: i64,
    pub code: Code,
}

/// A composed node, reduced to what the errors and the verdict read.
pub struct Node {
    pub kind: Kind,
    pub range: [i64; 3],
    /// `node.tag` is set (a scalar's resolved tag name).
    pub tagged: bool,
    pub comment: bool,
    pub comment_before: bool,
}

pub enum Kind {
    Scalar(Value),
    Map(Vec<Pair>),
    Seq(Vec<Node>),
    Alias,
}

pub struct Pair {
    pub key: Node,
    pub value: Option<Node>,
}

impl Node {
    fn scalar_value(&self) -> Option<&Value> {
        match &self.kind {
            Kind::Scalar(v) => Some(v),
            _ => None,
        }
    }
}

const fn u(c: u8) -> u16 {
    c as u16
}

pub struct Ctx<'a> {
    pub text: &'a Text,
    pub at_key: bool,
    pub at_root: bool,
    pub directives: &'a Directives,
    pub version: Version,
    pub errors: &'a mut Vec<YamlError>,
}

/// How deep composing may recurse before the port declines: a backstop, as the parser's own limit
/// ([`super::parser::MAX_DEPTH`], one level a token) keeps the tree shallower than this.
const MAX_COMPOSE_DEPTH: usize = 2 * super::parser::MAX_DEPTH;

impl Ctx<'_> {
    fn error(&mut self, pos: i64, code: Code) {
        self.errors.push(YamlError { pos, code });
    }

    fn src(&self, st: &St) -> &[u16] {
        self.text.src(st.src)
    }

    fn tok_src(&self, tok: &Tok) -> &[u16] {
        tok.src().map_or(&[], |s| self.text.src(s))
    }
}

/// What `resolveProps` returns. `comment` is the comment text (UTF-16), as the package builds it.
pub struct Props {
    pub comma: Option<St>,
    pub found: Option<St>,
    pub comment: Vec<u16>,
    pub has_newline: bool,
    pub anchor: Option<St>,
    pub tag: Option<St>,
    pub newline_after_prop: Option<St>,
    pub end: i64,
    pub start: i64,
}

/// What `resolveProps` is told about the token after the props.
#[derive(Clone, Copy)]
pub struct Next {
    ty: Ty,
    offset: i64,
    empty_scalar: bool,
}

fn next_of(text: &Text, tok: Option<&Tok>) -> Option<Next> {
    tok.map(|t| Next {
        ty: t.ty(),
        offset: i64_of(t.offset()),
        empty_scalar: t.ty() == Ty::Scalar && t.src().is_none_or(|s| text.src(s).is_empty()),
    })
}

/// The token after an item's props: its key, else the first token of its separator.
fn next_of_item(text: &Text, item: &Item) -> Option<Next> {
    match item.key.as_deref() {
        Some(k) => next_of(text, Some(k)),
        None => next_of_st(text, item.sep.as_deref().and_then(|s| s.first())),
    }
}

fn next_of_st(text: &Text, st: Option<&St>) -> Option<Next> {
    st.map(|st| Next {
        ty: st.ty,
        offset: i64_of(st.offset),
        empty_scalar: st.ty == Ty::Scalar && text.src(st.src).is_empty(),
    })
}

impl PropsOpts {
    /// The options of a block collection's props (`flow: false`).
    fn block(
        indicator: Ty,
        next: Option<Next>,
        offset: i64,
        parent_indent: i64,
        start_on_newline: bool,
    ) -> PropsOpts {
        PropsOpts {
            flow: false,
            indicator,
            next,
            offset,
            parent_indent,
            start_on_newline,
        }
    }
    /// The options of a flow collection's props (`flow: true`, never on a new line).
    fn in_flow(indicator: Ty, next: Option<Next>, offset: i64, parent_indent: i64) -> PropsOpts {
        PropsOpts {
            flow: true,
            indicator,
            next,
            offset,
            parent_indent,
            start_on_newline: false,
        }
    }
}

pub struct PropsOpts {
    pub flow: bool,
    pub indicator: Ty,
    pub next: Option<Next>,
    pub offset: i64,
    pub parent_indent: i64,
    pub start_on_newline: bool,
}

/// What `resolveProps` holds while it reads the tokens before a node.
struct PropsReader {
    at_newline: bool,
    has_space: bool,
    comment: Vec<u16>,
    comment_sep: Vec<u16>,
    has_newline: bool,
    req_space: bool,
    tab: Option<St>,
    anchor: Option<St>,
    tag: Option<St>,
    newline_after_prop: Option<St>,
    comma: Option<St>,
    found: Option<St>,
    start: Option<i64>,
}

impl PropsReader {
    fn new(o: &PropsOpts) -> PropsReader {
        PropsReader {
            at_newline: o.start_on_newline,
            has_space: o.start_on_newline,
            comment: Vec::new(),
            comment_sep: Vec::new(),
            has_newline: false,
            req_space: false,
            tab: None,
            anchor: None,
            tag: None,
            newline_after_prop: None,
            comma: None,
            found: None,
            start: None,
        }
    }

    /// One token: the space a property requires, a tab that indents, then the token itself.
    fn token(&mut self, ctx: &mut Ctx, token: &St, o: &PropsOpts) {
        if self.req_space {
            if !matches!(token.ty, Ty::Space | Ty::Newline | Ty::Comma) {
                ctx.error(i64_of(token.offset), Code::MissingChar);
            }
            self.req_space = false;
        }
        if let Some(t) = self.tab.take()
            && self.at_newline
            && !matches!(token.ty, Ty::Comment | Ty::Newline)
        {
            ctx.error(i64_of(t.offset), Code::TabAsIndent);
        }
        match token.ty {
            Ty::Space => {
                if !o.flow
                    && (o.indicator != Ty::DocStart
                        || o.next.map(|n| n.ty) != Some(Ty::FlowCollection))
                    && ctx.src(token).contains(&u(b'\t'))
                {
                    self.tab = Some(*token);
                }
                self.has_space = true;
            }
            Ty::Comment => self.comment(ctx, token),
            Ty::Newline => self.newline(ctx, token),
            Ty::Anchor | Ty::Tag => self.property(ctx, token),
            ty if ty == o.indicator => {
                if self.anchor.is_some() || self.tag.is_some() {
                    ctx.error(i64_of(token.offset), Code::BadPropOrder);
                }
                if self.found.is_some() {
                    ctx.error(i64_of(token.offset), Code::UnexpectedToken);
                }
                self.found = Some(*token);
                self.at_newline = matches!(o.indicator, Ty::SeqItemInd | Ty::ExplicitKeyInd);
                self.has_space = false;
            }
            Ty::Comma if o.flow => {
                if self.comma.is_some() {
                    ctx.error(i64_of(token.offset), Code::UnexpectedToken);
                }
                self.comma = Some(*token);
                self.at_newline = false;
                self.has_space = false;
            }
            _ => {
                ctx.error(i64_of(token.offset), Code::UnexpectedToken);
                self.at_newline = false;
                self.has_space = false;
            }
        }
    }

    fn comment(&mut self, ctx: &mut Ctx, token: &St) {
        if !self.has_space {
            ctx.error(i64_of(token.offset), Code::MissingChar);
        }
        let src = ctx.src(token);
        let cb: Vec<u16> = match src.get(1..) {
            Some(rest) if !rest.is_empty() => rest.to_vec(),
            _ => vec![u(b' ')],
        };
        if self.comment.is_empty() {
            self.comment = cb;
        } else {
            self.comment.extend_from_slice(&self.comment_sep);
            self.comment.extend(cb);
        }
        self.comment_sep.clear();
        self.at_newline = false;
    }

    fn newline(&mut self, ctx: &mut Ctx, token: &St) {
        if self.at_newline {
            // (Else the package marks `spaceBefore`, which no error reads.)
            if !self.comment.is_empty() {
                let src = ctx.src(token).to_vec();
                self.comment.extend(src);
            }
        } else {
            let src = ctx.src(token).to_vec();
            self.comment_sep.extend(src);
        }
        self.at_newline = true;
        self.has_newline = true;
        if self.anchor.is_some() || self.tag.is_some() {
            self.newline_after_prop = Some(*token);
        }
        self.has_space = true;
    }

    /// An anchor or a tag (a second of either is an error); `Anchor ending in : is ambiguous` is
    /// a warning.
    fn property(&mut self, ctx: &mut Ctx, token: &St) {
        let (held, twice) = if token.ty == Ty::Anchor {
            (&mut self.anchor, Code::MultipleAnchors)
        } else {
            (&mut self.tag, Code::MultipleTags)
        };
        if held.is_some() {
            ctx.error(i64_of(token.offset), twice);
        }
        *held = Some(*token);
        self.start.get_or_insert(i64_of(token.offset));
        self.at_newline = false;
        self.has_space = false;
        self.req_space = true;
    }

    /// The props: the space a property requires before the next token, and a tab that indents
    /// the line of a block node.
    fn finish(self, ctx: &mut Ctx, tokens: &[St], o: &PropsOpts) -> Props {
        let end = match tokens.last() {
            Some(last) => i64_of(last.offset) + i64_of(ctx.src(last).len()),
            None => o.offset,
        };
        if self.req_space
            && let Some(next) = o.next
            && !matches!(next.ty, Ty::Space | Ty::Newline | Ty::Comma)
            && (next.ty != Ty::Scalar || !next.empty_scalar)
        {
            ctx.error(next.offset, Code::MissingChar);
        }
        if let Some(t) = self.tab
            && ((self.at_newline && t.indent <= o.parent_indent)
                || matches!(o.next.map(|n| n.ty), Some(Ty::BlockMap | Ty::BlockSeq)))
        {
            ctx.error(i64_of(t.offset), Code::TabAsIndent);
        }
        Props {
            comma: self.comma,
            found: self.found,
            comment: self.comment,
            has_newline: self.has_newline,
            anchor: self.anchor,
            tag: self.tag,
            newline_after_prop: self.newline_after_prop,
            end,
            start: self.start.unwrap_or(end),
        }
    }
}

/// `resolveProps`.
pub fn resolve_props(ctx: &mut Ctx, tokens: &[St], o: &PropsOpts) -> Props {
    let mut reader = PropsReader::new(o);
    for token in tokens {
        reader.token(ctx, token, o);
    }
    reader.finish(ctx, tokens, o)
}

/// `resolveEnd`: whether it found a comment, and the offset after the tokens.
pub fn resolve_end(
    ctx: &mut Ctx,
    end: Option<&[St]>,
    mut offset: i64,
    req_space: bool,
) -> (bool, i64) {
    let mut comment = false;
    if let Some(end) = end {
        let mut has_space = false;
        for token in end {
            match token.ty {
                Ty::Space => has_space = true,
                Ty::Comment => {
                    if req_space && !has_space {
                        ctx.error(i64_of(token.offset), Code::MissingChar);
                    }
                    comment = true;
                }
                Ty::Newline => has_space = true,
                _ => ctx.error(i64_of(token.offset), Code::UnexpectedToken),
            }
            offset += i64_of(ctx.src(token).len());
        }
    }
    (comment, offset)
}

/// `containsNewline(key)`.
fn contains_newline(text: &Text, key: Option<&Tok>) -> Option<bool> {
    let key = key?;
    Some(match key {
        Tok::FlowScalar { src, end, .. } => {
            text.src(*src).contains(&u(b'\n'))
                || end
                    .as_ref()
                    .is_some_and(|end| end.iter().any(|st| st.ty == Ty::Newline))
        }
        Tok::FlowCollection { items, .. } => items.iter().any(|it| {
            it.start.iter().any(|st| st.ty == Ty::Newline)
                || it
                    .sep
                    .as_ref()
                    .is_some_and(|sep| sep.iter().any(|st| st.ty == Ty::Newline))
                || contains_newline(text, it.key.as_deref()) == Some(true)
                || contains_newline(text, it.value.as_deref()) == Some(true)
        }),
        _ => true,
    })
}

/// `emptyScalarPosition(offset, before, null)`.
fn empty_scalar_position(text: &Text, mut offset: i64, before: Option<&[St]>) -> i64 {
    if let Some(before) = before {
        let mut i = i64_of(before.len()) - 1;
        while i >= 0 {
            let Some(st) = before.get(usize_of(i)) else {
                break;
            };
            match st.ty {
                Ty::Space | Ty::Comment | Ty::Newline => {
                    offset -= i64_of(text.src(st.src).len());
                    i -= 1;
                    continue;
                }
                _ => {}
            }
            i += 1;
            while let Some(st) = before.get(usize_of(i)).filter(|st| st.ty == Ty::Space) {
                offset += i64_of(text.src(st.src).len());
                i += 1;
            }
            break;
        }
    }
    offset
}

/// `composeNode`.
pub fn compose_node(
    ctx: &mut Ctx,
    token: &Tok,
    props: &Props,
    depth: usize,
) -> Result<Node, Declined> {
    if depth > MAX_COMPOSE_DEPTH {
        return Err(Declined::TooDeep);
    }
    let mut node: Option<Node> = None;
    match token.ty() {
        Ty::Alias => {
            node = Some(compose_alias(ctx, token));
            if props.anchor.is_some() || props.tag.is_some() {
                ctx.error(i64_of(token.offset()), Code::AliasProps);
            }
        }
        Ty::Scalar | Ty::SingleQuotedScalar | Ty::DoubleQuotedScalar | Ty::BlockScalar => {
            node = Some(compose_scalar(ctx, token, props.tag.as_ref())?);
        }
        Ty::BlockMap | Ty::BlockSeq | Ty::FlowCollection => {
            node = Some(compose_collection(ctx, token, props, depth)?);
        }
        _ => {
            ctx.error(i64_of(token.offset()), Code::UnexpectedToken);
        }
    }
    let mut node = match node {
        Some(node) => node,
        None => compose_empty_node(ctx, i64_of(token.offset()), None, props)?,
    };
    if let Some(anchor) = &props.anchor
        && ctx.src(anchor).len() == 1
        && !matches!(node.kind, Kind::Alias)
    {
        // `node.anchor = anchor.source.substring(1)` is empty.
        ctx.error(i64_of(anchor.offset), Code::BadAlias);
    }
    if !props.comment.is_empty() {
        let empty_plain =
            token.ty() == Ty::Scalar && token.src().is_none_or(|s| ctx.text.src(s).is_empty());
        if empty_plain {
            node.comment = true;
        } else {
            node.comment_before = true;
        }
    }
    Ok(node)
}

/// `composeEmptyNode`.
pub fn compose_empty_node(
    ctx: &mut Ctx,
    offset: i64,
    before: Option<&[St]>,
    props: &Props,
) -> Result<Node, Declined> {
    let at = empty_scalar_position(ctx.text, offset, before);
    let mut node = compose_plain_scalar(ctx, &[], at, None, props.tag.as_ref())?;
    if let Some(anchor) = &props.anchor
        && ctx.src(anchor).len() == 1
    {
        ctx.error(i64_of(anchor.offset), Code::BadAlias);
    }
    if !props.comment.is_empty() {
        node.comment = true;
        node.range[2] = props.end;
    }
    Ok(node)
}

fn compose_alias(ctx: &mut Ctx, token: &Tok) -> Node {
    let src = ctx.tok_src(token).to_vec();
    let offset = i64_of(token.offset());
    if src.len() <= 1 {
        ctx.error(offset, Code::BadAlias);
    }
    // `Alias ending in : is ambiguous` is a warning.
    let value_end = offset + i64_of(src.len());
    let end = match token {
        Tok::FlowScalar { end, .. } => end.as_deref(),
        _ => None,
    };
    let (_, re_offset) = resolve_end(ctx, end, value_end, true);
    Node {
        kind: Kind::Alias,
        range: [offset, value_end, re_offset],
        tagged: false,
        comment: false,
        comment_before: false,
    }
}

/// `composeScalar` for a token of the tree.
fn compose_scalar(ctx: &mut Ctx, token: &Tok, tag: Option<&St>) -> Result<Node, Declined> {
    match token {
        Tok::BlockScalar { .. } => {
            let resolved = resolve_block_scalar(ctx, token);
            finish_scalar(ctx, resolved, false, i64_of(token.offset()), tag)
        }
        Tok::FlowScalar {
            ty,
            offset,
            src,
            end,
            ..
        } => {
            let text = ctx.text;
            let source = text.src(*src);
            let at = match src {
                Src::Slice(from, _) => *from,
                Src::Ctl(_) => 0,
            };
            let resolved =
                resolve_flow_scalar(ctx, *ty, i64_of(*offset), source, at, end.as_deref());
            finish_scalar(ctx, resolved, *ty == Ty::Scalar, i64_of(*offset), tag)
        }
        _ => Err(Declined::Internal),
    }
}

/// `composeScalar` for an empty plain scalar (`composeEmptyNode`'s token).
fn compose_plain_scalar(
    ctx: &mut Ctx,
    source: &[u16],
    offset: i64,
    end: Option<&[St]>,
    tag: Option<&St>,
) -> Result<Node, Declined> {
    let resolved = resolve_flow_scalar(ctx, Ty::Scalar, offset, source, 0, end);
    finish_scalar(ctx, resolved, true, offset, tag)
}

struct Resolved {
    value: StrVal,
    comment: bool,
    range: [i64; 3],
}

fn finish_scalar(
    ctx: &mut Ctx,
    r: Resolved,
    plain: bool,
    token_offset: i64,
    tag_token: Option<&St>,
) -> Result<Node, Declined> {
    let tag_name = match tag_token {
        Some(t) => {
            let (name, failed) = ctx.directives.tag_name(ctx.src(t));
            if failed {
                ctx.error(i64_of(t.offset), Code::TagResolveFailed);
            }
            name.filter(|n| !n.is_empty())
        }
        None => None,
    };
    let text = ctx.text;
    let units = r.value.get(text);
    let tag = if let Some(name) = &tag_name {
        let (tag, unresolved) = schema::scalar_tag_by_name(ctx.version, units, name);
        if unresolved == Some(true)
            && let Some(t) = tag_token
        {
            ctx.error(i64_of(t.offset), Code::TagResolveFailed);
        }
        tag
    } else if plain {
        schema::scalar_tag_by_test(ctx.version, units, ctx.at_key)
    } else {
        ScalarTag::Str
    };
    let value = match schema::resolve(tag, r.value, text) {
        Ok(v) => v,
        Err(value) => {
            let at = tag_token.map_or(token_offset, |t| i64_of(t.offset));
            ctx.error(at, Code::TagResolveFailed);
            Value::Str(value)
        }
    };
    Ok(Node {
        kind: Kind::Scalar(value),
        range: r.range,
        tagged: tag_name.is_some(),
        comment: r.comment,
        comment_before: false,
    })
}

/// `resolveFlowScalar`.
fn resolve_flow_scalar(
    ctx: &mut Ctx,
    ty: Ty,
    offset: i64,
    source: &[u16],
    at: usize,
    end: Option<&[St]>,
) -> Resolved {
    // `at`: where `source` is in the input, for a value that is a part of it unchanged.
    let lf = u(b'\n');
    let value = match ty {
        Ty::Scalar => {
            if let Some(&c) = source.first()
                && b",%|>@`\t".iter().any(|&b| c == u(b))
            {
                ctx.error(offset, Code::BadScalarStart);
            }
            if source.contains(&lf) {
                StrVal::Owned(fold_lines(source))
            } else {
                StrVal::At(at, at + source.len())
            }
        }
        Ty::SingleQuotedScalar => {
            if source.last() != Some(&u(b'\'')) || source.len() == 1 {
                ctx.error(offset + i64_of(source.len()), Code::MissingChar);
            }
            let inner = source.get(1..source.len().saturating_sub(1)).unwrap_or(&[]);
            let quote = u(b'\'');
            if !inner.contains(&lf) && !inner.windows(2).any(|w| w == [quote, quote]) {
                StrVal::At(at + 1, at + 1 + inner.len())
            } else {
                let folded = fold_lines(inner);
                let mut out = Vec::with_capacity(folded.len());
                let mut i = 0;
                while i < folded.len() {
                    let c = folded[i];
                    out.push(c);
                    if c == u(b'\'') && folded.get(i + 1) == Some(&u(b'\'')) {
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                StrVal::Owned(out)
            }
        }
        Ty::DoubleQuotedScalar => StrVal::Owned(double_quoted_value(ctx, offset, source)),
        _ => {
            // Not reached: the package reports a non-flow scalar here.
            ctx.error(offset, Code::UnexpectedToken);
            let e = offset + i64_of(source.len());
            return Resolved {
                value: StrVal::Owned(Vec::new()),
                comment: false,
                range: [offset, e, e],
            };
        }
    };
    let value_end = offset + i64_of(source.len());
    let (comment, re_offset) = resolve_end(ctx, end, value_end, true);
    Resolved {
        value,
        comment,
        range: [offset, value_end, re_offset],
    }
}

fn is_ws(c: u16) -> bool {
    c == u(b' ') || c == u(b'\t')
}

/// `foldLines`, by the shape of its regular expressions: each line's content runs from its first
/// non-blank (the first line from its start) to before the blanks ahead of `\r?\n`.
pub fn fold_lines(s: &[u16]) -> Vec<u16> {
    let lf = u(b'\n');
    let cr = u(b'\r');
    let Some(q0) = s.iter().position(|&c| c == lf) else {
        return s.to_vec();
    };
    let content_end = |c: usize, q: usize| -> usize {
        let t = if q > c && s.get(q - 1) == Some(&cr) {
            q - 1
        } else {
            q
        };
        let mut r = t;
        while r > c && s.get(r - 1).copied().is_some_and(is_ws) {
            r -= 1;
        }
        r
    };
    let r = content_end(0, q0);
    let mut res: Vec<u16> = s.get(..r).unwrap_or(&[]).to_vec();
    let mut sep: Vec<u16> = vec![u(b' ')];
    let mut pos = q0 + 1;
    while let Some(q) = s
        .get(pos..)
        .and_then(|rest| rest.iter().position(|&c| c == lf))
        .map(|p| p + pos)
    {
        let mut c = pos;
        while c < q && s.get(c).copied().is_some_and(is_ws) {
            c += 1;
        }
        let r = content_end(c, q);
        let content = s.get(c..r).unwrap_or(&[]);
        if content.is_empty() {
            if sep == [lf] {
                res.extend_from_slice(&sep);
            } else {
                sep = vec![lf];
            }
        } else {
            res.extend_from_slice(&sep);
            res.extend_from_slice(content);
            sep = vec![u(b' ')];
        }
        pos = q + 1;
    }
    let mut c = pos;
    while c < s.len() && s.get(c).copied().is_some_and(is_ws) {
        c += 1;
    }
    res.extend_from_slice(&sep);
    res.extend_from_slice(s.get(c..).unwrap_or(&[]));
    res
}

fn escape(c: u16) -> Option<&'static [u16]> {
    let b = u8::try_from(c).ok()?;
    Some(match b {
        b'0' => &[0],
        b'a' => &[7],
        b'b' => &[8],
        b'e' => &[0x1b],
        b'f' => &[0x0c],
        b'n' => &[0x0a],
        b'r' => &[0x0d],
        b't' => &[0x09],
        b'v' => &[0x0b],
        b'N' => &[0x85],
        b'_' => &[0xa0],
        b'L' => &[0x2028],
        b'P' => &[0x2029],
        b' ' => &[0x20],
        b'"' => &[0x22],
        b'/' => &[0x2f],
        b'\\' => &[0x5c],
        b'\t' => &[0x09],
        _ => return None,
    })
}

/// `doubleQuotedValue`.
/// `foldNewline` at the line break at `i`: the blank lines after it are kept as line breaks,
/// else it folds to a space; the offset of the last character folded.
fn fold_newline(source: &[u16], i: usize, res: &mut Vec<u16>) -> usize {
    let at = |i: usize| source.get(i).copied();
    let (lf, cr, sp, tab) = (u(b'\n'), u(b'\r'), u(b' '), u(b'\t'));
    let mut fold: Vec<u16> = Vec::new();
    let mut o = i;
    let mut c = at(o + 1);
    while let Some(x) = c.filter(|&x| x == sp || x == tab || x == lf || x == cr) {
        if x == cr && at(o + 2) != Some(lf) {
            break;
        }
        if x == lf {
            fold.push(lf);
        }
        o += 1;
        c = at(o + 1);
    }
    if fold.is_empty() {
        fold.push(sp);
    }
    res.extend(fold);
    o
}

/// `parseCharCode(source, from, length)`: the code point of `length` hex digits at `from`, when
/// they are that many hex digits and name one.
fn parse_char_code(source: &[u16], from: usize, length: usize) -> Option<u32> {
    let cc = source
        .get(from..(from + length).min(source.len()))
        .unwrap_or(&[]);
    let ok = cc.len() == length
        && cc
            .iter()
            .all(|&c| u8::try_from(c).is_ok_and(|c| c.is_ascii_hexdigit()));
    if !ok {
        return None;
    }
    cc.iter()
        .try_fold(0u32, |n, &c| {
            let d = char::from_u32(u32::from(c))?.to_digit(16)?;
            n.checked_mul(16)?.checked_add(d)
        })
        .filter(|&c| c <= 0x10FFFF)
}

fn double_quoted_value(ctx: &mut Ctx, offset: i64, source: &[u16]) -> Vec<u16> {
    let at = |i: usize| source.get(i).copied();
    let (lf, cr, sp, tab) = (u(b'\n'), u(b'\r'), u(b' '), u(b'\t'));
    let mut res: Vec<u16> = Vec::new();
    let mut i: usize = 1;
    while i + 1 < source.len() {
        let ch = at(i).unwrap_or(0);
        if ch == cr && at(i + 1) == Some(lf) {
            i += 1;
            continue;
        }
        if ch == lf {
            i = fold_newline(source, i, &mut res);
        } else if ch == u(b'\\') {
            i += 1;
            let next = at(i);
            if let Some(cc) = next.and_then(escape) {
                res.extend_from_slice(cc);
            } else if next == Some(lf) {
                let mut n = at(i + 1);
                while n == Some(sp) || n == Some(tab) {
                    i += 1;
                    n = at(i + 1);
                }
            } else if next == Some(cr) && at(i + 1) == Some(lf) {
                i += 1;
                let mut n = at(i + 1);
                while n == Some(sp) || n == Some(tab) {
                    i += 1;
                    n = at(i + 1);
                }
            } else if next == Some(u(b'x')) || next == Some(u(b'u')) || next == Some(u(b'U')) {
                let length = if next == Some(u(b'x')) {
                    2
                } else if next == Some(u(b'u')) {
                    4
                } else {
                    8
                };
                match parse_char_code(source, i + 1, length) {
                    Some(code) => {
                        match char::from_u32(code) {
                            // Past the BMP: its two surrogates.
                            Some(ch) => res.extend_from_slice(ch.encode_utf16(&mut [0; 2])),
                            // A lone surrogate (`\uD800`): JavaScript keeps the unit.
                            None => res.extend(u16::try_from(code).ok()),
                        }
                    }
                    None => {
                        // `raw = source.substr(offset - 2, length + 2)`.
                        let from = i - 1;
                        let raw = source
                            .get(from..(from + length + 2).min(source.len()))
                            .unwrap_or(&[]);
                        ctx.error(offset + i64_of(from), Code::BadDqEscape);
                        res.extend_from_slice(raw);
                    }
                }
                i += length;
            } else {
                let raw = source.get(i - 1..(i + 1).min(source.len())).unwrap_or(&[]);
                ctx.error(offset + i64_of(i) - 1, Code::BadDqEscape);
                res.extend_from_slice(raw);
            }
        } else if ch == sp || ch == tab {
            // Trim trailing white space.
            let ws_start = i;
            let mut next = at(i + 1);
            while next == Some(sp) || next == Some(tab) {
                i += 1;
                next = at(i + 1);
            }
            if next != Some(lf) && !(next == Some(cr) && at(i + 2) == Some(lf)) {
                if i > ws_start {
                    res.extend_from_slice(source.get(ws_start..=i).unwrap_or(&[]));
                } else {
                    res.push(ch);
                }
            }
        } else {
            res.push(ch);
        }
        i += 1;
    }
    if source.last() != Some(&u(b'"')) || source.len() == 1 {
        ctx.error(offset + i64_of(source.len()), Code::MissingChar);
    }
    res
}

/// `resolveBlockScalar` (with `parseBlockScalarHeader` and `splitLines`).
/// A block scalar's header: its mode (`|` or `>`), its explicit indentation (0 when none), its
/// chomping (`-`, `+`, or 0), whether a comment follows it, and its length with what follows it.
struct BlockHeader {
    mode: u16,
    indent: usize,
    chomp: u16,
    comment: bool,
    length: i64,
}

/// The header of a block scalar at `start`, and what follows it to the line's end; `None` when
/// there is none (the package's impossible case, reported).
fn block_header(ctx: &mut Ctx, props: &[Tok], start: i64) -> Option<BlockHeader> {
    let header = match props.first() {
        Some(Tok::Source(st)) if st.ty == Ty::BlockScalarHeader => *st,
        first => {
            let at = first.map_or(start, |t| i64_of(t.offset()));
            ctx.error(at, Code::Impossible);
            return None;
        }
    };
    let hsrc = ctx.src(&header).to_vec();
    let mode = hsrc.first().copied().unwrap_or(0);
    let mut indent: usize = 0;
    let mut chomp: u16 = 0;
    let mut error: i64 = -1;
    for (i, &ch) in hsrc.iter().enumerate().skip(1) {
        if chomp == 0 && (ch == u(b'-') || ch == u(b'+')) {
            chomp = ch;
        } else {
            // `Number(ch)`: a digit 1-9 is truthy; anything else is 0 or NaN.
            let n = if (u(b'1')..=u(b'9')).contains(&ch) {
                usize::from(ch - u(b'0'))
            } else {
                0
            };
            if indent == 0 && n != 0 {
                indent = n;
            } else if error == -1 {
                error = start + i64_of(i);
            }
        }
    }
    if error != -1 {
        ctx.error(error, Code::UnexpectedToken);
    }
    let mut has_space = false;
    let mut comment = false;
    let mut length = i64_of(hsrc.len());
    for token in props.iter().skip(1) {
        match token {
            Tok::Source(st) if st.ty == Ty::Space => {
                has_space = true;
                length += i64_of(ctx.src(st).len());
            }
            Tok::Source(st) if st.ty == Ty::Newline => {
                length += i64_of(ctx.src(st).len());
            }
            Tok::Source(st) if st.ty == Ty::Comment => {
                if !has_space {
                    ctx.error(i64_of(st.offset), Code::MissingChar);
                }
                let s = ctx.src(st);
                length += i64_of(s.len());
                comment = s.len() > 1;
            }
            Tok::Error { offset, src } => {
                ctx.error(i64_of(*offset), Code::UnexpectedToken);
                length += i64_of(ctx.text.src(*src).len());
            }
            other => {
                ctx.error(i64_of(other.offset()), Code::UnexpectedToken);
                if let Some(s) = other.src() {
                    length += i64_of(ctx.text.src(s).len());
                }
            }
        }
    }
    Some(BlockHeader {
        mode,
        indent,
        chomp,
        comment,
        length,
    })
}

/// A block scalar's line with no content (a lone `\r` is none).
fn is_blank_line(content: &[u16]) -> bool {
    content.is_empty() || content == [u(b'\r')]
}

/// `indent.slice(trimIndent)`: a negative start counts from the end.
fn slice_from(s: &[u16], n: i64) -> Vec<u16> {
    let len = i64_of(s.len());
    let from = if n < 0 { (len + n).max(0) } else { n.min(len) };
    s.get(usize_of(from)..).unwrap_or(&[]).to_vec()
}

/// A block scalar's value: its leading blank lines, its content lines with the indentation
/// trimmed (folded under `>`, kept under `|`; a content line indented less is an error), and
/// its trailing lines as its chomping says.
fn block_scalar_value(
    ctx: &mut Ctx,
    lines: &[(&[u16], &[u16])],
    (content_start, chomp_start): (usize, usize),
    (trim_indent, folded, chomp): (i64, bool, u16),
    mut offset: i64,
) -> Vec<u16> {
    let cr = u(b'\r');
    let lf = u(b'\n');
    let mut value: Vec<u16> = Vec::new();
    let mut sep: Vec<u16> = Vec::new();
    let mut prev_more_indented = false;
    for line in lines.iter().take(content_start) {
        value.extend(slice_from(line.0, trim_indent));
        value.push(lf);
    }
    for line in lines.iter().take(chomp_start).skip(content_start) {
        let (mut ind, mut content) = (line.0, line.1);
        offset += i64_of(ind.len()) + i64_of(content.len()) + 1;
        let crlf = content.last() == Some(&cr);
        if crlf {
            content = content.get(..content.len() - 1).unwrap_or(&[]);
        }
        if !content.is_empty() && i64_of(ind.len()) < trim_indent {
            let at = offset - i64_of(content.len()) - if crlf { 2 } else { 1 };
            ctx.error(at, Code::BadIndent);
            ind = &[];
        }
        if !folded {
            value.extend_from_slice(&sep);
            value.extend(slice_from(ind, trim_indent));
            value.extend_from_slice(content);
            sep = vec![lf];
        } else if i64_of(ind.len()) > trim_indent || content.first() == Some(&u(b'\t')) {
            if sep == [u(b' ')] {
                sep = vec![lf];
            } else if !prev_more_indented && sep == [lf] {
                sep = vec![lf, lf];
            }
            value.extend_from_slice(&sep);
            value.extend(slice_from(ind, trim_indent));
            value.extend_from_slice(content);
            sep = vec![lf];
            prev_more_indented = true;
        } else if content.is_empty() {
            if sep == [lf] {
                value.push(lf);
            } else {
                sep = vec![lf];
            }
        } else {
            value.extend_from_slice(&sep);
            value.extend_from_slice(content);
            sep = vec![u(b' ')];
            prev_more_indented = false;
        }
    }
    if chomp == u(b'-') {
    } else if chomp == u(b'+') {
        for line in lines.iter().skip(chomp_start) {
            value.push(lf);
            value.extend(slice_from(line.0, trim_indent));
        }
        if value.last() != Some(&lf) {
            value.push(lf);
        }
    } else {
        value.push(lf);
    }
    value
}

fn resolve_block_scalar(ctx: &mut Ctx, token: &Tok) -> Resolved {
    let Tok::BlockScalar {
        offset,
        indent: scalar_indent,
        props,
        src,
    } = token
    else {
        return Resolved {
            value: StrVal::Owned(Vec::new()),
            comment: false,
            range: [0, 0, 0],
        };
    };
    let start = i64_of(*offset);
    let text = ctx.text;
    let source = text.src(*src);
    let Some(BlockHeader {
        mode,
        indent,
        chomp,
        comment,
        length,
    }) = block_header(ctx, props, start)
    else {
        return Resolved {
            value: StrVal::Owned(Vec::new()),
            comment: false,
            range: [start, start, start],
        };
    };
    let folded = mode == u(b'>');
    let lines = if source.is_empty() {
        Vec::new()
    } else {
        split_lines(source)
    };
    let is_blank = is_blank_line;
    let mut chomp_start = lines.len() - lines.iter().rev().take_while(|l| is_blank(l.1)).count();
    if chomp_start == 0 {
        let value = if chomp == u(b'+') && !lines.is_empty() {
            vec![u(b'\n'); 1.max(lines.len() - 1)]
        } else {
            Vec::new()
        };
        let mut end = start + length;
        if !source.is_empty() {
            end += i64_of(source.len());
        }
        return Resolved {
            value: StrVal::Owned(value),
            comment,
            range: [start, end, end],
        };
    }
    let mut trim_indent = *scalar_indent + i64_of(indent);
    let mut offset = start + length;
    let mut content_start = 0;
    for (i, &(ind, content)) in lines.iter().enumerate().take(chomp_start) {
        if is_blank(content) {
            if indent == 0 && i64_of(ind.len()) > trim_indent {
                trim_indent = i64_of(ind.len());
            }
        } else {
            if i64_of(ind.len()) < trim_indent {
                ctx.error(offset + i64_of(ind.len()), Code::MissingChar);
            }
            if indent == 0 {
                trim_indent = i64_of(ind.len());
            }
            content_start = i;
            if trim_indent == 0 && !ctx.at_root {
                ctx.error(offset, Code::BadIndent);
            }
            break;
        }
        offset += i64_of(ind.len()) + i64_of(content.len()) + 1;
    }
    // The package's loop re-reads `chompStart` in its condition, so it stops at the first hit.
    for i in (chomp_start..lines.len()).rev() {
        if i64_of(lines[i].0.len()) > trim_indent {
            chomp_start = i + 1;
            break;
        }
    }
    let value = block_scalar_value(
        ctx,
        &lines,
        (content_start, chomp_start),
        (trim_indent, folded, chomp),
        offset,
    );
    let end = start + length + i64_of(source.len());
    Resolved {
        value: StrVal::Owned(value),
        comment,
        range: [start, end, end],
    }
}

/// `splitLines`: `[indent, content]` per line (`source.split(/\n( *)/)`).
fn split_lines(source: &[u16]) -> Vec<(&[u16], &[u16])> {
    let lf = u(b'\n');
    let sp = u(b' ');
    let mut lines = Vec::new();
    let mut seg_start = 0;
    let mut indent_of_seg: Option<(usize, usize)> = None;
    let mut i = 0;
    let mut push = |indent: Option<(usize, usize)>, from: usize, to: usize| {
        let content = source.get(from..to).unwrap_or(&[]);
        match indent {
            Some((a, b)) => lines.push((source.get(a..b).unwrap_or(&[]), content)),
            None => {
                // The first line: its leading spaces are its indent.
                let n = content.iter().take_while(|&&c| c == sp).count();
                lines.push((
                    content.get(..n).unwrap_or(&[]),
                    content.get(n..).unwrap_or(&[]),
                ));
            }
        }
    };
    while i < source.len() {
        if source[i] == lf {
            push(indent_of_seg, seg_start, i);
            let mut j = i + 1;
            while j < source.len() && source[j] == sp {
                j += 1;
            }
            indent_of_seg = Some((i + 1, j));
            seg_start = j;
            i = j;
        } else {
            i += 1;
        }
    }
    push(indent_of_seg, seg_start, source.len());
    lines
}

/// `composeCollection`.
fn compose_collection(
    ctx: &mut Ctx,
    token: &Tok,
    props: &Props,
    depth: usize,
) -> Result<Node, Declined> {
    let tag_token = props.tag;
    let tag_name: Option<Vec<u16>> = match &tag_token {
        None => None,
        Some(t) => {
            let (name, failed) = ctx.directives.tag_name(ctx.src(t));
            if failed {
                ctx.error(i64_of(t.offset), Code::TagResolveFailed);
            }
            name
        }
    };
    if token.ty() == Ty::BlockSeq {
        let last_prop = match (&props.anchor, &tag_token) {
            (Some(a), Some(t)) => Some(if a.offset > t.offset { *a } else { *t }),
            (Some(a), None) => Some(*a),
            (None, t) => *t,
        };
        if let Some(lp) = last_prop
            && props
                .newline_after_prop
                .is_none_or(|nl| nl.offset < lp.offset)
        {
            ctx.error(i64_of(lp.offset), Code::MissingChar);
        }
    }
    let is_map = match token {
        Tok::BlockMap { .. } => true,
        Tok::BlockSeq { .. } => false,
        Tok::FlowCollection { start, .. } => ctx.src(start) == [u(b'{')],
        _ => return Err(Declined::Internal),
    };
    let name = tag_name.as_deref().filter(|n| !n.is_empty());
    let is_generic = |n: &[u16]| {
        let s = String::from_utf16_lossy(n);
        (s == "tag:yaml.org,2002:map" && is_map) || (s == "tag:yaml.org,2002:seq" && !is_map)
    };
    let tag = match name {
        Some(n) if tag_token.is_some() && n != [u(b'!')] && !is_generic(n) => {
            match schema::coll_tag_by_name(ctx.version, n, is_map) {
                CollLookup::Found(t) => Some(t),
                CollLookup::Warned => None,
            }
        }
        _ => None,
    };
    let coll = resolve_collection(ctx, token, depth)?;
    let Some(tag) = tag else {
        return Ok(coll);
    };
    let Some(t) = tag_token else {
        return Ok(coll);
    };
    let tag_at = i64_of(t.offset);
    let node = coll;
    match tag {
        CollTag::Map | CollTag::Seq => {}
        CollTag::Set => {
            // `YAMLSet` resolve: a map whose values are all null.
            if let Kind::Map(pairs) = &node.kind {
                let all_null = pairs.iter().all(|p| match &p.value {
                    None => true,
                    Some(v) => {
                        matches!(v.kind, Kind::Scalar(Value::Null))
                            && !v.comment_before
                            && !v.comment
                            && !v.tagged
                    }
                });
                if !all_null {
                    ctx.error(tag_at, Code::TagResolveFailed);
                }
            } else {
                ctx.error(tag_at, Code::TagResolveFailed);
            }
        }
        CollTag::Omap | CollTag::Pairs => {
            let keys = resolve_pairs(ctx, &node, tag_at);
            if tag == CollTag::Omap {
                let mut seen: Vec<&Value> = Vec::new();
                for key in keys.iter().flatten() {
                    if seen.iter().any(|s| s.same_value_zero(key, ctx.text)) {
                        ctx.error(tag_at, Code::TagResolveFailed);
                    } else {
                        seen.push(key);
                    }
                }
            }
            // Both resolve to a sequence, as the collection already is.
        }
    }
    Ok(node)
}

/// `resolvePairs`: its errors, and each pair's key value where the key is a scalar.
fn resolve_pairs<'n>(ctx: &mut Ctx, seq: &'n Node, tag_at: i64) -> Vec<Option<&'n Value>> {
    let Kind::Seq(items) = &seq.kind else {
        ctx.error(tag_at, Code::TagResolveFailed);
        return Vec::new();
    };
    static NULL: Value = Value::Null;
    items
        .iter()
        .map(|item| match &item.kind {
            Kind::Map(pairs) => {
                if pairs.len() > 1 {
                    ctx.error(tag_at, Code::TagResolveFailed);
                }
                match pairs.first() {
                    Some(p) => p.key.scalar_value(),
                    None => Some(&NULL),
                }
            }
            _ => item.scalar_value(),
        })
        .collect()
}

/// `resolveCollection` (the class and tag it picks change no error).
fn resolve_collection(ctx: &mut Ctx, token: &Tok, depth: usize) -> Result<Node, Declined> {
    match token {
        Tok::BlockMap { .. } => resolve_block_map(ctx, token, depth),
        Tok::BlockSeq { .. } => resolve_block_seq(ctx, token, depth),
        _ => resolve_flow_collection(ctx, token, depth),
    }
}

/// `mapIncludes(ctx, items, search)` with the default `uniqueKeys`.
fn map_includes(text: &Text, pairs: &[Pair], search: &Node) -> bool {
    let Some(s) = search.scalar_value() else {
        return false;
    };
    pairs
        .iter()
        .any(|p| p.key.scalar_value().is_some_and(|k| k.strict_eq(s, text)))
}

/// An implicit key of a block map, checked: a block sequence, a key indented otherwise than the
/// map, or a key over several lines is an error. `false` for an item with no key, property or
/// separator: only a comment, which the map's range ends after.
fn implicit_key_checked(
    ctx: &mut Ctx,
    item: &Item,
    key_props: &Props,
    (offset, bm_indent): (i64, i64),
) -> Result<bool, Declined> {
    let key = item.key.as_deref();
    if let Some(k) = key {
        if k.ty() == Ty::BlockSeq {
            ctx.error(offset, Code::BlockAsImplicitKey);
        } else if k.indent().is_some_and(|i| i != bm_indent) {
            ctx.error(offset, Code::BadIndent);
        }
    }
    if key_props.anchor.is_none() && key_props.tag.is_none() && item.sep.is_none() {
        return Ok(false);
    }
    if key_props.newline_after_prop.is_some() || contains_newline(ctx.text, key) == Some(true) {
        let at = match key {
            Some(k) => i64_of(k.offset()),
            None => match item.start.last() {
                Some(st) => i64_of(st.offset),
                None => return Err(Declined::Internal),
            },
        };
        ctx.error(at, Code::MultilineImplicitKey);
    }
    Ok(true)
}

fn resolve_block_map(ctx: &mut Ctx, bm: &Tok, depth: usize) -> Result<Node, Declined> {
    let Tok::BlockMap {
        offset: bm_offset,
        indent: bm_indent,
        items,
    } = bm
    else {
        return Err(Declined::Internal);
    };
    let (bm_offset, bm_indent) = (i64_of(*bm_offset), *bm_indent);
    ctx.at_root = false;
    let mut pairs: Vec<Pair> = Vec::new();
    let mut offset = bm_offset;
    let mut comment_end: Option<i64> = None;
    for item in items {
        let key = item.key.as_deref();
        let sep = item.sep.as_deref();
        let value = item.value.as_deref();
        let next = next_of_item(ctx.text, item);
        let key_props = resolve_props(
            ctx,
            &item.start,
            &PropsOpts::block(Ty::ExplicitKeyInd, next, offset, bm_indent, true),
        );
        let implicit_key = key_props.found.is_none();
        if implicit_key {
            if !implicit_key_checked(ctx, item, &key_props, (offset, bm_indent))? {
                comment_end = Some(key_props.end);
                continue;
            }
        } else if key_props.found.map(|f| f.indent) != Some(bm_indent) {
            ctx.error(offset, Code::BadIndent);
        }
        ctx.at_key = true;
        let key_start = key_props.end;
        let key_node = match key {
            Some(k) => compose_node(ctx, k, &key_props, depth + 1)?,
            None => compose_empty_node(ctx, key_start, Some(&item.start), &key_props)?,
        };
        ctx.at_key = false;
        if map_includes(ctx.text, &pairs, &key_node) {
            ctx.error(key_start, Code::DuplicateKey);
        }
        let value_props = resolve_props(
            ctx,
            sep.unwrap_or(&[]),
            &PropsOpts::block(
                Ty::MapValueInd,
                next_of(ctx.text, value),
                key_node.range[2],
                bm_indent,
                key.is_none_or(|k| k.ty() == Ty::BlockScalar),
            ),
        );
        offset = value_props.end;
        if let Some(found) = value_props.found {
            if implicit_key {
                if value.is_some_and(|v| v.ty() == Ty::BlockMap) && !value_props.has_newline {
                    ctx.error(offset, Code::BlockAsImplicitKey);
                }
                if key_props.start < i64_of(found.offset) - 1024 {
                    ctx.error(key_node.range[0], Code::KeyOver1024Chars);
                }
            }
            let value_node = match value {
                Some(v) => compose_node(ctx, v, &value_props, depth + 1)?,
                None => compose_empty_node(ctx, offset, sep, &value_props)?,
            };
            offset = value_node.range[2];
            pairs.push(Pair {
                key: key_node,
                value: Some(value_node),
            });
        } else {
            if implicit_key {
                ctx.error(key_node.range[0], Code::MissingChar);
            }
            let mut key_node = key_node;
            if !value_props.comment.is_empty() {
                key_node.comment = true;
            }
            pairs.push(Pair {
                key: key_node,
                value: None,
            });
        }
    }
    if let Some(ce) = comment_end
        && ce < offset
    {
        ctx.error(ce, Code::Impossible);
    }
    Ok(Node {
        kind: Kind::Map(pairs),
        range: [bm_offset, offset, comment_end.unwrap_or(offset)],
        tagged: false,
        comment: false,
        comment_before: false,
    })
}

fn resolve_block_seq(ctx: &mut Ctx, bs: &Tok, depth: usize) -> Result<Node, Declined> {
    let Tok::BlockSeq {
        offset: bs_offset,
        indent: bs_indent,
        items,
    } = bs
    else {
        return Err(Declined::Internal);
    };
    let (bs_offset, bs_indent) = (i64_of(*bs_offset), *bs_indent);
    ctx.at_root = false;
    ctx.at_key = false;
    let mut nodes = Vec::new();
    let mut offset = bs_offset;
    let mut comment_end: Option<i64> = None;
    for item in items {
        let value = item.value.as_deref();
        let props = resolve_props(
            ctx,
            &item.start,
            &PropsOpts {
                flow: false,
                indicator: Ty::SeqItemInd,
                next: next_of(ctx.text, value),
                offset,
                parent_indent: bs_indent,
                start_on_newline: true,
            },
        );
        if props.found.is_none() {
            if props.anchor.is_some() || props.tag.is_some() || value.is_some() {
                if value.is_some_and(|v| v.ty() == Ty::BlockSeq) {
                    ctx.error(props.end, Code::BadIndent);
                } else {
                    ctx.error(offset, Code::MissingChar);
                }
            } else {
                comment_end = Some(props.end);
                continue;
            }
        }
        let node = match value {
            Some(v) => compose_node(ctx, v, &props, depth + 1)?,
            None => compose_empty_node(ctx, props.end, Some(&item.start), &props)?,
        };
        offset = node.range[2];
        nodes.push(node);
    }
    Ok(Node {
        kind: Kind::Seq(nodes),
        range: [bs_offset, offset, comment_end.unwrap_or(offset)],
        tagged: false,
        comment: false,
        comment_before: false,
    })
}

fn is_block(tok: Option<&Tok>) -> bool {
    tok.is_some_and(|t| matches!(t.ty(), Ty::BlockMap | Ty::BlockSeq))
}

/// A flow collection's items as read so far: a map's pairs, or a sequence's items.
struct Collected {
    is_map: bool,
    map_pairs: Vec<Pair>,
    seq_items: Vec<Node>,
}

/// A comment after the previous item's comma, on the item's line, is the previous item's
/// (`prev.comment = …`, on its value, else its key): marked there, with how many units of the
/// item's own comment it takes (the comment and its line break).
fn previous_item_comment(
    ctx: &mut Ctx,
    start: &[St],
    collected: &mut Collected,
) -> Result<Option<usize>, Declined> {
    let is_map = collected.is_map;
    let mut prev_item_comment: Option<Vec<u16>> = None;
    for st in start {
        match st.ty {
            Ty::Comma | Ty::Space => {}
            Ty::Comment => {
                prev_item_comment = Some(ctx.src(st).get(1..).unwrap_or(&[]).to_vec());
                break;
            }
            _ => break,
        }
    }
    if let Some(pic) = prev_item_comment.filter(|p| !p.is_empty()) {
        // `prev.comment = …` on the previous item (its value, else its key).
        let prev: Option<&mut Node> = if is_map {
            collected
                .map_pairs
                .last_mut()
                .map(|p| match p.value.as_mut() {
                    Some(v) => v,
                    None => &mut p.key,
                })
        } else {
            collected.seq_items.last_mut()
        };
        match prev {
            Some(prev) => prev.comment = true,
            None => return Err(Declined::Internal),
        }
        return Ok(Some(pic.len() + 1));
    }
    Ok(None)
}

/// A pair in a flow collection (`key: value`, an explicit key, or a value alone in a map): its
/// key and value composed and checked, added to the collection; the offset after it.
fn flow_pair(
    ctx: &mut Ctx,
    item: &Item,
    props: &Props,
    (fc_indent, depth): (i64, usize),
    collected: &mut Collected,
) -> Result<i64, Declined> {
    let is_map = collected.is_map;
    let key = item.key.as_deref();
    let sep = item.sep.as_deref();
    let value = item.value.as_deref();
    ctx.at_key = true;
    let key_start = props.end;
    let key_node = match key {
        Some(k) => compose_node(ctx, k, props, depth + 1)?,
        None => compose_empty_node(ctx, key_start, Some(&item.start), props)?,
    };
    if is_block(key) {
        ctx.error(key_node.range[0], Code::BlockInFlow);
    }
    ctx.at_key = false;
    let value_props = resolve_props(
        ctx,
        sep.unwrap_or(&[]),
        &PropsOpts::in_flow(
            Ty::MapValueInd,
            next_of(ctx.text, value),
            key_node.range[2],
            fc_indent,
        ),
    );
    if let Some(found) = value_props.found {
        if !is_map && props.found.is_none() {
            if let Some(sep) = sep {
                for st in sep {
                    if st.offset == found.offset && st.ty == found.ty {
                        break;
                    }
                    if st.ty == Ty::Newline {
                        ctx.error(i64_of(st.offset), Code::MultilineImplicitKey);
                        break;
                    }
                }
            }
            if props.start < i64_of(found.offset) - 1024 {
                ctx.error(i64_of(found.offset), Code::KeyOver1024Chars);
            }
        }
    } else if let Some(v) = value {
        let starts_colon = v
            .src()
            .is_some_and(|s| ctx.text.src(s).first() == Some(&u(b':')));
        if starts_colon {
            ctx.error(i64_of(v.offset()), Code::MissingChar);
        } else {
            ctx.error(value_props.start, Code::MissingChar);
        }
    }
    let value_node = match value {
        Some(v) => Some(compose_node(ctx, v, &value_props, depth + 1)?),
        None if value_props.found.is_some() => {
            Some(compose_empty_node(ctx, value_props.end, sep, &value_props)?)
        }
        None => None,
    };
    let mut key_node = key_node;
    match &value_node {
        Some(vn) => {
            if is_block(value) {
                ctx.error(vn.range[0], Code::BlockInFlow);
            }
        }
        None => {
            if !value_props.comment.is_empty() {
                key_node.comment = true;
            }
        }
    }
    let new_offset = match &value_node {
        Some(vn) => vn.range[2],
        None => value_props.end,
    };
    if is_map {
        if map_includes(ctx.text, &collected.map_pairs, &key_node) {
            ctx.error(key_start, Code::DuplicateKey);
        }
        collected.map_pairs.push(Pair {
            key: key_node,
            value: value_node,
        });
    } else {
        let end_range = value_node.as_ref().map_or(key_node.range, |v| v.range);
        let range = [key_node.range[0], end_range[1], end_range[2]];
        collected.seq_items.push(Node {
            kind: Kind::Map(vec![Pair {
                key: key_node,
                value: value_node,
            }]),
            range,
            tagged: false,
            comment: false,
            comment_before: false,
        });
    }
    Ok(new_offset)
}

/// The collection's end: its closing bracket (or the error for a missing one), and what follows
/// it on its line; the collection's range.
fn flow_end(
    ctx: &mut Ctx,
    fc_end: &[St],
    (is_map, at_root): (bool, bool),
    offset: i64,
    fc_offset: i64,
) -> [i64; 3] {
    let expected_end = if is_map { u(b'}') } else { u(b']') };
    let mut ee: Vec<St> = fc_end.get(1..).unwrap_or(&[]).to_vec();
    let ce = fc_end.first();
    let mut ce_pos = offset;
    match ce {
        Some(ce) if ctx.src(ce) == [expected_end] => {
            ce_pos = i64_of(ce.offset) + i64_of(ctx.src(ce).len());
        }
        _ => {
            ctx.error(
                offset,
                if at_root {
                    Code::MissingChar
                } else {
                    Code::BadIndent
                },
            );
            if let Some(ce) = ce
                && ctx.src(ce).len() != 1
            {
                ee.insert(0, *ce);
            }
        }
    }
    if ee.is_empty() {
        [fc_offset, ce_pos, ce_pos]
    } else {
        let (_, end) = resolve_end(ctx, Some(&ee), ce_pos, true);
        [fc_offset, ce_pos, end]
    }
}

fn resolve_flow_collection(ctx: &mut Ctx, fc: &Tok, depth: usize) -> Result<Node, Declined> {
    let Tok::FlowCollection {
        offset: fc_offset,
        indent: fc_indent,
        start: fc_start,
        items,
        end: fc_end,
    } = fc
    else {
        return Err(Declined::Internal);
    };
    let (fc_offset, fc_indent) = (i64_of(*fc_offset), *fc_indent);
    let is_map = ctx.src(fc_start) == [u(b'{')];
    let at_root = ctx.at_root;
    ctx.at_root = false;
    ctx.at_key = false;
    let mut collected = Collected {
        is_map,
        map_pairs: Vec::new(),
        seq_items: Vec::new(),
    };
    let mut offset = fc_offset + i64_of(ctx.src(fc_start).len());
    let n_items = items.len();
    for (i, item) in items.iter().enumerate() {
        let key = item.key.as_deref();
        let sep = item.sep.as_deref();
        let value = item.value.as_deref();
        let next = next_of_item(ctx.text, item);
        let mut props = resolve_props(
            ctx,
            &item.start,
            &PropsOpts::in_flow(Ty::ExplicitKeyInd, next, offset, fc_indent),
        );
        if props.found.is_none() {
            if props.anchor.is_none() && props.tag.is_none() && sep.is_none() && value.is_none() {
                if i == 0 && props.comma.is_some() {
                    if let Some(c) = props.comma {
                        ctx.error(i64_of(c.offset), Code::UnexpectedToken);
                    }
                } else if i + 1 < n_items {
                    ctx.error(props.start, Code::UnexpectedToken);
                }
                offset = props.end;
                continue;
            }
            if !is_map
                && contains_newline(ctx.text, key) == Some(true)
                && let Some(k) = key
            {
                ctx.error(i64_of(k.offset()), Code::MultilineImplicitKey);
            }
        }
        if i == 0 {
            if let Some(c) = props.comma {
                ctx.error(i64_of(c.offset), Code::UnexpectedToken);
            }
        } else {
            if props.comma.is_none() {
                ctx.error(props.start, Code::MissingChar);
            }
            if !props.comment.is_empty() {
                let cut = previous_item_comment(ctx, &item.start, &mut collected)?;
                if let Some(cut) = cut {
                    let cut = cut.min(props.comment.len());
                    props.comment = props.comment.get(cut..).unwrap_or(&[]).to_vec();
                }
            }
        }
        if !is_map && sep.is_none() && props.found.is_none() {
            let value_node = match value {
                Some(v) => compose_node(ctx, v, &props, depth + 1)?,
                None => compose_empty_node(ctx, props.end, sep, &props)?,
            };
            offset = value_node.range[2];
            if is_block(value) {
                ctx.error(value_node.range[0], Code::BlockInFlow);
            }
            collected.seq_items.push(value_node);
        } else {
            offset = flow_pair(ctx, item, &props, (fc_indent, depth), &mut collected)?;
        }
    }
    let range = flow_end(ctx, fc_end, (is_map, at_root), offset, fc_offset);
    Ok(Node {
        kind: if is_map {
            Kind::Map(collected.map_pairs)
        } else {
            Kind::Seq(collected.seq_items)
        },
        range,
        tagged: false,
        comment: false,
        comment_before: false,
    })
}

/// `next: value ?? end?.[0]` of a document's props.
pub fn next_for_doc(text: &Text, value: Option<&Tok>, end: Option<&[St]>) -> Option<Next> {
    match value {
        Some(v) => next_of(text, Some(v)),
        None => next_of_st(text, end.and_then(|e| e.first())),
    }
}

impl Ctx<'_> {
    pub fn error_at(&mut self, pos: i64, code: Code) {
        self.error(pos, code);
    }
}
