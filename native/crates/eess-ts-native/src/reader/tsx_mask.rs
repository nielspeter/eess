//! The literals eess-ts blanks before it reads a file's `eess-exclude` directives: every `StringLiteral`,
//! `NoSubstitutionTemplateLiteral`, `TemplateHead`, `TemplateMiddle`, `TemplateTail`,
//! `RegularExpressionLiteral` and `JsxText` node of TypeScript's parse of the file, from its
//! `getStart()` to its end. What stands in the holes of a template is code (bug 1176). A `.ts`, `.mts` or
//! `.cts` file is parsed as TypeScript, without JSX; a `.tsx` or JavaScript file with JSX, as
//! TypeScript reads each (finding 6096: stock 8595143 parses every file as TSX, eess bug 0668, so
//! a generic arrow or a type assertion in a `.ts` file opens JSX text that swallows its waivers).
//!
//! Where oxc's parse of the text has no error, its literals are those. Where it has one (any
//! syntax error of the file's own, finding 5883), TypeScript recovers, and what it reads as a
//! literal is what its parser makes of the tokens: this module mirrors that parser
//! (`compiler/parser.ts` of TypeScript 5.9: its scanner in [`scanner`], its list recovery,
//! speculation and rescans, both language variants), keeping of each node only what a later
//! decision of the parser asks of it. A token the parser's recovery skips is no node, but
//! ts-morph's `getChildren()`, which `getDescendantsOfKind` walks, scans it again between a node's
//! children: a skipped string or template is a literal there.
#![expect(
    clippy::disallowed_types,
    reason = "it masks a text for its waivers, and asks `fatal_error` first: what the parser gives up on is read by the mirror here"
)]
use oxc_allocator::Allocator;
use oxc_parser::Parser as OxcParser;
use oxc_span::SourceType;

use super::Literals;

mod expressions;
mod jsdoc_types;
mod jsx;
mod scanner;
mod statements;
mod types;

use scanner::{Kind, Scanner, State};

pub(crate) use jsdoc_types::{
    JsDocType, TypeEvent, jsdoc_default, jsdoc_type, jsdoc_type_arguments, jsdoc_type_unbraced,
    modifier,
};

/// Why a file's waivers are not read as eess-ts reads them: a text nested deeper than this
/// mirror of TypeScript's parser follows.
pub(super) const UNFOLLOWED: &str = "eess-ts reads its eess-exclude directives behind a parse of it, which nests deeper there than this engine's mirror of TypeScript's parser follows (finding 5883)";

/// The spans of the literals of TypeScript's parse of `source`, with JSX (`jsx`: a `.tsx` or
/// JavaScript file) or without (a `.ts`, `.mts` or `.cts` file), as `maskTsLiterals` blanks them.
pub(super) fn literals_of(source: &str, jsx: bool) -> Result<Vec<(u32, u32)>, String> {
    {
        let allocator = Allocator::default();
        let kind = if jsx {
            SourceType::tsx()
        } else {
            SourceType::ts()
        };
        let parsed = OxcParser::new(&allocator, source, kind).parse();
        if !parsed.fatal_error && parsed.diagnostics.is_empty() {
            return Ok(Literals::of(&parsed.program));
        }
    }
    recovered_literals(source, jsx)
}

/// Where the string (or, `regex`, the `/` rescanned as a regular expression) at `start` of `text`
/// ends as TypeScript's scanner reads it, and whether it is unterminated (a string at a line break,
/// a regular expression before what cannot be in it).
pub(super) fn literal_end(text: &str, start: usize, regex: bool) -> (usize, bool) {
    let mut scanner = Scanner::new(text);
    scanner.reset(start);
    scanner.scan();
    if regex {
        scanner.rescan_slash();
    }
    (scanner.end(), scanner.unterminated())
}

/// Where the name (escapes in it read) at `start` of `text` ends as TypeScript's scanner reads it;
/// `None` where no name starts there.
pub(super) fn name_end(text: &str, start: usize) -> Option<usize> {
    let mut scanner = Scanner::new(text);
    scanner.reset(start);
    let kind = scanner.scan();
    (scanner::identifier_or_keyword(kind) && scanner.start() == start).then(|| scanner.end())
}

/// Whether TypeScript's parser takes `word` for no identifier wherever it stands
/// (`isReservedWord`: the keywords from `break` to `with`).
pub(crate) fn reserved_word(word: &str) -> bool {
    let mut scanner = Scanner::new(word);
    (scanner::BREAK..=scanner::WITH).contains(&scanner.scan()) && scanner.end() == word.len()
}

/// A token of TypeScript's ordinary scanner, by where it stands.
pub(crate) struct OrdinaryToken {
    pub(crate) start: u32,
    pub(crate) end: u32,
    /// An identifier or a keyword.
    pub(crate) name: bool,
    /// `#name`.
    pub(crate) private: bool,
    pub(crate) newline_before: bool,
}

/// The token TypeScript's ordinary scanner reads at `at` of `text`, past spaces, line breaks and
/// comments; at the end of `text`, one with no width.
pub(crate) fn ordinary_token(text: &str, at: u32) -> OrdinaryToken {
    let mut scanner = Scanner::new(text);
    scanner.reset(at as usize);
    let kind = scanner.scan();
    let private = kind == scanner::PRIVATE_IDENTIFIER;
    OrdinaryToken {
        start: scanner.start() as u32,
        end: scanner.end() as u32,
        name: scanner::identifier_or_keyword(kind) && !private,
        private,
        newline_before: scanner.preceding_line_break(),
    }
}

/// The literals of TypeScript's parse of `source` (with JSX or without), read by this module's
/// mirror of it.
fn recovered_literals(source: &str, jsx: bool) -> Result<Vec<(u32, u32)>, String> {
    // TypeScript's parser recurses as deep as the text nests (stock's mask throws past about 780
    // parentheses, 1,170 brackets or 2,090 blocks): the mirror runs on a stack that holds
    // [`MAX_DEPTH`] levels.
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, || parse_literals(source, jsx))
            .map_err(|e| format!("{UNFOLLOWED}: {e}"))?
            .join()
            .map_err(|_| UNFOLLOWED.to_string())?
    })
}

/// The stack [`recovered_literals`] parses on: reserved, and touched only as deep as a text nests.
const STACK: usize = 1 << 30;

fn parse_literals(source: &str, jsx: bool) -> Result<Vec<(u32, u32)>, String> {
    let mut parser = Parser::new(source);
    parser.scanner.jsx = jsx;
    parser.next_token();
    parser.parse_list(Context::SourceElements, Parser::parse_statement);
    if parser.too_deep {
        return Err(UNFOLLOWED.to_string());
    }
    Ok(parser.spans)
}

/// `ParsingContext.JSDocComment`'s bit: a comment is a list any token goes on in
/// (`isListElement`), so what is parsed in one passes over none.
const JSDOC_COMMENT: u32 = 1 << 25;

/// `ParsingContext`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Context {
    SourceElements = 0,
    BlockStatements = 1,
    SwitchClauses = 2,
    SwitchClauseStatements = 3,
    TypeMembers = 4,
    ClassMembers = 5,
    EnumMembers = 6,
    HeritageClauseElement = 7,
    VariableDeclarations = 8,
    ObjectBindingElements = 9,
    ArrayBindingElements = 10,
    ArgumentExpressions = 11,
    ObjectLiteralMembers = 12,
    JsxAttributes = 13,
    JsxChildren = 14,
    ArrayLiteralMembers = 15,
    Parameters = 16,
    JsDocParameters = 17,
    TypeParameters = 19,
    TypeArguments = 20,
    TupleElementTypes = 21,
    HeritageClauses = 22,
    ImportOrExportSpecifiers = 23,
    ImportAttributes = 24,
}

const CONTEXTS: [Context; 24] = [
    Context::SourceElements,
    Context::BlockStatements,
    Context::SwitchClauses,
    Context::SwitchClauseStatements,
    Context::TypeMembers,
    Context::ClassMembers,
    Context::EnumMembers,
    Context::HeritageClauseElement,
    Context::VariableDeclarations,
    Context::ObjectBindingElements,
    Context::ArrayBindingElements,
    Context::ArgumentExpressions,
    Context::ObjectLiteralMembers,
    Context::JsxAttributes,
    Context::JsxChildren,
    Context::ArrayLiteralMembers,
    Context::Parameters,
    Context::JsDocParameters,
    Context::TypeParameters,
    Context::TypeArguments,
    Context::TupleElementTypes,
    Context::HeritageClauses,
    Context::ImportOrExportSpecifiers,
    Context::ImportAttributes,
];

impl Context {
    fn bit(self) -> u32 {
        1 << (self as u32)
    }
}

/// `NodeFlags` the parser's context sets.
const DISALLOW_IN: u32 = 8192;
const YIELD_CONTEXT: u32 = 16384;
const DECORATOR_CONTEXT: u32 = 32768;
const AWAIT_CONTEXT: u32 = 65536;
const DISALLOW_CONDITIONAL_TYPES: u32 = 131_072;

/// What the parser later asks of an expression node: whether it is an `Identifier`, an
/// `ExpressionWithTypeArguments`, another left-hand-side expression (`isLeftHandSideExpression`),
/// or none of them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Expr {
    Identifier,
    WithTypeArguments,
    LeftHandSide,
    Other,
}

impl Expr {
    fn left_hand_side(self) -> bool {
        self != Expr::Other
    }
}

/// What the parser later asks of a type node: `typeHasArrowFunctionBlockingParseError`, and
/// whether it is a `JSDocFunctionType` under its parentheses.
#[derive(Clone, Copy, Default, Debug)]
struct Type {
    blocking: bool,
    jsdoc_function: bool,
}

/// The modifiers `parseModifiers` read, as the parser later asks of them.
#[derive(Clone, Copy, Default, Debug)]
struct Modifiers {
    any: bool,
    is_async: bool,
    declare: bool,
    export: bool,
    default: bool,
}

/// How deep the parse may nest before this mirror stops (a stack of Rust frames per level).
const MAX_DEPTH: usize = 10_000;

struct Parser<'t> {
    scanner: Scanner<'t>,
    token: Kind,
    context_flags: u32,
    parsing_context: u32,
    /// The starts of the parse's diagnostics (`parseErrorAtPosition` keeps one per start in a row).
    diagnostics: Vec<usize>,
    /// The literal nodes made so far.
    spans: Vec<(u32, u32)>,
    /// `notParenthesizedArrow`: where a parenthesised arrow was tried and failed.
    not_parenthesized_arrow: std::collections::HashSet<usize>,
    depth: usize,
    too_deep: bool,
    /// A `.json` file's parse (`parseJsonText`: no JSX, a JavaScript file's context): the edits
    /// that make its text one oxc reads as TypeScript reads it ([`json_read`]).
    json: Option<JsonEdits>,
    /// A JSDoc type's parse: the nodes it makes ([`jsdoc_types`]).
    nodes: Option<jsdoc_types::Nodes>,
}

/// What a speculation restores.
#[derive(Clone, Copy)]
struct Saved {
    scanner: State,
    token: Kind,
    diagnostics: usize,
    spans: usize,
    edits: (usize, usize, bool),
    nodes: (usize, Option<&'static str>),
}

/// The edits of a `.json` value's text: what TypeScript finds missing written where its node
/// stands, what it skips blanked; `unfollowed` where no edit makes oxc read it so.
#[derive(Default)]
struct JsonEdits {
    inserts: Vec<(usize, String)>,
    blanks: Vec<(usize, usize)>,
    unfollowed: bool,
}

/// A list a `.json` value is read in (`ParsingContext`).
#[derive(Clone, Copy)]
pub(super) enum JsonList {
    Object,
    Array,
    Arguments,
}

/// What [`json_read`] read: where it ends, and the edits.
pub(super) struct JsonRead {
    pub end: usize,
    pub inserts: Vec<(usize, String)>,
    pub blanks: Vec<(usize, usize)>,
}

/// TypeScript's `parseJsonText` of the value (or, `member`, the object's member) at `at` of
/// `text`, in `lists` (outermost first): where it ends, and the edits that make oxc read it as
/// TypeScript does (finding 5884). `None` where none do.
pub(super) fn json_read(
    text: &str,
    at: usize,
    lists: &[JsonList],
    member: bool,
) -> Option<JsonRead> {
    let mut parser = Parser::new(text);
    parser.scanner.jsx = false;
    parser.json = Some(JsonEdits::default());
    parser.scanner.reset(at);
    parser.next_token();
    for list in lists {
        parser.parsing_context |= match list {
            JsonList::Object => Context::ObjectLiteralMembers,
            JsonList::Array => Context::ArrayLiteralMembers,
            JsonList::Arguments => Context::ArgumentExpressions,
        }
        .bit();
    }
    if member {
        parser.parse_object_literal_element();
    } else {
        parser.parse_assignment(true);
    }
    let end = parser.scanner.full_start();
    let edits = parser.json.take()?;
    if edits.unfollowed || parser.too_deep || end <= at {
        return None;
    }
    Some(JsonRead {
        end,
        inserts: edits.inserts,
        blanks: edits.blanks,
    })
}

fn span(from: usize, to: usize) -> (u32, u32) {
    (
        u32::try_from(from).unwrap_or(u32::MAX),
        u32::try_from(to).unwrap_or(u32::MAX),
    )
}

impl<'t> Parser<'t> {
    fn new(text: &'t str) -> Self {
        Parser {
            scanner: Scanner::new(text),
            token: scanner::UNKNOWN,
            context_flags: 0,
            parsing_context: 0,
            diagnostics: Vec::new(),
            spans: Vec::new(),
            not_parenthesized_arrow: std::collections::HashSet::new(),
            depth: 0,
            too_deep: false,
            json: None,
            nodes: None,
        }
    }

    fn at(&self, kind: Kind) -> bool {
        self.token == kind
    }

    /// `nextToken`; past [`MAX_DEPTH`] the end of the file, so every loop ends.
    fn next_token(&mut self) -> Kind {
        self.token = if self.too_deep {
            self.scanner.reset(self.scanner.text().len());
            self.scanner.scan()
        } else {
            self.scanner.scan()
        };
        self.take_scan_errors();
        self.token
    }

    fn take_scan_errors(&mut self) {
        for at in std::mem::take(&mut self.scanner.errors) {
            self.error_at(at);
        }
    }

    /// `parseErrorAtPosition`: one diagnostic per start in a row.
    fn error_at(&mut self, start: usize) {
        if self.diagnostics.last() != Some(&start) {
            self.diagnostics.push(start);
        }
    }

    /// `parseErrorAtCurrentToken`.
    fn error(&mut self) {
        self.error_at(self.scanner.start());
    }

    /// Enters one level of nesting; `false` (and the rest of the text read as its end) past
    /// [`MAX_DEPTH`].
    fn enter(&mut self) -> bool {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.too_deep = true;
            self.token = scanner::EOF;
        }
        !self.too_deep
    }

    fn leave(&mut self) {
        self.depth -= 1;
    }

    fn save(&self) -> Saved {
        Saved {
            scanner: self.scanner.state(),
            token: self.token,
            diagnostics: self.diagnostics.len(),
            spans: self.spans.len(),
            edits: self.json.as_ref().map_or((0, 0, false), |e| {
                (e.inserts.len(), e.blanks.len(), e.unfollowed)
            }),
            nodes: self
                .nodes
                .as_ref()
                .map_or((0, None), |n| (n.events.len(), n.unread)),
        }
    }

    fn restore(&mut self, saved: Saved) {
        self.scanner.restore(saved.scanner);
        self.token = saved.token;
        self.diagnostics.truncate(saved.diagnostics);
        self.spans.truncate(saved.spans);
        if let Some(edits) = &mut self.json {
            edits.inserts.truncate(saved.edits.0);
            edits.blanks.truncate(saved.edits.1);
            edits.unfollowed = saved.edits.2;
        }
        if let Some(nodes) = &mut self.nodes {
            nodes.events.truncate(saved.nodes.0);
            nodes.unread = saved.nodes.1;
        }
    }

    /// In a `.json` file's parse, `text` written where the current token's full start is: what
    /// TypeScript finds missing there.
    fn write(&mut self, text: &str) {
        let at = self.scanner.full_start();
        if let Some(edits) = &mut self.json {
            edits.inserts.push((at, text.to_string()));
        }
    }

    /// A name TypeScript finds missing here (`createMissingNode(Identifier)`).
    fn missing_name(&mut self) {
        self.write(" _ ");
    }

    /// In a `.json` file's parse, a recovery no edit makes oxc read as TypeScript does.
    fn unfollowed(&mut self) {
        if let Some(edits) = &mut self.json {
            edits.unfollowed = true;
        }
    }

    /// `lookAhead`: what `f` finds, everything it read undone.
    fn look_ahead<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let saved = self.save();
        let flags = self.context_flags;
        let result = f(self);
        self.context_flags = flags;
        self.restore(saved);
        result
    }

    /// `tryParse`: what `f` parses, undone where it gives `None`.
    fn try_parse<T>(&mut self, f: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let saved = self.save();
        let flags = self.context_flags;
        let result = f(self);
        if result.is_none() {
            self.context_flags = flags;
            self.restore(saved);
        }
        result
    }

    /// [`Parser::try_parse`] of a test.
    fn try_parse_bool(&mut self, f: impl FnOnce(&mut Self) -> bool) -> bool {
        self.try_parse(|p| f(p).then_some(())).is_some()
    }

    fn in_context(&self, flag: u32) -> bool {
        self.context_flags & flag != 0
    }

    fn set_context(&mut self, flag: u32, on: bool) {
        if on {
            self.context_flags |= flag;
        } else {
            self.context_flags &= !flag;
        }
    }

    /// `doInsideOfContext` / `doOutsideOfContext`: `f` with `flags` set `on`, then as they were.
    fn with_context<T>(&mut self, flags: u32, on: bool, f: impl FnOnce(&mut Self) -> T) -> T {
        let saved = self.context_flags & flags;
        self.set_context(flags, on);
        let result = f(self);
        self.context_flags = (self.context_flags & !flags) | saved;
        result
    }

    fn parse_expected(&mut self, kind: Kind) -> bool {
        if self.at(kind) {
            self.next_token();
            return true;
        }
        self.error();
        if self.json.is_some() {
            match scanner::kind_text(kind) {
                Some(text) => self.write(&text),
                None => self.unfollowed(),
            }
        }
        false
    }

    fn parse_optional(&mut self, kind: Kind) -> bool {
        if self.at(kind) {
            self.next_token();
            return true;
        }
        false
    }

    /// `canParseSemicolon`.
    fn can_parse_semicolon(&self) -> bool {
        matches!(
            self.token,
            scanner::SEMICOLON | scanner::CLOSE_BRACE | scanner::EOF
        ) || self.scanner.preceding_line_break()
    }

    fn try_parse_semicolon(&mut self) -> bool {
        if !self.can_parse_semicolon() {
            return false;
        }
        self.parse_optional(scanner::SEMICOLON);
        true
    }

    fn parse_semicolon(&mut self) {
        if !self.try_parse_semicolon() {
            self.parse_expected(scanner::SEMICOLON);
        }
    }

    /// `parseLiteralLikeNode` (and `parseTokenNode`): the token read as a node, a literal masked.
    fn parse_literal(&mut self) {
        if matches!(
            self.token,
            scanner::STRING | scanner::NO_SUBSTITUTION_TEMPLATE | scanner::REGEX
        ) {
            self.literal();
        }
        self.close_unterminated();
        match self.token {
            scanner::STRING => self.token_node("StringLiteral"),
            scanner::NO_SUBSTITUTION_TEMPLATE => self.token_node("NoSubstitutionTemplateLiteral"),
            scanner::NUMERIC => self.token_node("NumericLiteral"),
            scanner::BIGINT => self.token_node("BigIntLiteral"),
            _ => self.keyword_node(),
        }
        self.next_token();
    }

    /// In a `.json` file's parse, the current literal closed where TypeScript's scanner ends it
    /// unterminated, for oxc to read it as one.
    fn close_unterminated(&mut self) {
        if self.json.is_none() || !self.scanner.unterminated() {
            return;
        }
        let (start, end) = (self.scanner.start(), self.scanner.end());
        let close = match self.token {
            scanner::STRING => self.scanner.text()[start..].chars().next(),
            scanner::REGEX => Some('/'),
            scanner::NO_SUBSTITUTION_TEMPLATE | scanner::TEMPLATE_TAIL => Some('`'),
            _ => None,
        };
        if let (Some(close), Some(edits)) = (close, &mut self.json) {
            edits.inserts.push((end, close.to_string()));
        }
    }

    /// `isIdentifier`.
    fn is_identifier(&self) -> bool {
        match self.token {
            scanner::IDENTIFIER => true,
            scanner::YIELD if self.in_context(YIELD_CONTEXT) => false,
            scanner::AWAIT if self.in_context(AWAIT_CONTEXT) => false,
            token => token > scanner::LAST_RESERVED_WORD,
        }
    }

    /// `isBindingIdentifier`.
    fn is_binding_identifier(&self) -> bool {
        self.token == scanner::IDENTIFIER || self.token > scanner::LAST_RESERVED_WORD
    }

    /// `createIdentifier(isIdentifier)`: the name read, or a missing one (nothing read). `false`
    /// where it is missing.
    fn create_identifier(&mut self, is_identifier: bool) -> bool {
        if is_identifier || self.at(scanner::PRIVATE_IDENTIFIER) {
            if !is_identifier {
                self.error();
            }
            self.token_node("Identifier");
            self.next_token();
            return true;
        }
        if self.at(scanner::UNKNOWN) && self.unknown_is_identifier() {
            self.next_token();
            return true;
        }
        if self.at(scanner::EOF) {
            self.error_at(self.scanner.full_start());
        } else {
            self.error();
        }
        self.missing_name();
        self.missing_node();
        false
    }

    /// `reScanInvalidIdentifier`: an unknown token that scans as a name from its full start. This
    /// scanner reads a name wherever TypeScript's reads one, so never.
    fn unknown_is_identifier(&self) -> bool {
        false
    }

    fn parse_identifier(&mut self) -> bool {
        let is = self.is_identifier();
        self.create_identifier(is)
    }

    fn parse_binding_identifier(&mut self) -> bool {
        let is = self.is_binding_identifier();
        self.create_identifier(is)
    }

    fn parse_identifier_name(&mut self) -> bool {
        let is = scanner::identifier_or_keyword(self.token);
        self.create_identifier(is)
    }

    /// `isLiteralPropertyName`.
    fn is_literal_property_name(&self) -> bool {
        scanner::identifier_or_keyword(self.token)
            || matches!(
                self.token,
                scanner::STRING | scanner::NUMERIC | scanner::BIGINT
            )
    }

    /// `parsePropertyNameWorker(true)`.
    fn parse_property_name(&mut self) {
        match self.token {
            scanner::STRING | scanner::NUMERIC | scanner::BIGINT => self.parse_literal(),
            scanner::OPEN_BRACKET => {
                let mark = self.mark();
                self.next_token();
                if !self.parse_dotted_name_node() {
                    self.with_context(DISALLOW_IN, false, Parser::parse_expression);
                }
                self.parse_expected(scanner::CLOSE_BRACKET);
                self.node("ComputedPropertyName", mark);
            }
            scanner::PRIVATE_IDENTIFIER => {
                self.token_node("PrivateIdentifier");
                self.next_token();
            }
            _ => {
                self.parse_identifier_name();
            }
        }
    }

    /// `parseList`.
    fn parse_list(&mut self, kind: Context, element: fn(&mut Self)) {
        let (mark, began) = (self.mark(), self.scanner.full_start());
        self.parse_list_elements(kind, element);
        self.node_list(mark, began);
    }

    fn parse_list_elements(&mut self, kind: Context, element: fn(&mut Self)) {
        let saved = self.parsing_context;
        self.parsing_context |= kind.bit();
        while !self.is_list_terminator(kind) {
            if self.is_list_element(kind, false) {
                element(self);
                continue;
            }
            if self.abort_list_or_skip() {
                break;
            }
        }
        self.parsing_context = saved;
    }

    /// `parseDelimitedList`: `false` where an element gives up (a speculative parameter).
    fn parse_delimited_list(&mut self, kind: Context, element: fn(&mut Self) -> bool) -> bool {
        self.parse_delimited(kind, element, false)
    }

    fn parse_delimited(
        &mut self,
        kind: Context,
        element: fn(&mut Self) -> bool,
        semicolon_delimits: bool,
    ) -> bool {
        let (mark, began) = (self.mark(), self.scanner.full_start());
        let read = self.parse_delimited_elements(kind, element, semicolon_delimits);
        self.node_list(mark, began);
        read
    }

    fn parse_delimited_elements(
        &mut self,
        kind: Context,
        element: fn(&mut Self) -> bool,
        semicolon_delimits: bool,
    ) -> bool {
        let saved = self.parsing_context;
        self.parsing_context |= kind.bit();
        loop {
            if self.is_list_element(kind, false) {
                let start = self.scanner.full_start();
                if !element(self) {
                    self.parsing_context = saved;
                    return false;
                }
                if self.parse_optional(scanner::COMMA) {
                    continue;
                }
                if self.is_list_terminator(kind) {
                    break;
                }
                self.parse_expected(scanner::COMMA);
                if semicolon_delimits
                    && self.at(scanner::SEMICOLON)
                    && !self.scanner.preceding_line_break()
                {
                    self.next_token();
                }
                if start == self.scanner.full_start() {
                    self.skip_token();
                }
                continue;
            }
            if self.is_list_terminator(kind) || self.abort_list_or_skip() {
                break;
            }
        }
        self.parsing_context = saved;
        true
    }

    /// `parseBracketedList`.
    fn parse_bracketed_list(
        &mut self,
        kind: Context,
        element: fn(&mut Self) -> bool,
        open: Kind,
        close: Kind,
    ) {
        if self.parse_expected(open) {
            self.parse_delimited_list(kind, element);
            self.parse_expected(close);
        } else {
            self.node_list(self.mark(), self.scanner.full_start());
        }
    }

    /// `abortParsingListOrMoveToNextToken`.
    fn abort_list_or_skip(&mut self) -> bool {
        self.error();
        if self.in_some_parsing_context() {
            return true;
        }
        self.skip_token();
        false
    }

    /// The current token is masked: a literal, or a piece of a template's own text.
    fn literal(&mut self) {
        let literal = span(self.scanner.start(), self.scanner.end());
        self.spans.push(literal);
    }

    /// A token the recovery skips: a string or a template without substitutions is still a
    /// literal to ts-morph's walk. (Where it skips a name, that walk throws in stock 8595143; the
    /// directives are read here, finding 6096.)
    fn skip_token(&mut self) {
        self.unread("tokens TypeScript passes over");
        if matches!(
            self.token,
            scanner::STRING | scanner::NO_SUBSTITUTION_TEMPLATE
        ) {
            self.literal();
        }
        let (start, end) = (self.scanner.start(), self.scanner.end());
        if let Some(edits) = &mut self.json {
            edits.blanks.push((start, end));
        }
        self.next_token();
    }

    /// `isInSomeParsingContext`.
    fn in_some_parsing_context(&mut self) -> bool {
        self.parsing_context & JSDOC_COMMENT != 0
            || CONTEXTS.iter().any(|&kind| {
                self.parsing_context & kind.bit() != 0
                    && (self.is_list_element(kind, true) || self.is_list_terminator(kind))
            })
    }

    /// `isListTerminator`.
    fn is_list_terminator(&mut self, kind: Context) -> bool {
        use scanner::*;
        let token = self.token;
        if token == EOF {
            return true;
        }
        match kind {
            Context::BlockStatements
            | Context::SwitchClauses
            | Context::TypeMembers
            | Context::ClassMembers
            | Context::EnumMembers
            | Context::ObjectLiteralMembers
            | Context::ObjectBindingElements
            | Context::ImportOrExportSpecifiers
            | Context::ImportAttributes => token == CLOSE_BRACE,
            Context::SwitchClauseStatements => matches!(token, CLOSE_BRACE | CASE | DEFAULT),
            Context::HeritageClauseElement => matches!(token, OPEN_BRACE | EXTENDS | IMPLEMENTS),
            Context::VariableDeclarations => {
                self.can_parse_semicolon() || matches!(token, IN | OF | ARROW)
            }
            Context::TypeParameters => matches!(
                token,
                GREATER_THAN | OPEN_PAREN | OPEN_BRACE | EXTENDS | IMPLEMENTS
            ),
            Context::ArgumentExpressions => matches!(token, CLOSE_PAREN | SEMICOLON),
            Context::ArrayLiteralMembers
            | Context::TupleElementTypes
            | Context::ArrayBindingElements => token == CLOSE_BRACKET,
            Context::Parameters | Context::JsDocParameters => {
                matches!(token, CLOSE_PAREN | CLOSE_BRACKET)
            }
            Context::TypeArguments => token != COMMA,
            Context::HeritageClauses => matches!(token, OPEN_BRACE | CLOSE_BRACE),
            Context::JsxAttributes => matches!(token, GREATER_THAN | SLASH),
            Context::JsxChildren => {
                token == LESS_THAN && self.look_ahead(|p| p.next_token() == SLASH)
            }
            Context::SourceElements => false,
        }
    }

    /// `isListElement`.
    fn is_list_element(&mut self, kind: Context, in_error_recovery: bool) -> bool {
        use scanner::*;
        let token = self.token;
        match kind {
            Context::SourceElements
            | Context::BlockStatements
            | Context::SwitchClauseStatements => {
                !(token == SEMICOLON && in_error_recovery) && self.is_start_of_statement()
            }
            Context::SwitchClauses => matches!(token, CASE | DEFAULT),
            Context::TypeMembers => self.look_ahead(Parser::is_type_member_start),
            Context::ClassMembers => {
                self.look_ahead(Parser::is_class_member_start)
                    || (token == SEMICOLON && !in_error_recovery)
            }
            Context::EnumMembers => token == OPEN_BRACKET || self.is_literal_property_name(),
            Context::ObjectLiteralMembers => {
                matches!(token, OPEN_BRACKET | ASTERISK | DOT_DOT_DOT | DOT)
                    || self.is_literal_property_name()
            }
            Context::ObjectBindingElements => {
                matches!(token, OPEN_BRACKET | DOT_DOT_DOT) || self.is_literal_property_name()
            }
            Context::ImportAttributes => identifier_or_keyword(token) || token == STRING,
            Context::HeritageClauseElement => self.is_heritage_clause_element(in_error_recovery),
            Context::VariableDeclarations => self.is_binding_identifier_or_pattern(),
            Context::ArrayBindingElements => {
                matches!(token, COMMA | DOT_DOT_DOT) || self.is_binding_identifier_or_pattern()
            }
            Context::TypeParameters => matches!(token, IN | CONST) || self.is_identifier(),
            Context::ArrayLiteralMembers if matches!(token, COMMA | DOT) => true,
            Context::ArrayLiteralMembers | Context::ArgumentExpressions => {
                token == DOT_DOT_DOT || self.is_start_of_expression()
            }
            Context::Parameters => self.is_start_of_parameter(false),
            Context::JsDocParameters => self.is_start_of_parameter(true),
            Context::TypeArguments | Context::TupleElementTypes => {
                token == COMMA || self.is_start_of_type(false)
            }
            Context::HeritageClauses => matches!(token, EXTENDS | IMPLEMENTS),
            Context::ImportOrExportSpecifiers => {
                if token == FROM && self.look_ahead(|p| p.next_token() == STRING) {
                    return false;
                }
                token == STRING || identifier_or_keyword(token)
            }
            Context::JsxAttributes => identifier_or_keyword(token) || token == OPEN_BRACE,
            Context::JsxChildren => true,
        }
    }

    fn is_heritage_clause_element(&mut self, in_error_recovery: bool) -> bool {
        use scanner::*;
        if self.at(OPEN_BRACE) {
            return self.look_ahead(|p| {
                if p.next_token() == CLOSE_BRACE {
                    let next = p.next_token();
                    return matches!(next, COMMA | OPEN_BRACE | EXTENDS | IMPLEMENTS);
                }
                true
            });
        }
        let start = if in_error_recovery {
            self.is_identifier()
        } else {
            self.is_start_of_left_hand_side_expression()
        };
        start && !self.is_heritage_clause_keyword()
    }

    /// `isHeritageClauseExtendsOrImplementsKeyword`.
    fn is_heritage_clause_keyword(&mut self) -> bool {
        if self.at(scanner::IMPLEMENTS) || self.at(scanner::EXTENDS) {
            return self.look_ahead(|p| {
                p.next_token();
                p.is_start_of_expression()
            });
        }
        false
    }

    /// `isBindingIdentifierOrPrivateIdentifierOrPattern`.
    fn is_binding_identifier_or_pattern(&self) -> bool {
        matches!(
            self.token,
            scanner::OPEN_BRACE | scanner::OPEN_BRACKET | scanner::PRIVATE_IDENTIFIER
        ) || self.is_binding_identifier()
    }

    /// The next token, in a lookahead: `nextTokenIsIdentifierOrKeywordOnSameLine`.
    fn next_is_identifier_or_keyword_on_same_line(&mut self) -> bool {
        self.next_token();
        scanner::identifier_or_keyword(self.token) && !self.scanner.preceding_line_break()
    }

    /// `nextTokenIsIdentifier`.
    fn next_is_identifier(&mut self) -> bool {
        self.next_token();
        self.is_identifier()
    }
}

/// `isModifierKind`.
fn modifier_kind(kind: Kind) -> bool {
    use scanner::*;
    matches!(
        kind,
        ABSTRACT
            | ACCESSOR
            | ASYNC
            | CONST
            | DECLARE
            | DEFAULT
            | EXPORT
            | IN
            | PUBLIC
            | PRIVATE
            | PROTECTED
            | READONLY
            | STATIC
            | OUT
            | OVERRIDE
    )
}

/// `isClassMemberModifier`.
fn class_member_modifier(kind: Kind) -> bool {
    use scanner::*;
    matches!(
        kind,
        PUBLIC | PRIVATE | PROTECTED | READONLY | OVERRIDE | STATIC | ACCESSOR
    )
}

/// `getBinaryOperatorPrecedence`, `-1` for no binary operator.
fn binary_precedence(kind: Kind) -> i8 {
    use scanner::*;
    match kind {
        QUESTION_QUESTION | BAR_BAR => 5,
        AMPERSAND_AMPERSAND => 6,
        BAR => 7,
        CARET => 8,
        AMPERSAND => 9,
        EQUALS_EQUALS | EXCLAMATION_EQUALS | EQUALS_EQUALS_EQUALS | EXCLAMATION_EQUALS_EQUALS => 10,
        LESS_THAN | GREATER_THAN | LESS_THAN_EQUALS | GREATER_THAN_EQUALS | INSTANCE_OF | IN
        | AS | SATISFIES => 11,
        LESS_THAN_LESS_THAN
        | GREATER_THAN_GREATER_THAN
        | GREATER_THAN_GREATER_THAN_GREATER_THAN => 12,
        PLUS | MINUS => 13,
        ASTERISK | SLASH | PERCENT => 14,
        ASTERISK_ASTERISK => 15,
        _ => -1,
    }
}

#[cfg(test)]
mod tests;
