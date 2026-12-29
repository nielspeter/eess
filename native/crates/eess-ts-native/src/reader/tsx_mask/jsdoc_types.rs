//! The types of a JSDoc comment as TypeScript's parser makes them (`parseJSDocType`): the parse of
//! [`super::types`] with its nodes written down, for a walk of the comment (bug 1140). JSDoc's own forms
//! (`?T`, `T=`, `...T`, `*`, `function(T): U`, `x is T`) stand wherever TypeScript takes them, and a
//! type TypeScript reads with an error is what its recovery makes of it: `{Mark~options}` is the type
//! `Mark`, and the scanner stands at the `~`.
use super::scanner::*;
use super::{JSDOC_COMMENT, OrdinaryToken, Parser, UNFOLLOWED};

/// A step of a type's walk, in its order: a node opened at its first token, a token or a name read,
/// a node closed. A list is a node of its own (`SyntaxList`); the tokens between nodes are not
/// written down.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TypeEvent {
    Open(&'static str, u32),
    Leaf(&'static str, u32, u32),
    Close(u32),
}

/// What is written down of a parse.
#[derive(Default)]
pub(super) struct Nodes {
    pub(super) events: Vec<TypeEvent>,
    /// Something was read whose nodes are not written down: why.
    pub(super) unread: Option<&'static str>,
}

/// Where a node begins: its place among the events, and its first token's start.
#[derive(Clone, Copy)]
pub(super) struct Mark {
    at: usize,
    start: u32,
}

/// A type read: its walk, where the token after it begins with its trivia (the type's end), and
/// that token, read but not taken.
pub(crate) struct JsDocType {
    pub(crate) events: Vec<TypeEvent>,
    pub(crate) end: u32,
    pub(crate) next: OrdinaryToken,
}

/// The type at `at` of `text`, which ends where its comment does.
pub(crate) fn jsdoc_type(text: &str, at: u32) -> Result<JsDocType, String> {
    read(text, at, Parser::parse_jsdoc_type)
}

/// A type without its braces (`@type String`): its first token is the JSDoc scanner's, from `start`
/// to `end` of `text`, and the ordinary scanner's follow it.
pub(crate) fn jsdoc_type_unbraced(text: &str, start: u32, end: u32) -> Result<JsDocType, String> {
    let (start, end) = (start as usize, end as usize);
    let mut parser = Parser::new(text);
    let token = jsdoc_token(text.get(start..end).unwrap_or_default());
    parser.scanner.stand_at(token, start, end);
    parser.token = token;
    read_on(parser, Parser::parse_jsdoc_type)
}

/// Whether `word` is one a declaration can have before its name (`isModifierKind`).
pub(crate) fn modifier(word: &str) -> bool {
    super::modifier_kind(jsdoc_token(word))
}

/// `scanJsDocToken`'s token of `text`: a name with its hyphens, or one character. What it has no
/// token for (a quote, a digit) begins no type.
fn jsdoc_token(text: &str) -> Kind {
    let ordinary = Scanner::new(text).scan();
    match text {
        "" => EOF,
        "*" | "@" | "[" | "]" | "(" | ")" | "<" | ">" | "=" | "," | "." | "}" => ordinary,
        _ if !identifier_or_keyword(ordinary) || text.starts_with('#') => UNKNOWN,
        _ if text.contains('-') => IDENTIFIER,
        _ => ordinary,
    }
}

/// `<T, U>` at `at` of `text` (`tryParseTypeArguments` of a class a JSDoc tag names). Its `<` is the
/// JSDoc scanner's, one character whatever follows (`Foo<<T>(a: T) => B>`).
pub(crate) fn jsdoc_type_arguments(text: &str, at: u32) -> Result<JsDocType, String> {
    let mut parser = Parser::new(text);
    parser
        .scanner
        .stand_at(LESS_THAN, at as usize, at as usize + 1);
    parser.token = LESS_THAN;
    read_on(parser, |p| {
        p.scanner.skip_asterisks += 1;
        p.try_parse_type_arguments();
        p.scanner.skip_asterisks -= 1;
    })
}

/// The default of a parameter's name, an expression (`[depth=1]`), at `at` of `text`: where it ends,
/// with no nodes. What a `<` begins depends on the file's language, which is not known here.
pub(crate) fn jsdoc_default(text: &str, at: u32) -> Result<JsDocType, String> {
    let read = |jsx: bool| {
        let mut parser = Parser::new(text);
        parser.scanner.jsx = jsx;
        parser.parsing_context = JSDOC_COMMENT;
        parser.scanner.reset(at as usize);
        parser.next_token();
        parser.parse_expression();
        stand(&parser, Vec::new())
    };
    let (jsx, plain) = (read(true)?, read(false)?);
    if (jsx.end, jsx.next.start, jsx.next.end) != (plain.end, plain.next.start, plain.next.end) {
        return Err("a JSDoc parameter whose default reads otherwise as JSX".to_string());
    }
    Ok(plain)
}

fn read<'t>(text: &'t str, at: u32, parse: fn(&mut Parser<'t>)) -> Result<JsDocType, String> {
    let mut parser = Parser::new(text);
    parser.scanner.reset(at as usize);
    parser.next_token();
    read_on(parser, parse)
}

/// What `parse` reads from the token `parser` stands at.
fn read_on<'t>(mut parser: Parser<'t>, parse: fn(&mut Parser<'t>)) -> Result<JsDocType, String> {
    parser.nodes = Some(Nodes::default());
    parser.parsing_context = JSDOC_COMMENT;
    parse(&mut parser);
    let nodes = parser.nodes.take().unwrap_or_default();
    if parser.scanner.skipped_comment {
        return Err("a JSDoc type with a comment in it".to_string());
    }
    if let Some(what) = nodes.unread {
        return Err(format!("a JSDoc type with {what} in it"));
    }
    stand(&parser, nodes.events)
}

/// Where `parser` stands, having written down `events`.
fn stand(parser: &Parser<'_>, events: Vec<TypeEvent>) -> Result<JsDocType, String> {
    if parser.too_deep {
        return Err(UNFOLLOWED.to_string());
    }
    Ok(JsDocType {
        events,
        end: offset(parser.scanner.full_start()),
        next: OrdinaryToken {
            start: offset(parser.scanner.start()),
            end: offset(parser.scanner.end()),
            name: identifier_or_keyword(parser.token) && !parser.at(PRIVATE_IDENTIFIER),
            private: parser.at(PRIVATE_IDENTIFIER),
            newline_before: parser.scanner.preceding_line_break(),
        },
    })
}

fn offset(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

impl Parser<'_> {
    pub(super) fn mark(&self) -> Mark {
        Mark {
            at: self.nodes.as_ref().map_or(0, |n| n.events.len()),
            start: offset(self.scanner.start()),
        }
    }

    /// `finishNode`: the node `kind` that began at `mark`, ending where the last token did.
    pub(super) fn node(&mut self, kind: &'static str, mark: Mark) {
        let end = offset(self.scanner.full_start());
        if let Some(nodes) = &mut self.nodes {
            let start = mark.start.min(end);
            nodes.events.insert(mark.at, TypeEvent::Open(kind, start));
            nodes.events.push(TypeEvent::Close(end));
        }
    }

    /// The list that began at `mark`: where it holds nothing, of no width where it began.
    pub(super) fn node_list(&mut self, mark: Mark, began: usize) {
        let empty = self
            .nodes
            .as_ref()
            .is_some_and(|n| n.events.len() == mark.at);
        if empty {
            let at = offset(began);
            if let Some(nodes) = &mut self.nodes {
                let list = [TypeEvent::Open("SyntaxList", at), TypeEvent::Close(at)];
                nodes.events.extend(list);
            }
        } else {
            self.node("SyntaxList", mark);
        }
    }

    /// The current token, not yet taken, as a node of the walk. A string or a template that nothing
    /// closes runs on to the comment's end, and is refused.
    pub(super) fn token_node(&mut self, kind: &'static str) {
        if self.scanner.unterminated() {
            self.unread("an unclosed literal");
        }
        let (start, end) = (offset(self.scanner.start()), offset(self.scanner.end()));
        if let Some(nodes) = &mut self.nodes {
            nodes.events.push(TypeEvent::Leaf(kind, start, end));
        }
    }

    /// The current token, a keyword, as a node of the walk.
    pub(super) fn keyword_node(&mut self) {
        if self.nodes.is_some()
            && let Some(kind) = crate::ts_kinds::keyword(self.scanner.token_text())
        {
            self.token_node(kind);
        }
    }

    /// A name TypeScript finds missing: of no width, before the current token's trivia.
    pub(super) fn missing_node(&mut self) {
        let at = offset(self.scanner.full_start());
        if let Some(nodes) = &mut self.nodes {
            nodes.events.push(TypeEvent::Leaf("Identifier", at, at));
        }
    }

    /// An array pattern's hole (`OmittedExpression`): of no width, where its comma's trivia starts.
    pub(super) fn hole_node(&mut self) {
        let at = offset(self.scanner.full_start());
        if let Some(nodes) = &mut self.nodes {
            let hole = [
                TypeEvent::Open("OmittedExpression", at),
                TypeEvent::Close(at),
            ];
            nodes.events.extend(hole);
        }
    }

    /// `[Symbol.iterator]`: a name, or names with dots, up to the `]`, written down as the expression
    /// it is; `false`, and nothing read, where the brackets hold anything else.
    pub(super) fn parse_dotted_name_node(&mut self) -> bool {
        self.nodes.is_some()
            && self.try_parse_bool(|p| {
                let mark = p.mark();
                if !p.is_identifier() {
                    return false;
                }
                p.parse_identifier();
                while p.parse_optional(DOT) {
                    if !identifier_or_keyword(p.token) {
                        return false;
                    }
                    p.parse_identifier_name();
                    p.node("PropertyAccessExpression", mark);
                }
                p.at(CLOSE_BRACKET)
            })
    }

    /// What is read now is not written down.
    pub(super) fn unread(&mut self, what: &'static str) {
        if let Some(nodes) = &mut self.nodes {
            nodes.unread.get_or_insert(what);
        }
    }

    /// `T?` in a tuple is an `OptionalType` where it would be JSDoc's nullable type elsewhere
    /// (`parseTupleElementType`).
    pub(super) fn optional_element(&mut self, mark: Mark) {
        let Some(nodes) = &mut self.nodes else {
            return;
        };
        let start_of = |event: Option<&TypeEvent>| match event {
            Some(TypeEvent::Open(_, start) | TypeEvent::Leaf(_, start, _)) => Some(*start),
            _ => None,
        };
        let own = start_of(nodes.events.get(mark.at));
        if own == start_of(nodes.events.get(mark.at + 1))
            && let Some(TypeEvent::Open(kind @ "JSDocNullableType", _)) =
                nodes.events.get_mut(mark.at)
        {
            *kind = "OptionalType";
        }
    }

    /// `parseJSDocType`.
    pub(super) fn parse_jsdoc_type(&mut self) {
        let mark = self.mark();
        if self.at(MODULE) {
            self.parse_module_path();
            // Its words are no children of it.
            let end = offset(self.scanner.full_start());
            if let Some(nodes) = &mut self.nodes {
                let path = TypeEvent::Leaf("JSDocNamepathType", mark.start, end);
                nodes.events.push(path);
            }
            return;
        }
        self.scanner.skip_asterisks += 1;
        let variadic = self.parse_optional(DOT_DOT_DOT);
        self.parse_type_or_type_predicate();
        self.scanner.skip_asterisks -= 1;
        if variadic {
            self.node("JSDocVariadicType", mark);
        }
        if self.parse_optional(EQUALS) {
            self.node("JSDocOptionalType", mark);
        }
    }

    /// `module:name/path`: the word and all after it, up to a `}`, a `,`, a space or the end, read by
    /// TypeScript's JSDoc scanner, for which a line break is no space.
    fn parse_module_path(&mut self) {
        self.next_token();
        if matches!(self.token, CLOSE_BRACE | COMMA | EOF) {
            return;
        }
        let text = self.scanner.text();
        let next = |at: usize| text.get(at..).and_then(|rest| rest.chars().next());
        let mut at = self.scanner.end();
        while let Some(c) = next(at).filter(|c| !matches!(c, '}' | ',') && !jsdoc_space(*c)) {
            at += c.len_utf8();
        }
        let mut end = at;
        while let Some(c) = next(end).filter(|c| jsdoc_space(*c)) {
            end += c.len_utf8();
        }
        let token = match next(at) {
            None => EOF,
            Some('}') => CLOSE_BRACE,
            Some(',') => COMMA,
            Some(_) => UNKNOWN,
        };
        if matches!(token, CLOSE_BRACE | COMMA) {
            end = at + 1;
        }
        self.scanner.stand_at(token, at, end);
        self.token = token;
    }
}

/// White space the JSDoc scanner makes one token of: none of it a line break.
fn jsdoc_space(c: char) -> bool {
    white_space(c) && !line_break(c)
}
