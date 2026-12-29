//! A JSDoc comment as TypeScript parses it (`parseJSDocCommentWorker` and its tag parsers, in the
//! `typescript.js` ts-morph bundles, 5.9): the nodes `forEachChild` walks, in its order. What a
//! comment holds decides which nodes there are: an inline `{@link …}` splits its text into
//! `JSDocText` and `JSDocLink` nodes, an `@` after a space starts a tag in the middle of a line,
//! and each tag kind has its own children (a type, a name, a heritage clause, a type parameter).
//!
//! The comment is scanned as TypeScript's JSDoc scanner scans it (`scanJsDocToken`,
//! `scanJSDocCommentTextToken`), in the same states, so a tag ends where TypeScript's ends. Where
//! TypeScript switches to its ordinary scanner (a dotted name, a bracketed parameter name), the
//! switch is followed for what it changes. What this port does not read is declined by name.
use super::{Emitter, Frame};
use crate::reader::{ordinary_token, reserved_word};

mod import_tag;

/// A JSDoc token (`scanJsDocToken`), or comment text (`scanJSDocCommentTextToken`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum T {
    Eof,
    Ws,
    Nl,
    At,
    Star,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Backtick,
    Comma,
    Eq,
    Ident,
    /// `#name`, to the ordinary scanner one token.
    Private,
    Other,
    Text,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    BeginningOfLine,
    SawAsterisk,
    SavingComments,
    SavingBackticks,
}

/// A node of the comment.
pub(super) enum Node {
    /// A JSDoc node, whose children `getChildren()` takes from `forEachChild` alone (no tokens).
    Doc(&'static str, u32, u32, Vec<Node>),
    Ident(u32, u32),
    /// `left.name`: an ordinary node, its dot a token. It ends after the name's `[]`, if it has one.
    Qualified {
        left: Box<Node>,
        start: u32,
        name: (u32, u32),
        end: u32,
    },
    /// `left#name` (`JSDocMemberName`), an ordinary node: its start, the name, its end.
    Member(Box<Node>, u32, (u32, u32), u32),
    /// `@see`'s name (`JSDocNameReference`), an ordinary node: its braces are tokens.
    Reference(Box<Node>, u32, u32),
    /// `{type}`: from its brace, or the spaces the ordinary scanner passed before it (`[name] {type}`),
    /// to after the closing one, and the type between.
    TypeExpr(u32, u32, (u32, u32)),
    /// `@template`'s type parameter: its span, its name, its default type.
    TypeParam(u32, u32, (u32, u32), Option<(u32, u32)>),
    /// `@implements`/`@augments`' class: its span, the dotted names, and the type arguments
    /// (from `<` to after `>`).
    Heritage(u32, u32, Vec<(u32, u32)>, Option<(u32, u32)>),
    /// `@import`'s clause and its attributes.
    Clause(import_tag::Clause),
    Attributes(import_tag::Attributes),
}

/// A tag's comment: nothing, plain text, or text split by links.
enum Comment {
    None,
    Text,
    Parts(Vec<Node>),
}

impl Comment {
    fn nodes(self) -> Vec<Node> {
        match self {
            Comment::Parts(parts) => parts,
            _ => Vec::new(),
        }
    }
}

fn single_line_space(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '\u{b}' | '\u{c}' | '\u{a0}' | '\u{85}' | '\u{1680}' | '\u{2000}'
            ..='\u{200b}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

fn line_break(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == '$' || (!c.is_ascii() && c.is_alphabetic())
}

fn ident_part(c: char) -> bool {
    ident_start(c) || c.is_ascii_digit() || (!c.is_ascii() && c.is_alphanumeric())
}

fn utf16(text: &str) -> i64 {
    text.encode_utf16().count() as i64
}

type Parsed<X> = Result<X, String>;

/// `isObjectOrObjectArrayTypeReference`: `Object` or `object`, or an array of either.
fn object_type(text: &str) -> bool {
    let mut text = text.trim();
    while let Some(element) = text.strip_suffix("[]") {
        text = element.trim_end();
    }
    matches!(text, "Object" | "object")
}

pub(super) struct Parser<'s> {
    src: &'s str,
    /// The comment's own start (`/**`).
    start: u32,
    /// Where scanning stops: before the closing `*/`.
    end: u32,
    pos: u32,
    /// The parser's current token and where it starts.
    tok: T,
    ts: u32,
    /// Where the current token's trivia starts (`getTokenFullStart()`): where it starts, but for
    /// one the ordinary scanner read past spaces and line breaks. A tag ends there (finding 3976).
    full: u32,
    /// The current token came from TypeScript's ordinary scanner after a line break.
    newline_before: bool,
    /// The ordinary scanner passes over a line's leading `*` (`setSkipJsDocLeadingAsterisks`).
    skip_asterisks: bool,
}

impl<'s> Parser<'s> {
    pub(super) fn new(src: &'s str, start: u32, end: u32) -> Self {
        Parser {
            src,
            start,
            end: end - 2,
            pos: start + 3,
            tok: T::Eof,
            ts: start + 3,
            full: start + 3,
            newline_before: false,
            skip_asterisks: false,
        }
    }

    fn ch(&self, at: u32) -> Option<char> {
        if at >= self.end {
            return None;
        }
        self.src.get(at as usize..)?.chars().next()
    }

    fn raw_before(&self, at: u32) -> Option<char> {
        self.src.get(..at as usize)?.chars().next_back()
    }

    fn text(&self) -> &'s str {
        self.src
            .get(self.ts as usize..self.pos as usize)
            .unwrap_or_default()
    }

    /// `scanJsDocToken`.
    fn next(&mut self) -> T {
        self.newline_before = false;
        self.ts = self.pos;
        self.full = self.pos;
        let Some(c) = self.ch(self.pos) else {
            self.tok = T::Eof;
            return self.tok;
        };
        self.pos += c.len_utf8() as u32;
        self.tok = match c {
            '\t' | '\u{b}' | '\u{c}' | ' ' => {
                while let Some(c) = self.ch(self.pos).filter(|c| single_line_space(*c)) {
                    self.pos += c.len_utf8() as u32;
                }
                T::Ws
            }
            '@' => T::At,
            '\r' | '\n' => {
                if c == '\r' && self.ch(self.pos) == Some('\n') {
                    self.pos += 1;
                }
                T::Nl
            }
            '*' => T::Star,
            '{' => T::LBrace,
            '}' => T::RBrace,
            '[' => T::LBracket,
            ']' => T::RBracket,
            '`' => T::Backtick,
            ',' => T::Comma,
            '=' => T::Eq,
            c if ident_start(c) => {
                while let Some(c) = self.ch(self.pos).filter(|c| ident_part(*c) || *c == '-') {
                    self.pos += c.len_utf8() as u32;
                }
                T::Ident
            }
            _ => T::Other,
        };
        self.tok
    }

    /// `scanJSDocCommentTextToken(inBackticks)`.
    fn next_text(&mut self, in_backticks: bool) -> T {
        self.newline_before = false;
        self.ts = self.pos;
        self.full = self.pos;
        if self.pos >= self.end {
            self.tok = T::Eof;
            return self.tok;
        }
        while let Some(c) = self.ch(self.pos) {
            if line_break(c) || c == '`' {
                break;
            }
            if !in_backticks {
                if c == '{' {
                    break;
                }
                if c == '@'
                    && self.raw_before(self.pos).is_some_and(single_line_space)
                    && !self
                        .ch(self.pos + 1)
                        .is_some_and(|n| single_line_space(n) || line_break(n))
                {
                    break;
                }
            }
            self.pos += c.len_utf8() as u32;
        }
        if self.pos == self.ts {
            return self.next();
        }
        self.tok = T::Text;
        self.tok
    }

    /// TypeScript's ordinary scanner, for the one token it reads where a JSDoc parser asks it
    /// (`parseOptional`, `parseExpected`): spaces and line breaks skipped, an identifier without a
    /// hyphen, a string or a template whole. A comment there, which it skips too, is not followed.
    fn next_ordinary(&mut self) -> Parsed<T> {
        let text = self.src.get(..self.end as usize).unwrap_or(self.src);
        let mut token = ordinary_token(text, self.pos);
        if self.skip_asterisks
            && token.newline_before
            && &text[token.start as usize..token.end as usize] == "*"
        {
            token = ordinary_token(text, token.end);
            token.newline_before = true;
        }
        if text[self.pos as usize..token.start as usize].contains('/') {
            return Err(
                "a JSDoc name followed by what TypeScript's scanner reads as a comment".to_string(),
            );
        }
        self.full = self.pos;
        (self.ts, self.pos) = (token.start, token.end);
        self.newline_before = token.newline_before;
        self.tok = match self.text() {
            _ if token.name => T::Ident,
            _ if token.private => T::Private,
            "" => T::Eof,
            "*" => T::Star,
            "@" => T::At,
            "{" => T::LBrace,
            "}" => T::RBrace,
            "[" => T::LBracket,
            "]" => T::RBracket,
            "," => T::Comma,
            "=" => T::Eq,
            _ => T::Other,
        };
        Ok(self.tok)
    }

    /// The identifier TypeScript makes where the current token is no name (`createMissingNode`;
    /// after the dot of `button-label.` at a sentence's end, bug 1132): no text and no width, before
    /// the spaces the scanner passed. The token is not consumed.
    fn missing_name(&self) -> (u32, u32) {
        (self.full, self.full)
    }

    /// `parseIdentifierName`: the name, the spaces the ordinary scanner passed before it its trivia,
    /// and that scanner's next token read; or a missing one.
    fn identifier_name(&mut self) -> Parsed<(u32, u32)> {
        if self.tok != T::Ident {
            return Ok(self.missing_name());
        }
        let name = (self.full, self.pos);
        self.next_ordinary()?;
        Ok(name)
    }

    /// `parseIdentifier`: [`Self::identifier_name`], but that a reserved word is no name.
    fn identifier(&mut self) -> Parsed<(u32, u32)> {
        if self.tok == T::Ident && reserved_word(self.text()) {
            return Ok(self.missing_name());
        }
        self.identifier_name()
    }

    /// `parseJSDocIdentifierName` after a dot: the name where it starts, and the JSDoc scanner's
    /// next token read; or a missing one. `#name` is a name there, whole.
    fn jsdoc_name_after_dot(&mut self) -> Parsed<(u32, u32)> {
        if !matches!(self.next_ordinary()?, T::Ident | T::Private) {
            return Ok(self.missing_name());
        }
        let name = (self.ts, self.pos);
        self.next();
        Ok(name)
    }

    /// `parseRightSideOfDot` without the reserved words: [`Self::identifier`], but that a name on
    /// the line after the dot with another after it on that line is none, and `#name` is read and
    /// is none.
    fn right_side_of_dot(&mut self) -> Parsed<(u32, u32)> {
        let named = matches!(self.tok, T::Ident | T::Private);
        if named && self.newline_before && self.name_follows()? {
            return Ok(self.missing_name());
        }
        if self.tok == T::Private {
            self.next_ordinary()?;
            return Ok(self.missing_name());
        }
        self.identifier()
    }

    /// `nextTokenIsIdentifierOrKeywordOnSameLine`, looked ahead.
    fn name_follows(&mut self) -> Parsed<bool> {
        let saved = self.save();
        let named = matches!(self.next_ordinary()?, T::Ident | T::Private);
        let follows = named && !self.newline_before;
        self.restore(saved);
        Ok(follows)
    }

    /// The members written after the name (`left#name`), each `#` read apart from the word after it
    /// (`reScanHashToken`), which the JSDoc scanner reads.
    fn members(&mut self, mut left: Node, start: u32) -> Parsed<Node> {
        while self.tok == T::Private {
            self.pos = self.ts + 1;
            self.next();
            let name = self.identifier()?;
            left = Node::Member(Box::new(left), start, name, self.full);
        }
        Ok(left)
    }

    fn save(&self) -> (u32, T, u32, u32, bool) {
        (self.pos, self.tok, self.ts, self.full, self.newline_before)
    }

    fn restore(&mut self, s: (u32, T, u32, u32, bool)) {
        (self.pos, self.tok, self.ts, self.full, self.newline_before) = s;
    }

    /// `isNextNonwhitespaceTokenEndOfFile`, looked ahead.
    fn only_space_left(&mut self) -> bool {
        let saved = self.save();
        let answer = loop {
            match self.next() {
                T::Eof => break true,
                T::Ws | T::Nl => {}
                _ => break false,
            }
        };
        self.restore(saved);
        answer
    }

    /// `skipWhitespace`.
    fn skip_ws(&mut self) {
        if matches!(self.tok, T::Ws | T::Nl) && self.only_space_left() {
            return;
        }
        while matches!(self.tok, T::Ws | T::Nl) {
            self.next();
        }
    }

    /// `skipWhitespaceOrAsterisk`: the indentation after a line break, if one was passed.
    fn skip_ws_or_asterisk(&mut self) -> String {
        if matches!(self.tok, T::Ws | T::Nl) && self.only_space_left() {
            return String::new();
        }
        let mut preceding = self.tok == T::Nl || self.newline_before;
        let mut seen = false;
        let mut indent = String::new();
        while (preceding && self.tok == T::Star) || matches!(self.tok, T::Ws | T::Nl) {
            indent.push_str(self.text());
            if self.tok == T::Nl {
                preceding = true;
                seen = true;
                indent.clear();
            } else if self.tok == T::Star {
                preceding = false;
            }
            self.next();
        }
        if seen { indent } else { String::new() }
    }

    /// The comment's nodes: its text's parts, then its tags (`forEachChild` of a `JSDoc`).
    pub(super) fn comment(&mut self) -> Parsed<Vec<Node>> {
        let line_start = self.src[..self.start as usize]
            .rfind('\n')
            .map_or(0, |i| i + 1);
        let mut indent = utf16(&self.src[line_start..self.start as usize]) + 4;
        let mut state = State::SawAsterisk;
        let mut margin: Option<i64> = None;
        let mut comments: Vec<String> = Vec::new();
        let mut parts: Vec<Node> = Vec::new();
        let mut tags: Vec<Node> = Vec::new();
        let mut text_from = self.start;
        let push =
            |text: &str, comments: &mut Vec<String>, indent: &mut i64, margin: &mut Option<i64>| {
                if margin.is_none_or(|m| m == 0) {
                    *margin = Some(*indent);
                }
                comments.push(text.to_string());
                *indent += utf16(text);
            };
        self.next();
        while self.tok == T::Ws {
            self.next();
        }
        if self.tok == T::Nl {
            state = State::BeginningOfLine;
            indent = 0;
            self.next();
        }
        loop {
            match self.tok {
                T::At => {
                    remove_trailing_whitespace(&mut comments);
                    tags.push(self.tag(indent)?);
                    state = State::BeginningOfLine;
                    margin = None;
                }
                T::Nl => {
                    comments.push(self.text().to_string());
                    state = State::BeginningOfLine;
                    indent = 0;
                }
                T::Star => {
                    if state == State::SawAsterisk {
                        state = State::SavingComments;
                        push("*", &mut comments, &mut indent, &mut margin);
                    } else {
                        state = State::SawAsterisk;
                        indent += 1;
                    }
                }
                T::Ws => {
                    let ws = self.text();
                    let len = utf16(ws);
                    if let Some(m) = margin
                        && indent + len > m
                    {
                        comments.push(slice16(ws, m - indent));
                    }
                    indent += len;
                }
                T::Eof => break,
                T::Text => {
                    state = State::SavingComments;
                    let text = self.text();
                    push(text, &mut comments, &mut indent, &mut margin);
                }
                T::LBrace => {
                    state = State::SavingComments;
                    let brace = self.ts;
                    if let Some(link) = self.link()? {
                        parts.push(Node::Doc("JSDocText", text_from, brace, Vec::new()));
                        parts.push(link);
                        comments.clear();
                        text_from = self.pos;
                    } else {
                        push("{", &mut comments, &mut indent, &mut margin);
                    }
                }
                _ => {
                    state = State::SavingComments;
                    let text = self.text();
                    push(text, &mut comments, &mut indent, &mut margin);
                }
            }
            if state == State::SavingComments {
                self.next_text(false);
            } else {
                self.next();
            }
        }
        if !parts.is_empty() && !comments.concat().trim_end().is_empty() {
            // It ends where the first tag starts, else where the comment's text does.
            let until = tags.first().map_or(self.end, |t| match t {
                Node::Doc(_, start, _, _) => *start,
                _ => self.end,
            });
            parts.push(Node::Doc("JSDocText", text_from, until, Vec::new()));
        }
        parts.extend(tags);
        Ok(parts)
    }

    /// `parseJSDocLink` at a `{`: `None` when it does not open `{@link`, `{@linkcode` or
    /// `{@linkplain` (the scanner is then where it was).
    fn link(&mut self) -> Parsed<Option<Node>> {
        let start = self.ts;
        let saved = self.save();
        let kind = if self.next() == T::At && self.next() == T::Ident {
            match self.text() {
                "link" => Some("JSDocLink"),
                "linkcode" => Some("JSDocLinkCode"),
                "linkplain" => Some("JSDocLinkPlain"),
                _ => None,
            }
        } else {
            None
        };
        let Some(kind) = kind else {
            self.restore(saved);
            return Ok(None);
        };
        self.next();
        self.skip_ws();
        let mut children = Vec::new();
        if self.tok == T::Ident {
            // `parseJSDocLinkName`; the JSDoc tokens to the link's end go on after the ordinary
            // scanner's token after the name.
            let from = self.ts;
            let (s, e) = self.identifier_name()?;
            let mut name = Node::Ident(s, e);
            while self.text() == "." {
                self.next_ordinary()?;
                name = Node::Qualified {
                    left: Box::new(name),
                    start: from,
                    name: self.identifier_name()?,
                    end: self.full,
                };
            }
            children.push(self.members(name, from)?);
        }
        // JSDoc tokens to the link's end: a quote is one character there (`scanJsDocToken`), but
        // for one right after the name, which the ordinary scanner read with its whole text.
        while !matches!(self.tok, T::RBrace | T::Nl | T::Eof) {
            self.next();
        }
        Ok(Some(Node::Doc(kind, start, self.pos, children)))
    }

    /// `parseTag(margin)`, at an `@`.
    fn tag(&mut self, margin: i64) -> Parsed<Node> {
        let start = self.ts;
        // `parseJSDocIdentifierName`: where no name follows the `@` (`@>`, `@ x`), a missing one,
        // empty, where the next token starts, and that token not consumed: an unknown tag
        // (`JSDocTag`) whose comment starts there.
        let (tag_name, name) = if self.next() == T::Ident {
            let named = (Node::Ident(self.ts, self.pos), self.text());
            self.next();
            named
        } else {
            (Node::Ident(self.ts, self.ts), "")
        };
        let indent_text = self.skip_ws_or_asterisk();
        let simple = match name {
            "class" | "constructor" => Some("JSDocClassTag"),
            "public" => Some("JSDocPublicTag"),
            "private" => Some("JSDocPrivateTag"),
            "protected" => Some("JSDocProtectedTag"),
            "readonly" => Some("JSDocReadonlyTag"),
            "override" => Some("JSDocOverrideTag"),
            "deprecated" => Some("JSDocDeprecatedTag"),
            "author" | "implements" | "augments" | "extends" | "this" | "enum" | "arg"
            | "argument" | "param" | "return" | "returns" | "template" | "type" | "satisfies"
            | "see" | "exception" | "throws" => None,
            "import" => None,
            "typedef" | "callback" | "overload" => {
                return Err(format!("a JSDoc @{name} tag inside a body"));
            }
            _ => Some("JSDocTag"),
        };
        let mut children = vec![tag_name];
        let kind = match (simple, name) {
            (Some(kind), _) => {
                children.extend(self.trailing(start, margin, &indent_text)?.nodes());
                kind
            }
            (None, "param" | "arg" | "argument") => {
                children.extend(self.parameter_tag(start, margin)?);
                "JSDocParameterTag"
            }
            (None, "return" | "returns" | "exception" | "throws") => {
                children.extend(self.try_type()?);
                children.extend(self.trailing(start, margin, &indent_text)?.nodes());
                if matches!(name, "return" | "returns") {
                    "JSDocReturnTag"
                } else {
                    "JSDocThrowsTag"
                }
            }
            (None, "type" | "this" | "enum" | "satisfies") => {
                if self.tok != T::LBrace {
                    return Err(format!("a JSDoc @{name} type without braces inside a body"));
                }
                children.push(self.type_expr()?);
                if name != "type" && name != "satisfies" {
                    self.skip_ws();
                }
                children.extend(self.trailing(start, margin, &indent_text)?.nodes());
                match name {
                    "type" => "JSDocTypeTag",
                    "this" => "JSDocThisTag",
                    "enum" => "JSDocEnumTag",
                    _ => "JSDocSatisfiesTag",
                }
            }
            (None, "template") => {
                if self.tok == T::LBrace {
                    children.push(self.type_expr()?);
                }
                loop {
                    self.skip_ws();
                    if let Some(param) = self.type_parameter()? {
                        children.push(param);
                    }
                    self.skip_ws_or_asterisk();
                    if self.tok == T::Comma {
                        self.next();
                    } else {
                        break;
                    }
                }
                children.extend(self.trailing(start, margin, &indent_text)?.nodes());
                "JSDocTemplateTag"
            }
            (None, "author") => {
                let text_start = self.ts;
                self.author_name()?;
                // Before a comment with parts the name's text ends where the name does (finding
                // 4413); with no comment, where the tag does.
                let name_end = self.ts;
                let comment = self.trailing(start, margin, &indent_text)?;
                if !matches!(comment, Comment::Text) {
                    let text_end = match comment {
                        Comment::Parts(_) => name_end,
                        _ => self.ts,
                    };
                    children.push(Node::Doc("JSDocText", text_start, text_end, Vec::new()));
                    children.extend(comment.nodes());
                }
                "JSDocAuthorTag"
            }
            (None, "see") => {
                let markdown_or_link = self.tok == T::LBracket || self.link_ahead();
                if !markdown_or_link {
                    children.push(self.name_reference()?);
                }
                children.extend(self.trailing(start, margin, &indent_text)?.nodes());
                "JSDocSeeTag"
            }
            (None, "import") => {
                children.extend(self.import_tag()?);
                children.extend(self.trailing(start, margin, &indent_text)?.nodes());
                "JSDocImportTag"
            }
            (None, _) => {
                // `implements`, `augments`, `extends`.
                children.push(self.heritage()?);
                children.extend(self.trailing(start, margin, &indent_text)?.nodes());
                if name == "implements" {
                    "JSDocImplementsTag"
                } else {
                    "JSDocAugmentsTag"
                }
            }
        };
        // `finishNode`: at the full start of the token the tag's comment stopped at.
        Ok(Node::Doc(kind, start, self.full, children))
    }

    /// `parseParameterOrPropertyTag` for `@param`, after the tag's name: the tag's children after
    /// its name (the name and the type in the order written, then the comment). A type that is
    /// `Object` or `object` (or an array of them) is replaced by the `@param` tags that follow
    /// and name a member of it (`parseNestedTypeLiteral`), and then the name comes first.
    fn parameter_tag(&mut self, start: u32, margin: i64) -> Parsed<Vec<Node>> {
        let mut ty = self.try_type()?;
        let mut name_first = ty.is_none();
        self.skip_ws_or_asterisk();
        let name = self.bracket_name()?;
        let indent_text = self.skip_ws_or_asterisk();
        if name_first && !self.link_ahead() {
            ty = self.try_type()?;
        }
        let comment = self.trailing(start, margin, &indent_text)?;
        if let Some(Node::TypeExpr(_, _, inner)) = &ty
            && object_type(&self.src[inner.0 as usize..inner.1 as usize])
            && let Some(literal) = self.nested_literal(&name, margin)?
        {
            ty = Some(literal);
            name_first = true;
        }
        let mut children = Vec::new();
        if name_first {
            children.push(name);
            children.extend(ty);
        } else {
            children.extend(ty);
            children.push(name);
        }
        children.extend(comment.nodes());
        Ok(children)
    }

    /// The source text of a parameter tag's name.
    fn name_text(&self, name: &Node) -> &'s str {
        let (s, e) = match name {
            Node::Ident(s, e) => (*s, *e),
            Node::Qualified { start, name, .. } => (*start, name.1),
            _ => (0, 0),
        };
        self.src.get(s as usize..e as usize).unwrap_or_default()
    }

    /// `parseNestedTypeLiteral`: the `@param` tags right after a tag whose type is `Object`, as
    /// long as each names a member of `parent` (`parent.x`); `None` when none does. The literal
    /// and its type expression run from the first of them to where the last ends.
    fn nested_literal(&mut self, parent: &Node, margin: i64) -> Parsed<Option<Node>> {
        let parent = self.name_text(parent).to_string();
        let pos = self.full;
        let mut children = Vec::new();
        loop {
            let saved = self.save();
            match self.child_parameter(&parent, margin)? {
                Some(child) => children.push(child),
                None => {
                    self.restore(saved);
                    break;
                }
            }
        }
        if children.is_empty() {
            return Ok(None);
        }
        let end = self.full;
        Ok(Some(Node::Doc(
            "JSDocTypeExpression",
            pos,
            end,
            vec![Node::Doc("JSDocTypeLiteral", pos, end, children)],
        )))
    }

    /// `parseChildParameterOrPropertyTag` with `tryParseChildTag`, where the comment before
    /// stopped: at the next tag's `@` (or the comment's end). A `@param` whose name is
    /// `parent.<member>` is a member; any other tag ends the members (`None`).
    fn child_parameter(&mut self, parent: &str, margin: i64) -> Parsed<Option<Node>> {
        if self.next() != T::At {
            return Ok(None);
        }
        let start = self.ts;
        // `parseJSDocIdentifierName`: a missing name (`@>`, `@ x`) is empty, which is no tag
        // `tryParseChildTag` knows: the members end (finding 5490).
        if self.next() != T::Ident {
            return Ok(None);
        }
        let tag_name = Node::Ident(self.ts, self.pos);
        match self.text() {
            "param" | "arg" | "argument" => {}
            "template" | "this" => {
                return Err(
                    "a JSDoc @template or @this tag among the members of a @param of type Object"
                        .to_string(),
                );
            }
            _ => return Ok(None),
        }
        self.next();
        self.skip_ws_or_asterisk();
        let rest = self.parameter_tag(start, margin)?;
        let member = rest.iter().any(|n| match n {
            Node::Qualified { left, .. } => self.name_text(left) == parent,
            _ => false,
        });
        if !member {
            return Ok(None);
        }
        let mut children = vec![tag_name];
        children.extend(rest);
        Ok(Some(Node::Doc(
            "JSDocParameterTag",
            start,
            self.full,
            children,
        )))
    }

    /// `parseAuthorNameAndEmail`: the author's name, to the line's end, an `@` outside the
    /// e-mail, or after the e-mail's `>`.
    fn author_name(&mut self) -> Parsed<()> {
        let mut in_email = false;
        while !matches!(self.tok, T::Eof | T::Nl) {
            let text = self.text();
            if text == "<" {
                in_email = true;
            } else if self.tok == T::At && !in_email {
                break;
            } else if text == ">" && in_email {
                // `resetTokenState` after the `>`: the parser's token stays `>`, read as text.
                self.ts = self.pos;
                self.full = self.pos;
                self.tok = T::Other;
                return Ok(());
            }
            self.next();
        }
        Ok(())
    }

    /// `lookAhead(parseJSDocLinkPrefix)`.
    fn link_ahead(&mut self) -> bool {
        let saved = self.save();
        self.skip_ws_or_asterisk();
        let found = self.tok == T::LBrace
            && self.next() == T::At
            && self.next() == T::Ident
            && matches!(self.text(), "link" | "linkcode" | "linkplain");
        self.restore(saved);
        found
    }

    /// `tryParseTypeExpression`.
    fn try_type(&mut self) -> Parsed<Option<Node>> {
        self.skip_ws_or_asterisk();
        if self.tok == T::LBrace {
            Ok(Some(self.type_expr()?))
        } else {
            Ok(None)
        }
    }

    /// `parseJSDocTypeExpression` at its `{`: the type is what lies to the matching `}`.
    fn type_expr(&mut self) -> Parsed<Node> {
        let (full, open) = (self.full, self.ts);
        let close = self.matching(open + 1, b'}')?;
        // The token after the brace is scanned before a line's leading `*` is skipped: a type
        // that starts on a later line starts with that `*` (a `JSDocAllType`, and an error).
        let first = self.src[open as usize + 1..close as usize]
            .find(|c: char| !matches!(c, ' ' | '\t'))
            .map(|i| self.src.as_bytes()[open as usize + 1 + i]);
        if matches!(first, Some(b'\n' | b'\r')) {
            return Err("a JSDoc type that starts on the line after its brace".to_string());
        }
        self.pos = close + 1;
        self.next();
        Ok(Node::TypeExpr(full, close + 1, (open + 1, close)))
    }

    /// The `close` that ends what opened before `from`, over brackets of every kind and past
    /// quoted text.
    fn matching(&self, from: u32, close: u8) -> Parsed<u32> {
        let bytes = self.src.as_bytes();
        let mut depth = 0i32;
        let mut at = from;
        while at < self.end {
            let b = bytes[at as usize];
            match b {
                b'\'' | b'"' | b'`' => {
                    let quote = b;
                    at += 1;
                    while at < self.end && bytes[at as usize] != quote {
                        if matches!(bytes[at as usize], b'\n' | b'\r') {
                            return Err("a JSDoc type with a string over several lines".to_string());
                        }
                        at += 1;
                    }
                }
                b'{' | b'[' | b'(' => depth += 1,
                // Type arguments nest too, when they are what is closed (`=>` is no bracket).
                b'<' if close == b'>' => depth += 1,
                b'>' if close == b'>' && at > 0 && bytes[at as usize - 1] == b'=' => {}
                b'}' | b']' | b')' if depth > 0 => depth -= 1,
                b'>' if close == b'>' && depth > 0 => depth -= 1,
                _ if b == close && depth == 0 => return Ok(at),
                b'}' | b']' | b')' => {
                    return Err("a JSDoc type whose brackets do not match".to_string());
                }
                _ => {}
            }
            at += 1;
        }
        Err("an unclosed JSDoc type inside a body".to_string())
    }

    /// `parseBracketNameInPropertyAndParamTag`: the name, an `Identifier` or a `QualifiedName`.
    fn bracket_name(&mut self) -> Parsed<Node> {
        let bracketed = self.tok == T::LBracket;
        if bracketed {
            self.next();
            self.skip_ws();
        }
        let backquoted = self.tok == T::Backtick;
        if backquoted {
            self.next();
        }
        let name = self.entity_name()?;
        if backquoted {
            if self.tok != T::Backtick {
                return Err("a JSDoc parameter name with an unclosed backtick".to_string());
            }
            self.next();
        }
        if bracketed {
            self.skip_ws();
            if self.tok == T::Eq {
                // The default, an expression TypeScript parses and drops, to the `]`.
                let close = self.matching(self.pos, b']')?;
                self.pos = close;
                self.next();
            }
            if self.tok != T::RBracket {
                return Err("a JSDoc parameter name whose `[` is not closed".to_string());
            }
            self.next_ordinary()?;
        }
        Ok(name)
    }

    /// `parseJSDocEntityName`.
    ///
    /// A name that is not there (`parseJSDocIdentifierName` before a token that is no name) is a
    /// missing identifier, with no width: read here before a dot (a rest parameter written
    /// `...name`: three dots, each a dot of a qualified name) and after one (`label.`, bug 1132).
    fn entity_name(&mut self) -> Parsed<Node> {
        let dot = |me: &Self| me.text() == "." && me.tok == T::Other;
        if self.tok != T::Ident && !dot(self) {
            return Err("a JSDoc parameter with no name inside a body".to_string());
        }
        let start = self.ts;
        let mut name = if self.tok == T::Ident {
            let ident = Node::Ident(self.ts, self.pos);
            self.next();
            self.empty_brackets()?;
            ident
        } else {
            Node::Ident(self.ts, self.ts)
        };
        while dot(self) {
            let part = self.jsdoc_name_after_dot()?;
            self.empty_brackets()?;
            name = Node::Qualified {
                left: Box::new(name),
                start,
                name: part,
                end: self.full,
            };
        }
        Ok(name)
    }

    /// `[]` after a name (`parseOptional(OpenBracket)`, then `parseExpected(CloseBracket)`).
    fn empty_brackets(&mut self) -> Parsed<()> {
        if self.tok == T::LBracket {
            if self.next_ordinary()? != T::RBracket {
                return Err("a JSDoc name with `[` not followed by `]`".to_string());
            }
            self.next_ordinary()?;
        }
        Ok(())
    }

    /// `parseTemplateTagTypeParameter`.
    fn type_parameter(&mut self) -> Parsed<Option<Node>> {
        let start = self.ts;
        let bracketed = self.tok == T::LBracket;
        if bracketed {
            self.next();
            self.skip_ws();
        }
        if self.tok != T::Ident {
            if bracketed {
                return Err("a JSDoc template parameter with no name inside a body".to_string());
            }
            return Ok(None);
        }
        if matches!(self.text(), "const" | "in" | "out") {
            return Err("a JSDoc template parameter with a modifier inside a body".to_string());
        }
        let name = (self.ts, self.pos);
        self.next();
        let mut default = None;
        if bracketed {
            self.skip_ws();
            if self.tok != T::Eq {
                return Err("a bracketed JSDoc template parameter with no default".to_string());
            }
            let close = self.matching(self.pos, b']')?;
            default = Some((self.pos, close));
            self.pos = close + 1;
            let end = self.pos;
            self.next_ordinary()?;
            return Ok(Some(Node::TypeParam(start, end, name, default)));
        }
        Ok(Some(Node::TypeParam(start, name.1, name, default)))
    }

    /// `parseJSDocNameReference` (`@see`'s name), in braces or not.
    fn name_reference(&mut self) -> Parsed<Node> {
        let start = self.ts;
        let braced = self.tok == T::LBrace;
        if braced {
            self.next_ordinary()?;
        }
        if self.tok != T::Ident {
            return Err("a JSDoc @see with no name inside a body".to_string());
        }
        // The first name out of braces is the JSDoc scanner's, hyphens and all (`@see
        // route-permissions.ts`); any other is the ordinary scanner's, which ends at a hyphen.
        let from = self.full;
        let (s, e) = self.identifier()?;
        let mut name = Node::Ident(s, e);
        while self.text() == "." {
            self.next_ordinary()?;
            if self.text() == "<" {
                // `Array.<string>`: the name ends before the dot (`parseEntityName`), which is a
                // token of the reference.
                break;
            }
            name = Node::Qualified {
                left: Box::new(name),
                start: from,
                name: self.right_side_of_dot()?,
                end: self.full,
            };
        }
        let name = self.members(name, from)?;
        if braced && self.tok == T::RBrace {
            self.next();
        }
        // The reference ends where the next token's trivia starts (`getNodePos()`).
        Ok(Node::Reference(Box::new(name), start, self.full))
    }

    /// `parseExpressionWithTypeArgumentsForAugments`.
    fn heritage(&mut self) -> Parsed<Node> {
        let braced = self.tok == T::LBrace;
        if braced {
            self.next_ordinary()?;
        }
        if self.tok != T::Ident || self.text().contains('-') {
            return Err("a JSDoc heritage tag with no class name inside a body".to_string());
        }
        let start = self.ts;
        let mut names = vec![(self.ts, self.pos)];
        self.next();
        while self.text() == "." {
            names.push(self.jsdoc_name_after_dot()?);
        }
        let mut end = self.full;
        let mut args = None;
        if self.text() == "<" {
            let open = self.ts;
            let close = self.matching(open + 1, b'>')?;
            args = Some((open, close + 1));
            end = close + 1;
            self.pos = end;
            self.next_ordinary()?;
        }
        if braced {
            self.skip_ws();
            if self.tok != T::RBrace {
                return Err("a JSDoc heritage tag whose brace is not closed".to_string());
            }
            self.next_ordinary()?;
        }
        Ok(Node::Heritage(start, end, names, args))
    }

    /// `parseTrailingTagComments`.
    fn trailing(&mut self, tag_start: u32, margin: i64, indent_text: &str) -> Parsed<Comment> {
        let mut margin = margin;
        if indent_text.is_empty() {
            margin += i64::from(self.ts) - i64::from(tag_start);
        }
        let initial = slice16(indent_text, margin);
        self.tag_comment(margin, Some(initial))
    }

    /// `parseTagComments(indent, initialMargin)`: a tag's comment, to the next tag.
    fn tag_comment(&mut self, indent: i64, initial: Option<String>) -> Parsed<Comment> {
        let mut indent = indent;
        let mut comments: Vec<String> = Vec::new();
        let mut parts: Vec<Node> = Vec::new();
        let mut state = State::BeginningOfLine;
        let mut margin: Option<i64> = None;
        let mut text_from = self.full;
        let push =
            |text: &str, comments: &mut Vec<String>, indent: &mut i64, margin: &mut Option<i64>| {
                if margin.is_none_or(|m| m == 0) {
                    *margin = Some(*indent);
                }
                comments.push(text.to_string());
                *indent += utf16(text);
            };
        if let Some(initial) = initial {
            if !initial.is_empty() {
                push(&initial, &mut comments, &mut indent, &mut margin);
            }
            state = State::SawAsterisk;
        }
        loop {
            match self.tok {
                T::Nl => {
                    state = State::BeginningOfLine;
                    comments.push(self.text().to_string());
                    indent = 0;
                }
                T::At => {
                    // `resetTokenState` before the `@`: the next token is that `@` again, its full
                    // start where it starts.
                    self.pos = self.ts;
                    self.full = self.ts;
                    break;
                }
                T::Eof => break,
                T::Ws => {
                    let ws = self.text();
                    let len = utf16(ws);
                    if let Some(m) = margin
                        && indent + len > m
                    {
                        comments.push(slice16(ws, m - indent));
                        state = State::SavingComments;
                    }
                    indent += len;
                }
                T::LBrace => {
                    state = State::SavingComments;
                    let before = self.full;
                    if let Some(link) = self.link()? {
                        parts.push(Node::Doc("JSDocText", text_from, before, Vec::new()));
                        parts.push(link);
                        comments.clear();
                        text_from = self.pos;
                    } else {
                        let text = self.text();
                        push(text, &mut comments, &mut indent, &mut margin);
                    }
                }
                T::Backtick => {
                    state = if state == State::SavingBackticks {
                        State::SavingComments
                    } else {
                        State::SavingBackticks
                    };
                    let text = self.text();
                    push(text, &mut comments, &mut indent, &mut margin);
                }
                T::Text => {
                    if state != State::SavingBackticks {
                        state = State::SavingComments;
                    }
                    let text = self.text();
                    push(text, &mut comments, &mut indent, &mut margin);
                }
                T::Star if state == State::BeginningOfLine => {
                    state = State::SawAsterisk;
                    indent += 1;
                }
                _ => {
                    if state != State::SavingBackticks {
                        state = State::SavingComments;
                    }
                    let text = self.text();
                    push(text, &mut comments, &mut indent, &mut margin);
                }
            }
            if matches!(state, State::SavingComments | State::SavingBackticks) {
                self.next_text(state == State::SavingBackticks);
            } else {
                self.next();
            }
        }
        while comments.first().is_some_and(|c| c == "\n" || c == "\r") {
            comments.remove(0);
        }
        let text = !comments.concat().trim_end().is_empty();
        Ok(if !parts.is_empty() {
            if text {
                // From the last link's end to where the comment stops: the next tag's `@`, or the
                // comment's end (`finishNode` at the token the loop stopped at).
                parts.push(Node::Doc("JSDocText", text_from, self.ts, Vec::new()));
            }
            Comment::Parts(parts)
        } else if text {
            Comment::Text
        } else {
            Comment::None
        })
    }
}

/// `text.slice(from)`, in UTF-16 units as JavaScript counts them.
fn slice16(text: &str, from: i64) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let from = from.clamp(0, units.len() as i64) as usize;
    String::from_utf16_lossy(&units[from..])
}

/// `removeTrailingWhitespace`.
fn remove_trailing_whitespace(comments: &mut Vec<String>) {
    while let Some(last) = comments.last_mut() {
        let trimmed = last.trim_end();
        if trimmed.is_empty() {
            comments.pop();
        } else {
            if trimmed.len() < last.len() {
                *last = trimmed.to_string();
            }
            break;
        }
    }
}

impl Emitter<'_, '_> {
    /// One JSDoc comment: the `JSDoc` node and what `forEachChild` finds in it.
    pub(super) fn jsdoc(&mut self, s: u32, e: u32) {
        let mut parser = Parser::new(self.source, s, e);
        let nodes = match parser.comment() {
            Ok(nodes) => nodes,
            Err(reason) => return self.fail(reason),
        };
        self.out.push(("JSDoc", s, e));
        for node in &nodes {
            self.jsdoc_node(node);
            if self.err.is_some() {
                return;
            }
        }
    }

    fn jsdoc_node(&mut self, node: &Node) {
        match node {
            Node::Doc(kind, start, end, children) => {
                self.out.push((kind, *start, *end));
                for child in children {
                    self.jsdoc_node(child);
                }
            }
            Node::Ident(s, e) => self.out.push(("Identifier", *s, *e)),
            other => {
                // An ordinary node: its tokens are scanned as any node's.
                let start = match other {
                    Node::Qualified { start: s, .. }
                    | Node::Member(_, s, _, _)
                    | Node::Reference(_, s, _)
                    | Node::TypeExpr(s, _, _)
                    | Node::TypeParam(s, _, _, _)
                    | Node::Heritage(s, _, _, _) => *s,
                    Node::Clause(clause) => clause.start(),
                    Node::Attributes(attributes) => attributes.start(),
                    _ => 0,
                };
                self.frames.push(Frame {
                    cursor: start,
                    at: usize::MAX,
                    comments: Vec::new(),
                });
                self.in_jsdoc_name = matches!(
                    other,
                    Node::Qualified { .. }
                        | Node::Member(..)
                        | Node::Reference(..)
                        | Node::TypeParam(..)
                );
                self.ordinary(other);
                self.in_jsdoc_name = false;
                self.frames.pop();
            }
        }
    }

    /// A node of two names, the second an identifier.
    fn dotted(&mut self, kind: &'static str, left: &Node, start: u32, name: (u32, u32), end: u32) {
        self.open(kind, start);
        self.ordinary(left);
        self.leaf("Identifier", name.0, name.1);
        self.close(end);
    }

    fn ordinary(&mut self, node: &Node) {
        match node {
            Node::Ident(s, e) => self.leaf("Identifier", *s, *e),
            Node::Qualified {
                left,
                start,
                name,
                end,
            } => self.dotted("QualifiedName", left, *start, *name, *end),
            Node::Member(left, start, name, end) => {
                self.dotted("JSDocMemberName", left, *start, *name, *end);
            }
            Node::Reference(name, start, end) => {
                self.open("JSDocNameReference", *start);
                self.ordinary(name);
                self.close(*end);
            }
            Node::TypeExpr(start, end, inner) => {
                self.open("JSDocTypeExpression", *start);
                self.in_jsdoc_type = true;
                self.jsdoc_type(inner.0, inner.1);
                self.close(*end);
                self.in_jsdoc_type = false;
            }
            Node::TypeParam(start, end, name, default) => {
                self.open("TypeParameter", *start);
                self.leaf("Identifier", name.0, name.1);
                if let Some((s, e)) = default {
                    self.typed.push((*s, *e));
                    self.gap(*s);
                    self.in_jsdoc_name = false;
                    self.in_jsdoc_type = true;
                    self.jsdoc_type(*s, *e);
                    self.in_jsdoc_type = false;
                    self.in_jsdoc_name = true;
                }
                self.close(*end);
            }
            Node::Heritage(start, end, names, args) => {
                self.open("ExpressionWithTypeArguments", *start);
                // `a.b.c`: property accesses, the outermost first.
                for _ in 1..names.len() {
                    self.open("PropertyAccessExpression", *start);
                }
                for (i, (s, e)) in names.iter().enumerate() {
                    // A name here starts where it stands, whatever spaces come before it
                    // (`parseJSDocIdentifierName`), unlike a type's.
                    self.full_starts.push((*s, *s));
                    self.leaf("Identifier", *s, *e);
                    if i > 0 {
                        self.close(*e);
                    }
                }
                if let Some((s, e)) = args {
                    self.in_jsdoc_type = true;
                    self.type_arguments_at(*s, *e);
                    self.in_jsdoc_type = false;
                }
                self.close(*end);
            }
            Node::Clause(clause) => {
                self.in_jsdoc_type = true;
                self.import_clause_tag(clause);
                self.in_jsdoc_type = false;
            }
            Node::Attributes(attributes) => {
                self.in_jsdoc_type = true;
                self.import_attributes_tag(attributes);
                self.in_jsdoc_type = false;
            }
            Node::Doc(..) => self.fail("a JSDoc node inside an ordinary one"),
        }
    }

    /// A type in a JSDoc type expression (`parseJSDocType`), with JSDoc's own forms: `...T`,
    /// `T=`, `?T`, `T?`, `!T`, `T!`, `*`, `?` and `function(…): T`, at the top of the type; inside
    /// it an ordinary TypeScript type (`Array.<T>` read as `Array<T>`, its dot a token).
    fn jsdoc_type(&mut self, start: u32, end: u32) {
        let (start, end) = self.trimmed(start, end);
        if start >= end {
            return self.fail("an empty JSDoc type inside a body");
        }
        let text = &self.source[start as usize..end as usize];
        if text.ends_with('=') && !text.ends_with("=>") {
            self.open("JSDocOptionalType", start);
            self.jsdoc_type(start, end - 1);
            return self.close(end);
        }
        if text.starts_with("...") {
            self.open("JSDocVariadicType", start);
            self.jsdoc_operand(start + 3, end);
            return self.close(end);
        }
        self.jsdoc_operand(start, end)
    }

    fn jsdoc_operand(&mut self, start: u32, end: u32) {
        let (start, end) = self.trimmed(start, end);
        let text = &self.source[start as usize..end as usize];
        let top = top_level(text);
        match text {
            "*" => {
                self.open("JSDocAllType", start);
                return self.close(end);
            }
            "?" => {
                self.open("JSDocUnknownType", start);
                return self.close(end);
            }
            _ => {}
        }
        if text.starts_with('?') {
            self.open("JSDocNullableType", start);
            self.jsdoc_operand(start + 1, end);
            return self.close(end);
        }
        if text.starts_with('!') {
            if top.union || top.bracket {
                return self.fail("a JSDoc `!` type over a union or an array inside a body");
            }
            self.open("JSDocNonNullableType", start);
            self.jsdoc_operand(start + 1, end);
            return self.close(end);
        }
        if (text.ends_with('?') || text.ends_with('!')) && text.len() > 1 {
            if top.union {
                return self.fail("a JSDoc postfix `?` or `!` on a union member inside a body");
            }
            let kind = if text.ends_with('?') {
                "JSDocNullableType"
            } else {
                "JSDocNonNullableType"
            };
            self.open(kind, start);
            self.jsdoc_operand(start, end - 1);
            return self.close(end);
        }
        if let Some(rest) = text.strip_prefix("function")
            && rest.trim_start().starts_with('(')
        {
            return self.jsdoc_function(start, end);
        }
        self.plain_type(start, end);
    }

    /// `function(T, U): R`: its parameters are types (or `this: T`, `new: T`).
    fn jsdoc_function(&mut self, start: u32, end: u32) {
        let source = self.source;
        let paren = start + source[start as usize..end as usize].find('(').unwrap_or(0) as u32;
        let parser = Parser::new(source, 0, end + 2);
        let close = match parser.matching(paren + 1, b')') {
            Ok(close) => close,
            Err(reason) => return self.fail(reason),
        };
        self.open("JSDocFunctionType", start);
        self.open("SyntaxList", paren + 1);
        for (s, e) in split_top(source, paren + 1, close) {
            let (s, e) = self.trimmed(s, e);
            if s >= e {
                continue;
            }
            self.open("Parameter", s);
            let param = &source[s as usize..e as usize];
            let named = ["this", "new"].iter().find_map(|w| {
                param
                    .strip_prefix(w)
                    .filter(|r| r.trim_start().starts_with(':'))
                    .map(|_| w.len() as u32)
            });
            let type_start = match named {
                Some(len) => {
                    self.leaf("Identifier", s, s + len);
                    s + param.find(':').unwrap_or(0) as u32 + 1
                }
                None => s,
            };
            self.jsdoc_type(type_start, e);
            self.close(e);
        }
        let list_end = self
            .frames
            .last()
            .map_or(paren + 1, |f| f.cursor.max(paren + 1));
        self.close(list_end);
        let after = &source[close as usize + 1..end as usize];
        if let Some(colon) = after.find(':') {
            let ret = close + 1 + colon as u32 + 1;
            self.jsdoc_type(ret, end);
        } else if !after.trim().is_empty() {
            return self.fail("a JSDoc function type with text after its parameters");
        }
        self.close(end);
    }

    /// `start..end` without the spaces around it, nor a line's leading `*` within a JSDoc.
    fn trimmed(&self, mut start: u32, mut end: u32) -> (u32, u32) {
        while start < end
            && (is_space_byte(self.byte(start))
                || (self.byte(start) == b'*' && self.line_leading(start)))
        {
            start += 1;
        }
        while end > start
            && (is_space_byte(self.byte(end - 1))
                || (self.byte(end - 1) == b'*' && end - 1 > start && self.line_leading(end - 1)))
        {
            end -= 1;
        }
        (start, end)
    }

    /// An ordinary TypeScript type at `start..end`, parsed where it stands.
    fn plain_type(&mut self, start: u32, end: u32) {
        let prefix = "let _:";
        if (start as usize) < prefix.len() + 1 {
            return self.fail("a JSDoc type at the start of a file");
        }
        // The same bytes at the same offsets, a line's leading `*` and `Array.<T>`'s dot blanked.
        let mut body: Vec<u8> = self.source.as_bytes()[start as usize..end as usize].to_vec();
        blank_leading_asterisks(&mut body);
        for i in 0..body.len().saturating_sub(1) {
            if body[i] == b'.' && body[i + 1] == b'<' {
                body[i] = b' ';
            }
        }
        let Ok(body) = String::from_utf8(body) else {
            return self.fail("a JSDoc type this engine does not read inside a body");
        };
        let mut synthetic = String::with_capacity(end as usize + 1);
        synthetic.push_str(prefix);
        synthetic.push_str(&" ".repeat(start as usize - prefix.len()));
        synthetic.push_str(&body);
        synthetic.push(';');
        let allocator = oxc_allocator::Allocator::default();
        let parsed =
            oxc_parser::Parser::new(&allocator, &synthetic, oxc_span::SourceType::ts()).parse();
        let ty = match parsed.program.body.first() {
            Some(oxc_ast::ast::Statement::VariableDeclaration(v))
                if parsed.diagnostics.is_empty() && parsed.program.body.len() == 1 =>
            {
                v.declarations
                    .first()
                    .and_then(|d| d.type_annotation.as_ref())
                    .map(|t| &t.type_annotation)
            }
            _ => None,
        };
        let Some(ty) = ty else {
            if self.union_with_function_member(start, &body) {
                return;
            }
            return self.fail("a JSDoc type this engine does not read inside a body");
        };
        if oxc_span::GetSpan::span(ty).end != end {
            return self.fail("a JSDoc type this engine does not read whole inside a body");
        }
        self.ts_type(ty);
    }

    /// A union with a function type for a member, unparenthesized (`string|(a: T) => boolean`):
    /// TypeScript parses the function type as the member, with an error
    /// (`parseFunctionOrConstructorTypeToError`), and oxc does not parse it. The members are read
    /// one by one where they stand; the function type is the last, its return type taking the
    /// rest. `false` (nothing emitted) where the type is not that.
    fn union_with_function_member(&mut self, start: u32, body: &str) -> bool {
        let bytes = body.as_bytes();
        // The top-level `|`s, and whether a top-level `=>` follows each.
        let (mut depth, mut at, mut quote) = (0i32, 0usize, None::<u8>);
        let mut bars: Vec<usize> = Vec::new();
        let mut arrows: Vec<usize> = Vec::new();
        while at < bytes.len() {
            let b = bytes[at];
            match (quote, b) {
                (Some(q), _) if b == q => quote = None,
                (Some(_), _) => {}
                (None, b'\'' | b'"' | b'`') => quote = Some(b),
                (None, b'(' | b'[' | b'{' | b'<') => depth += 1,
                (None, b'>') if at > 0 && bytes[at - 1] == b'=' => {
                    if depth == 0 {
                        arrows.push(at - 1);
                    }
                }
                (None, b')' | b']' | b'}' | b'>') => depth -= 1,
                (None, b'|') if depth == 0 => bars.push(at),
                _ => {}
            }
            at += 1;
        }
        // The member starting after a `|` that is a function type: `(` or `new`, an `=>` after it.
        let starts_function = |from: usize| {
            let rest = body[from..].trim_start();
            (rest.starts_with('(') || rest.starts_with("new ") || rest.starts_with("new("))
                && arrows.iter().any(|&a| a > from)
        };
        let Some(first_function) = bars.iter().position(|&bar| starts_function(bar + 1)) else {
            return false;
        };
        let mut members: Vec<(usize, usize)> = Vec::new();
        let mut from = 0;
        for &bar in &bars[..first_function] {
            members.push((from, bar));
            from = bar + 1;
        }
        members.push((from, bars[first_function]));
        members.push((bars[first_function] + 1, body.len()));
        let members: Vec<(u32, u32)> = members
            .into_iter()
            .map(|(s, e)| {
                let text = &body[s..e];
                let lead = text.len() - text.trim_start().len();
                let trail = text.len() - text.trim_end().len();
                (start + (s + lead) as u32, start + (e - trail) as u32)
            })
            .collect();
        if members.iter().any(|(s, e)| s >= e) {
            return false;
        }
        // Each member must read whole on its own before any is written.
        if !members
            .iter()
            .all(|&(s, e)| self.union_member(body, start, s, e, false))
        {
            return false;
        }
        let end = members.last().map_or(start, |m| m.1);
        self.open("UnionType", members[0].0);
        self.open("SyntaxList", members[0].0);
        for &(s, e) in &members {
            self.union_member(body, start, s, e, true);
        }
        self.close(end);
        self.close(end);
        true
    }

    /// One member of `union_with_function_member` at `s..e` (`body` starts at `start`), parsed
    /// where it stands: whether it reads whole, and when `emit`, its nodes written.
    fn union_member(&mut self, body: &str, start: u32, s: u32, e: u32, emit: bool) -> bool {
        let prefix = "let _:";
        let mut synthetic = String::with_capacity(e as usize + 1);
        synthetic.push_str(prefix);
        synthetic.push_str(&" ".repeat(s as usize - prefix.len()));
        synthetic.push_str(&body[(s - start) as usize..(e - start) as usize]);
        synthetic.push(';');
        let allocator = oxc_allocator::Allocator::default();
        let parsed =
            oxc_parser::Parser::new(&allocator, &synthetic, oxc_span::SourceType::ts()).parse();
        let ty = match parsed.program.body.first() {
            Some(oxc_ast::ast::Statement::VariableDeclaration(v))
                if parsed.diagnostics.is_empty() && parsed.program.body.len() == 1 =>
            {
                v.declarations
                    .first()
                    .and_then(|d| d.type_annotation.as_ref())
                    .map(|t| &t.type_annotation)
            }
            _ => None,
        };
        match ty {
            Some(ty) if oxc_span::GetSpan::span(ty).end == e => {
                if emit {
                    self.ts_type(ty);
                }
                true
            }
            _ => false,
        }
    }

    /// `<T, U>` at `start..end` (from `<` to after `>`), as a type reference's arguments.
    fn type_arguments_at(&mut self, start: u32, end: u32) {
        let prefix = "let _:";
        if (start as usize) < prefix.len() + 2 {
            return self.fail("a JSDoc type at the start of a file");
        }
        let mut body: Vec<u8> = self.source.as_bytes()[start as usize..end as usize].to_vec();
        blank_leading_asterisks(&mut body);
        let Ok(body) = String::from_utf8(body) else {
            return self.fail("JSDoc type arguments this engine does not read inside a body");
        };
        let mut synthetic = String::with_capacity(end as usize + 1);
        synthetic.push_str(prefix);
        synthetic.push_str(&" ".repeat(start as usize - prefix.len() - 1));
        synthetic.push('X');
        synthetic.push_str(&body);
        synthetic.push(';');
        let allocator = oxc_allocator::Allocator::default();
        let parsed =
            oxc_parser::Parser::new(&allocator, &synthetic, oxc_span::SourceType::ts()).parse();
        let args = match parsed.program.body.first() {
            Some(oxc_ast::ast::Statement::VariableDeclaration(v))
                if parsed.diagnostics.is_empty() =>
            {
                v.declarations
                    .first()
                    .and_then(|d| d.type_annotation.as_ref())
                    .and_then(|t| match &t.type_annotation {
                        oxc_ast::ast::TSType::TSTypeReference(r) => r.type_arguments.as_ref(),
                        _ => None,
                    })
            }
            _ => None,
        };
        let Some(args) = args else {
            return self.fail("JSDoc type arguments this engine does not read inside a body");
        };
        self.type_arguments(args);
    }
}

fn is_space_byte(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// A line's leading `*` (after a line break and spaces) is trivia inside a JSDoc type.
fn blank_leading_asterisks(body: &mut [u8]) {
    let mut line_start = false;
    for b in body.iter_mut() {
        match *b {
            b'\n' | b'\r' => line_start = true,
            b' ' | b'\t' => {}
            b'*' if line_start => {
                *b = b' ';
                line_start = false;
            }
            _ => line_start = false,
        }
    }
}

struct Top {
    /// A `|` or `&` outside brackets.
    union: bool,
    /// A `[` outside other brackets.
    bracket: bool,
}

fn top_level(text: &str) -> Top {
    let mut depth = 0i32;
    let mut top = Top {
        union: false,
        bracket: false,
    };
    for b in text.bytes() {
        match b {
            b'[' if depth == 0 => {
                top.bracket = true;
                depth += 1;
            }
            b'(' | b'{' | b'<' | b'[' => depth += 1,
            b')' | b'}' | b'>' | b']' => depth -= 1,
            b'|' | b'&' if depth == 0 => top.union = true,
            _ => {}
        }
    }
    top
}

/// `start..end` split at the commas outside brackets.
fn split_top(source: &str, start: u32, end: u32) -> Vec<(u32, u32)> {
    let bytes = source.as_bytes();
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut from = start;
    for at in start..end {
        match bytes[at as usize] {
            b'(' | b'{' | b'<' | b'[' => depth += 1,
            b')' | b'}' | b'>' | b']' => depth -= 1,
            b',' if depth == 0 => {
                out.push((from, at));
                from = at + 1;
            }
            _ => {}
        }
    }
    out.push((from, end));
    out
}
