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
use crate::reader::{
    JsDocType, OrdinaryToken, TypeEvent, jsdoc_default, jsdoc_type, jsdoc_type_arguments,
    jsdoc_type_unbraced, ordinary_token, reserved_word,
};

mod import_tag;
mod type_tags;

use type_tags::Target;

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
#[derive(Clone)]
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
    TypeExpr(u32, u32, Vec<TypeEvent>),
    /// `@template`'s type parameter: its span, its name, its default type and where that starts.
    TypeParam(u32, u32, (u32, u32), Option<(u32, Vec<TypeEvent>)>),
    /// `@implements`/`@augments`' class: where its trivia and it start, its end, the dotted names, and
    /// the type arguments.
    Heritage((u32, u32), u32, Vec<(u32, u32)>, Vec<TypeEvent>),
    /// `@typedef NS.Inner.Name`: a namespace's name, what it holds, its end.
    Namespace((u32, u32), Option<Box<Node>>, u32),
    /// `@import`'s clause and its attributes.
    Clause(import_tag::Clause),
    Attributes(import_tag::Attributes),
}

impl Node {
    fn end(&self) -> u32 {
        match self {
            Node::Doc(_, _, end, _)
            | Node::Ident(_, end)
            | Node::Qualified { end, .. }
            | Node::Member(_, _, _, end)
            | Node::Reference(_, _, end)
            | Node::TypeExpr(_, end, _)
            | Node::TypeParam(_, end, _, _)
            | Node::Heritage(_, end, _, _)
            | Node::Namespace(_, _, end) => *end,
            Node::Clause(clause) => clause.end(),
            Node::Attributes(attributes) => attributes.end(),
        }
    }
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
        Ok(self.at_token(self.pos, &token))
    }

    /// The scanner at a token the ordinary scanner read, its trivia from `full`.
    fn at_token(&mut self, full: u32, token: &OrdinaryToken) -> T {
        self.full = full;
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
            // Only a module's path ends at a space, which the JSDoc scanner read.
            text if text.trim().is_empty() => T::Ws,
            _ => T::Other,
        };
        self.tok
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
        if !matches!(self.tok, T::Ident | T::Private) {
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
                // `#name` is none after a dot, and stays to be read as a member.
                let part = if self.next_ordinary()? == T::Private {
                    self.missing_name()
                } else {
                    self.identifier_name()?
                };
                name = Node::Qualified {
                    left: Box::new(name),
                    start: from,
                    name: part,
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
            "import" | "typedef" | "callback" | "overload" => None,
            _ => Some("JSDocTag"),
        };
        let mut end = None;
        let tag_end = tag_name.end();
        let mut children = vec![tag_name];
        let kind = match (simple, name) {
            (Some(kind), _) => {
                children.extend(self.trailing(start, margin, &indent_text)?.nodes());
                kind
            }
            (None, "param" | "arg" | "argument") => {
                children.extend(self.parameter_tag(Target::Parameter, start, margin)?.1);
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
                children.extend(self.typed_tag(name, start, margin, &indent_text)?);
                match name {
                    "type" => "JSDocTypeTag",
                    "this" => "JSDocThisTag",
                    "enum" => "JSDocEnumTag",
                    _ => "JSDocSatisfiesTag",
                }
            }
            (None, "template") => {
                children.extend(self.template_tag(start, margin, &indent_text)?);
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
                // TypeScript asks what follows the token, whichever it is (`!@link x`).
                let saved = self.save();
                let link = self.next() == T::At && self.link_word();
                self.restore(saved);
                let markdown_or_link = self.tok == T::LBracket || link;
                if !markdown_or_link {
                    children.push(self.name_reference()?);
                }
                children.extend(self.trailing(start, margin, &indent_text)?.nodes());
                "JSDocSeeTag"
            }
            (None, "typedef") => {
                let (rest, ends) = self.typedef_tag((start, tag_end), margin, &indent_text)?;
                children.extend(rest);
                end = Some(ends);
                "JSDocTypedefTag"
            }
            (None, "callback" | "overload") => {
                let kind = if name == "callback" {
                    children.extend(self.name_with_namespace()?);
                    "JSDocCallbackTag"
                } else {
                    "JSDocOverloadTag"
                };
                let (rest, ends) = self.signature_tag(start, margin, &indent_text)?;
                children.extend(rest);
                end = Some(ends);
                kind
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
        Ok(Node::Doc(kind, start, end.unwrap_or(self.full), children))
    }

    /// `parseJSDocTypeExpression` where TypeScript reads a type without its braces too: it is the
    /// tokens that make one, over a line break as well, and the rest is the tag's comment
    /// (`@type String the words`). With none there it is a type with a missing name.
    fn type_with_or_without_braces(&mut self, tag: &str) -> Parsed<Node> {
        if self.tok == T::LBrace {
            return self.type_expr();
        }
        let start = self.full;
        let read = jsdoc_type_unbraced(&self.src[..self.end as usize], self.ts, self.pos)?;
        // Where nothing was read, the token is still the JSDoc scanner's: a backtick opens code.
        if read.next.start != self.ts {
            self.at_token(read.end, &read.next);
        }
        // `@satisfies` asks for both braces, and goes on without the one that is not there.
        if tag == "satisfies" && self.tok == T::RBrace {
            self.next();
        }
        Ok(Node::TypeExpr(start, self.full, read.events))
    }

    /// `@type`, `@this`, `@enum` and `@satisfies`, after the tag's name.
    fn typed_tag(
        &mut self,
        tag: &str,
        start: u32,
        margin: i64,
        indent_text: &str,
    ) -> Parsed<Vec<Node>> {
        let mut children = vec![self.type_with_or_without_braces(tag)?];
        if tag != "type" && tag != "satisfies" {
            self.skip_ws();
        }
        children.extend(self.trailing(start, margin, indent_text)?.nodes());
        Ok(children)
    }

    /// `parseTemplateTag`, after the tag's name.
    fn template_tag(&mut self, start: u32, margin: i64, indent_text: &str) -> Parsed<Vec<Node>> {
        let mut children = Vec::new();
        if self.tok == T::LBrace {
            children.push(self.type_expr()?);
        }
        loop {
            self.skip_ws();
            children.extend(self.type_parameter()?);
            self.skip_ws_or_asterisk();
            if self.tok != T::Comma {
                break;
            }
            self.next();
        }
        children.extend(self.trailing(start, margin, indent_text)?.nodes());
        Ok(children)
    }

    /// `parseParameterOrPropertyTag`, after the tag's name: its own name, and the tag's children
    /// after the tag's name (the name and the type in the order written, then the comment). A type
    /// that is `Object` or `object` (or an array of them) is replaced by the tags that follow
    /// and name a member of it (`parseNestedTypeLiteral`), and then the name comes first.
    fn parameter_tag(
        &mut self,
        target: Target,
        start: u32,
        margin: i64,
    ) -> Parsed<(Node, Vec<Node>)> {
        let mut ty = self.try_type()?;
        let mut name_first = ty.is_none();
        self.skip_ws_or_asterisk();
        let name = self.bracket_name()?;
        let indent_text = self.skip_ws_or_asterisk();
        if name_first && !self.link_ahead() {
            ty = self.try_type()?;
        }
        let comment = self.trailing(start, margin, &indent_text)?;
        if let Some(own) = &ty
            && let Some(literal) = self.nested_literal(own, &name, target, margin)?
        {
            ty = Some(literal);
            name_first = true;
        }
        let mut children = Vec::new();
        if name_first {
            children.push(name.clone());
            children.extend(ty);
        } else {
            children.extend(ty);
            children.push(name.clone());
        }
        children.extend(comment.nodes());
        Ok((name, children))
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
        let found = self.tok == T::LBrace && self.next() == T::At && self.link_word();
        self.restore(saved);
        found
    }

    /// `isJSDocLinkTag` of the word after an `@`.
    fn link_word(&mut self) -> bool {
        self.next() == T::Ident && matches!(self.text(), "link" | "linkcode" | "linkplain")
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

    /// `parseJSDocTypeExpression` at its `{`. Where TypeScript finds no `}` after the type, the
    /// expression ends before the token that is there, which is the tag's next (`{Mark~options}`).
    fn type_expr(&mut self) -> Parsed<Node> {
        let start = self.full;
        let events = self.read_type(jsdoc_type, self.ts + 1)?;
        if self.tok == T::RBrace {
            self.next();
        }
        Ok(Node::TypeExpr(start, self.full, events))
    }

    /// What `read` finds at `at`, in the comment; the scanner at the token after it.
    fn read_type(
        &mut self,
        read: fn(&str, u32) -> Result<JsDocType, String>,
        at: u32,
    ) -> Parsed<Vec<TypeEvent>> {
        let read = read(&self.src[..self.end as usize], at)?;
        self.at_token(read.end, &read.next);
        Ok(read.events)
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
        if backquoted && self.tok == T::Backtick {
            self.next();
        }
        if bracketed {
            self.skip_ws();
            if self.tok == T::Eq {
                // The default, an expression TypeScript parses and drops.
                let read = jsdoc_default(&self.src[..self.end as usize], self.pos)?;
                self.at_token(read.end, &read.next);
            }
            if self.tok == T::RBracket {
                self.next_ordinary()?;
            }
        }
        Ok(name)
    }

    /// `parseJSDocEntityName`.
    ///
    /// A name that is not there (`parseJSDocIdentifierName` before a token that is no name) is a
    /// missing identifier, with no width: before a dot (a rest parameter written `...name`: three
    /// dots, each a dot of a qualified name), after one (`label.`, bug 1132), or alone (`@param {string}`).
    fn entity_name(&mut self) -> Parsed<Node> {
        let dot = |me: &Self| me.text() == "." && me.tok == T::Other;
        let ident = if matches!(self.tok, T::Ident | T::Private) {
            let ident = (self.ts, self.pos);
            self.next();
            ident
        } else {
            self.missing_name()
        };
        self.empty_brackets()?;
        let start = ident.0;
        let mut name = Node::Ident(ident.0, ident.1);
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

    /// `[]` after a name (`parseOptional(OpenBracket)`, then `parseExpected(CloseBracket)`, which
    /// reads nothing where another token stands: `list [the words]`).
    fn empty_brackets(&mut self) -> Parsed<()> {
        if self.tok == T::LBracket && self.next_ordinary()? == T::RBracket {
            self.next_ordinary()?;
        }
        Ok(())
    }

    /// `parseTemplateTagTypeParameter`.
    fn type_parameter(&mut self) -> Parsed<Option<Node>> {
        let start = self.full;
        let bracketed = self.tok == T::LBracket;
        if bracketed {
            self.next();
            self.skip_ws();
        }
        if !matches!(self.tok, T::Ident | T::Private) {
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
            let from = self.pos;
            default = Some((from, self.read_type(jsdoc_type, from)?));
            if self.tok != T::RBracket {
                return Err("a JSDoc template parameter whose `[` is not closed".to_string());
            }
            self.next_ordinary()?;
            return Ok(Some(Node::TypeParam(start, self.full, name, default)));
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
        let full = self.full;
        let mut start = self.ts;
        let mut names = vec![(self.ts, self.pos)];
        if matches!(self.tok, T::Ident | T::Private) {
            self.next();
        } else {
            names = vec![self.missing_name()];
            start = self.full;
        }
        while self.text() == "." {
            names.push(self.jsdoc_name_after_dot()?);
        }
        let mut args = Vec::new();
        if self.text() == "<" {
            args = self.read_type(jsdoc_type_arguments, self.ts)?;
        }
        let end = self.full;
        if braced {
            self.skip_ws();
            if self.tok == T::RBrace {
                self.next_ordinary()?;
            }
        }
        Ok(Node::Heritage((full, start), end, names, args))
    }

    /// `parseTrailingTagComments` where the scanner is.
    fn trailing(&mut self, tag_start: u32, margin: i64, indent_text: &str) -> Parsed<Comment> {
        self.trailing_from(tag_start, self.ts, margin, indent_text)
    }

    /// `parseTrailingTagComments`, the tag so far ending at `end`.
    fn trailing_from(
        &mut self,
        tag_start: u32,
        end: u32,
        margin: i64,
        indent_text: &str,
    ) -> Parsed<Comment> {
        let mut margin = margin;
        if indent_text.is_empty() {
            margin += i64::from(end) - i64::from(tag_start);
        }
        let initial = slice16(indent_text, margin);
        self.tag_comment(margin, Some(initial))
    }

    /// `resetTokenState(getTokenEnd() - 1)` at an `@`: the next token is that `@` again. A tag whose
    /// comment is asked for twice (`@typedef`, `@callback`) steps back twice, to the character before
    /// it, and a character that is no space makes the `@` text (`{A@b`).
    fn step_back(&mut self) {
        let before = self.src[..self.pos as usize].chars().next_back();
        self.pos -= before.map_or(0, |c| u32::try_from(c.len_utf8()).unwrap_or(0));
        (self.ts, self.full) = (self.pos, self.pos);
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
                    self.step_back();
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
        let at = self.out.len();
        self.out.push(("JSDoc", s, e));
        self.jsdoc_children(at, &nodes);
    }

    /// The children of the JSDoc node at `at`, each placed in it: by position alone one lies in
    /// another where a literal spans its whole tag, or in none where a comment runs past its tag.
    fn jsdoc_children(&mut self, at: usize, children: &[Node]) {
        for child in children {
            self.placed.push((self.out.len(), at));
            self.jsdoc_node(child);
            if self.err.is_some() {
                return;
            }
        }
    }

    fn jsdoc_node(&mut self, node: &Node) {
        match node {
            Node::Doc(kind, start, end, children) => {
                let at = self.out.len();
                self.out.push((kind, *start, *end));
                self.jsdoc_children(at, children);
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
                    | Node::Heritage((_, s), _, _, _) => *s,
                    Node::Namespace((s, _), _, _) => *s,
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
                        | Node::Namespace(..)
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
            Node::TypeExpr(start, end, events) => {
                self.typed.push((*start, *end));
                self.open("JSDocTypeExpression", *start);
                self.in_jsdoc_type = true;
                self.type_events(events);
                self.close(*end);
                self.in_jsdoc_type = false;
            }
            Node::TypeParam(start, end, name, default) => {
                self.open("TypeParameter", *start);
                self.leaf("Identifier", name.0, name.1);
                if let Some((from, events)) = default {
                    let type_end = match events.last() {
                        Some(TypeEvent::Close(end) | TypeEvent::Leaf(_, _, end)) => *end,
                        _ => *end,
                    };
                    self.typed.push((*from, type_end));
                    self.gap(*from);
                    self.in_jsdoc_name = false;
                    self.in_jsdoc_type = true;
                    self.type_events(events);
                    self.in_jsdoc_type = false;
                    self.in_jsdoc_name = true;
                }
                self.close(*end);
            }
            Node::Heritage((full, start), end, names, args) => {
                self.typed.push((*full, *end));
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
                self.in_jsdoc_type = true;
                self.type_events(args);
                self.close(*end);
                self.in_jsdoc_type = false;
            }
            Node::Namespace(name, body, end) => {
                self.open("ModuleDeclaration", name.0);
                self.leaf("Identifier", name.0, name.1);
                if let Some(body) = body {
                    self.ordinary(body);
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

    /// The nodes of a type, as TypeScript's parser made them.
    fn type_events(&mut self, events: &[TypeEvent]) {
        for event in events {
            match *event {
                TypeEvent::Open(kind, start) => self.open(kind, start),
                TypeEvent::Leaf(kind, start, end) => {
                    self.leaf(kind, start, end);
                    if kind == "JSDocNamepathType" {
                        // A line break is the path's own, and no trivia of the token after it.
                        self.full_starts.push((end, end));
                    }
                }
                TypeEvent::Close(end) => self.close(end),
            }
        }
    }
}
