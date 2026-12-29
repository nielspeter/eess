//! TypeScript's syntax kinds for a function body, rebuilt from the oxc tree: what ts-morph's
//! `body.getDescendants()` walks, node by node. That walk is TypeScript's `node.getChildren()`
//! (services `createChildren`): a node's JSDoc comments, then its children in `forEachChild`
//! order with every list wrapped in a `SyntaxList`, and the tokens between them scanned from the
//! source; ts-morph adds a comment node for each comment on its own line among a block's
//! statements, an object literal's properties and a case clause's statements.
//!
//! The tokens are not rebuilt one kind at a time: the source between two children is scanned
//! as TypeScript's scanner scans it, so a node needs only its kind, its children and its lists.
//! A gap that holds a word that is not a keyword, a string or a number means a node was missed:
//! the body is declined by that reason, never guessed.

mod file;
mod jsdoc;

pub use file::{Tree, TreeNode, Trivia, file_tree, trivia_spans};

/// Why no tree is built of a file with a syntax error: the one reason that is the file's.
pub(crate) const DOES_NOT_PARSE: &str = "the file does not parse";

use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_span::GetSpan;

use crate::reader::ordinary_token;

/// One node of the walk: its kind (TypeScript's name) and its span in bytes.
pub type Item = (&'static str, u32, u32);

/// The kinds of every body asked for, by its span; `Err` says why a body is not rebuilt.
pub type Bodies = Vec<((u32, u32), Result<Vec<Item>, String>)>;

/// Every function-like body in the file (`spans == None`) or the ones asked for, in source order.
pub fn file_bodies(path: &str, source: &str, spans: Option<&[(u32, u32)]>) -> Bodies {
    let allocator = Allocator::default();
    let source_type = crate::reader::json::source_type(path);
    let parsed = crate::reader::json::parse(&allocator, source, path);
    let comments: Vec<(u32, u32)> = parsed
        .program
        .comments
        .iter()
        .map(|c| (c.span.start, c.span.end))
        .collect();
    let mut finder = Finder {
        source,
        jsx: source_type.is_jsx(),
        comments: &comments,
        spans,
        found: Vec::new(),
    };
    {
        use oxc_ast_visit::Visit;
        let mut visitor = Visitor {
            finder: &mut finder,
        };
        visitor.visit_program(&parsed.program);
    }
    finder.found.sort_by_key(|(span, _)| *span);
    finder.found
}

/// The bodies asked for, and what was rebuilt of each.
struct Finder<'s, 'c> {
    source: &'s str,
    jsx: bool,
    comments: &'c [(u32, u32)],
    spans: Option<&'c [(u32, u32)]>,
    found: Bodies,
}

impl Finder<'_, '_> {
    fn body(&mut self, span: (u32, u32), emit: &dyn Fn(&mut Emitter)) {
        if self.spans.is_some_and(|s| !s.contains(&span)) {
            return;
        }
        let mut e = Emitter::new(self.source, self.comments);
        e.jsx = self.jsx;
        e.frames.push(Frame {
            cursor: span.0,
            at: usize::MAX,
            comments: Vec::new(),
        });
        emit(&mut e);
        let result = match e.err {
            Some(reason) => Err(reason),
            // `getDescendants()` leaves the body itself out.
            None if e.out.is_empty() => Err("an empty rebuild".to_string()),
            None => Ok(e.out.split_off(1)),
        };
        self.found.push((span, result));
    }
}

/// The finder's walk: every function and arrow, wherever it is.
struct Visitor<'f, 's, 'c> {
    finder: &'f mut Finder<'s, 'c>,
}

impl<'a> oxc_ast_visit::Visit<'a> for Visitor<'_, '_, '_> {
    fn visit_function(&mut self, f: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        if let Some(body) = &f.body {
            let span = (body.span.start, body.span.end);
            self.finder
                .body(span, &|e: &mut Emitter| e.function_body(body));
        }
        oxc_ast_visit::walk::walk_function(self, f, flags);
    }

    fn visit_arrow_function_expression(&mut self, a: &ArrowFunctionExpression<'a>) {
        match &a.body {
            ArrowFunctionBody::FunctionBody(body) => {
                let span = (body.span.start, body.span.end);
                self.finder
                    .body(span, &|e: &mut Emitter| e.function_body(body));
            }
            other => {
                if let Some(x) = other.as_expression() {
                    let span = (x.span().start, x.span().end);
                    self.finder.body(span, &|e: &mut Emitter| e.expression(x));
                }
            }
        }
        oxc_ast_visit::walk::walk_arrow_function_expression(self, a);
    }
}

struct Frame {
    /// Where the node's own tokens are scanned from next.
    cursor: u32,
    /// The node's place in `out` (its end is written when it closes).
    at: usize,
    /// ts-morph's comment nodes still to be placed among this list's children, in order.
    comments: Vec<Item>,
}

struct Emitter<'s, 'c> {
    source: &'s str,
    /// Inside a JSDoc type: a line's leading `*` is trivia.
    in_jsdoc_type: bool,
    /// In a JSDoc name that is an ordinary node, or a type parameter outside its default: a token's
    /// trivia is its own, as TypeScript's is, and the tree reads its start past it.
    in_jsdoc_name: bool,
    /// A `.tsx` file: TypeScript's scanner reads `</` as one token there.
    jsx: bool,
    bytes: &'s [u8],
    comments: &'c [(u32, u32)],
    out: Vec<Item>,
    frames: Vec<Frame>,
    err: Option<String>,
    /// Each ts-morph comment node's start and full start (`getFullStart()`), and each name of a JSDoc tag's class,
    /// whose full start is its start.
    full_starts: Vec<(u32, u32)>,
    /// What a JSDoc comment holds that TypeScript's own parser reads, out of a type's braces: the type a
    /// type parameter defaults to (`@template [T=string]`), an `@import`'s clause and attributes.
    typed: Vec<(u32, u32)>,
    /// Each node opened, by its place in `out`, and the node it was opened in.
    opened_in: Vec<(usize, usize)>,
    /// Each child of a JSDoc node, by its place in `out`, and that node's: its parent wherever it lies.
    placed: Vec<(usize, usize)>,
}

/// How a node's JSDoc comments are found: TypeScript reads a parameter's, a variable
/// declaration's, a function or arrow expression's and a parenthesized expression's from the
/// comments after the previous token as well.
#[derive(Clone, Copy, PartialEq)]
enum Docs {
    Leading,
    TrailingAndLeading,
}

pub(crate) fn is_js_whitespace(c: char) -> bool {
    // JavaScript's `\s`.
    matches!(
        c,
        ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// The kind TypeScript's scanner gives a keyword; `None` for an identifier.
pub(crate) fn keyword(word: &str) -> Option<&'static str> {
    Some(match word {
        "abstract" => "AbstractKeyword",
        "accessor" => "AccessorKeyword",
        "any" => "AnyKeyword",
        "as" => "AsKeyword",
        "asserts" => "AssertsKeyword",
        "assert" => "AssertKeyword",
        "async" => "AsyncKeyword",
        "await" => "AwaitKeyword",
        "bigint" => "BigIntKeyword",
        "boolean" => "BooleanKeyword",
        "break" => "BreakKeyword",
        "case" => "CaseKeyword",
        "catch" => "CatchKeyword",
        "class" => "ClassKeyword",
        "continue" => "ContinueKeyword",
        "const" => "ConstKeyword",
        "constructor" => "ConstructorKeyword",
        "debugger" => "DebuggerKeyword",
        "declare" => "DeclareKeyword",
        "default" => "DefaultKeyword",
        "defer" => "DeferKeyword",
        "delete" => "DeleteKeyword",
        "do" => "DoKeyword",
        "else" => "ElseKeyword",
        "enum" => "EnumKeyword",
        "export" => "ExportKeyword",
        "extends" => "ExtendsKeyword",
        "false" => "FalseKeyword",
        "finally" => "FinallyKeyword",
        "for" => "ForKeyword",
        "from" => "FromKeyword",
        "function" => "FunctionKeyword",
        "get" => "GetKeyword",
        "if" => "IfKeyword",
        "implements" => "ImplementsKeyword",
        "import" => "ImportKeyword",
        "in" => "InKeyword",
        "infer" => "InferKeyword",
        "instanceof" => "InstanceOfKeyword",
        "interface" => "InterfaceKeyword",
        "intrinsic" => "IntrinsicKeyword",
        "is" => "IsKeyword",
        "keyof" => "KeyOfKeyword",
        "let" => "LetKeyword",
        "module" => "ModuleKeyword",
        "namespace" => "NamespaceKeyword",
        "never" => "NeverKeyword",
        "new" => "NewKeyword",
        "null" => "NullKeyword",
        "number" => "NumberKeyword",
        "object" => "ObjectKeyword",
        "package" => "PackageKeyword",
        "private" => "PrivateKeyword",
        "protected" => "ProtectedKeyword",
        "public" => "PublicKeyword",
        "override" => "OverrideKeyword",
        "out" => "OutKeyword",
        "readonly" => "ReadonlyKeyword",
        "require" => "RequireKeyword",
        "global" => "GlobalKeyword",
        "return" => "ReturnKeyword",
        "satisfies" => "SatisfiesKeyword",
        "set" => "SetKeyword",
        "static" => "StaticKeyword",
        "string" => "StringKeyword",
        "super" => "SuperKeyword",
        "switch" => "SwitchKeyword",
        "symbol" => "SymbolKeyword",
        "this" => "ThisKeyword",
        "throw" => "ThrowKeyword",
        "true" => "TrueKeyword",
        "try" => "TryKeyword",
        "type" => "TypeKeyword",
        "typeof" => "TypeOfKeyword",
        "undefined" => "UndefinedKeyword",
        "unique" => "UniqueKeyword",
        "unknown" => "UnknownKeyword",
        "using" => "UsingKeyword",
        "var" => "VarKeyword",
        "void" => "VoidKeyword",
        "while" => "WhileKeyword",
        "with" => "WithKeyword",
        "yield" => "YieldKeyword",
        "of" => "OfKeyword",
        _ => return None,
    })
}

/// The punctuation TypeScript's scanner reads at the start of `rest`, and its length. `>` is
/// always one token: the parser rescans it, the scanner never joins it.
fn punctuation(rest: &[u8]) -> Option<(&'static str, u32)> {
    let at = |i: usize| rest.get(i).copied().unwrap_or(0);
    let (c, d, e) = (at(0), at(1), at(2));
    Some(match c {
        b'{' => ("OpenBraceToken", 1),
        b'}' => ("CloseBraceToken", 1),
        b'(' => ("OpenParenToken", 1),
        b')' => ("CloseParenToken", 1),
        b'[' => ("OpenBracketToken", 1),
        b']' => ("CloseBracketToken", 1),
        b';' => ("SemicolonToken", 1),
        b',' => ("CommaToken", 1),
        b'@' => ("AtToken", 1),
        b'~' => ("TildeToken", 1),
        b':' => ("ColonToken", 1),
        b'>' => ("GreaterThanToken", 1),
        b'.' if d == b'.' && e == b'.' => ("DotDotDotToken", 3),
        b'.' if !d.is_ascii_digit() => ("DotToken", 1),
        b'<' if d == b'<' && e == b'=' => ("LessThanLessThanEqualsToken", 3),
        b'<' if d == b'<' => ("LessThanLessThanToken", 2),
        b'<' if d == b'=' => ("LessThanEqualsToken", 2),
        b'<' => ("LessThanToken", 1),
        b'=' if d == b'=' && e == b'=' => ("EqualsEqualsEqualsToken", 3),
        b'=' if d == b'=' => ("EqualsEqualsToken", 2),
        b'=' if d == b'>' => ("EqualsGreaterThanToken", 2),
        b'=' => ("EqualsToken", 1),
        b'!' if d == b'=' && e == b'=' => ("ExclamationEqualsEqualsToken", 3),
        b'!' if d == b'=' => ("ExclamationEqualsToken", 2),
        b'!' => ("ExclamationToken", 1),
        b'+' if d == b'+' => ("PlusPlusToken", 2),
        b'+' if d == b'=' => ("PlusEqualsToken", 2),
        b'+' => ("PlusToken", 1),
        b'-' if d == b'-' => ("MinusMinusToken", 2),
        b'-' if d == b'=' => ("MinusEqualsToken", 2),
        b'-' => ("MinusToken", 1),
        b'*' if d == b'*' && e == b'=' => ("AsteriskAsteriskEqualsToken", 3),
        b'*' if d == b'*' => ("AsteriskAsteriskToken", 2),
        b'*' if d == b'=' => ("AsteriskEqualsToken", 2),
        b'*' => ("AsteriskToken", 1),
        b'/' if d == b'=' => ("SlashEqualsToken", 2),
        b'/' => ("SlashToken", 1),
        b'%' if d == b'=' => ("PercentEqualsToken", 2),
        b'%' => ("PercentToken", 1),
        b'&' if d == b'&' && e == b'=' => ("AmpersandAmpersandEqualsToken", 3),
        b'&' if d == b'&' => ("AmpersandAmpersandToken", 2),
        b'&' if d == b'=' => ("AmpersandEqualsToken", 2),
        b'&' => ("AmpersandToken", 1),
        b'|' if d == b'|' && e == b'=' => ("BarBarEqualsToken", 3),
        b'|' if d == b'|' => ("BarBarToken", 2),
        b'|' if d == b'=' => ("BarEqualsToken", 2),
        b'|' => ("BarToken", 1),
        b'^' if d == b'=' => ("CaretEqualsToken", 2),
        b'^' => ("CaretToken", 1),
        b'?' if d == b'?' && e == b'=' => ("QuestionQuestionEqualsToken", 3),
        b'?' if d == b'?' => ("QuestionQuestionToken", 2),
        b'?' if d == b'.' && !e.is_ascii_digit() => ("QuestionDotToken", 2),
        b'?' => ("QuestionToken", 1),
        _ => return None,
    })
}

/// The token kind a binary, logical or assignment operator is.
fn operator_kind(text: &str) -> Option<&'static str> {
    Some(match text {
        ">" => "GreaterThanToken",
        ">=" => "GreaterThanEqualsToken",
        ">>" => "GreaterThanGreaterThanToken",
        ">>>" => "GreaterThanGreaterThanGreaterThanToken",
        ">>=" => "GreaterThanGreaterThanEqualsToken",
        ">>>=" => "GreaterThanGreaterThanGreaterThanEqualsToken",
        "in" => "InKeyword",
        "instanceof" => "InstanceOfKeyword",
        _ => return punctuation(text.as_bytes()).map(|(k, _)| k),
    })
}

impl<'s, 'c> Emitter<'s, 'c> {
    fn new(source: &'s str, comments: &'c [(u32, u32)]) -> Self {
        Emitter {
            source,
            in_jsdoc_type: false,
            in_jsdoc_name: false,
            jsx: false,
            bytes: source.as_bytes(),
            comments,
            out: Vec::new(),
            frames: Vec::new(),
            err: None,
            full_starts: Vec::new(),
            typed: Vec::new(),
            opened_in: Vec::new(),
            placed: Vec::new(),
        }
    }

    fn fail(&mut self, reason: impl Into<String>) {
        if self.err.is_none() {
            self.err = Some(reason.into());
        }
    }

    fn byte(&self, at: u32) -> u8 {
        self.bytes.get(at as usize).copied().unwrap_or(0)
    }

    fn char_at(&self, at: u32) -> Option<char> {
        self.source
            .get(at as usize..)
            .and_then(|s| s.chars().next())
    }

    /// The comment that starts at `at`, if one does.
    fn comment_at(&self, at: u32) -> Option<(u32, u32)> {
        let i = self.comments.partition_point(|c| c.0 < at);
        self.comments.get(i).copied().filter(|c| c.0 == at)
    }

    /// Past whitespace and comments.
    fn skip_trivia(&self, mut at: u32) -> u32 {
        loop {
            if let Some(c) = self.comment_at(at) {
                at = c.1;
                continue;
            }
            match self.char_at(at) {
                Some(c) if is_js_whitespace(c) || c == '\u{85}' => at += c.len_utf8() as u32,
                _ => return at,
            }
        }
    }

    /// The first character from `at` that is no space, `end` where there is none before it.
    fn skip_spaces(&self, at: u32, end: u32) -> u32 {
        let mut at = at;
        while at < end
            && let Some(c) = self.char_at(at)
            && (is_js_whitespace(c) || c == '\u{85}')
        {
            at += c.len_utf8() as u32;
        }
        at
    }

    /// Inside a JSDoc type, nothing but spaces and lines' leading `*` from `from` to `to`: the
    /// leading trivia of a node there (TypeScript's JSDoc parser skips such a `*` before a token
    /// it parses; `getChildren()` scans one before a token it did not, as an `AsteriskToken`).
    fn doc_trivia_only(&self, from: u32, to: u32) -> bool {
        (from..to).all(|at| {
            let b = self.byte(at);
            is_js_whitespace(b as char) || (b == b'*' && self.line_leading(at))
        })
    }

    /// Only spaces stand between `at` and the line break before it.
    fn line_leading(&self, at: u32) -> bool {
        let before = &self.bytes[..at as usize];
        match before.iter().rposition(|b| *b == b'\n' || *b == b'\r') {
            Some(i) => before[i + 1..].iter().all(|b| *b == b' ' || *b == b'\t'),
            None => false,
        }
    }

    /// The token TypeScript's scanner reads at `at` (after trivia): its kind, start and end.
    fn token(&self, at: u32) -> Result<(&'static str, u32, u32), String> {
        let start = self.skip_trivia(at);
        let rest = self.bytes.get(start as usize..).unwrap_or_default();
        if self.jsx && rest.starts_with(b"</") && rest.get(2) != Some(&b'*') {
            return Ok(("LessThanSlashToken", start, start + 2));
        }
        if let Some((kind, len)) = punctuation(rest) {
            return Ok((kind, start, start + len));
        }
        // `#name`, or a number that starts with a dot, after a JSDoc name.
        let token = ordinary_token(self.source, start);
        let kind = match rest.first() {
            Some(b'#') if token.private => Some("PrivateIdentifier"),
            Some(b'.') => Some("NumericLiteral"),
            _ => None,
        };
        if let Some(kind) = kind {
            return Ok((kind, start, token.end));
        }
        let word: String = self.source[start as usize..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$')
            .collect();
        match keyword(&word) {
            Some(kind) => Ok((kind, start, start + word.len() as u32)),
            None => Err(format!(
                "a token TypeScript would not scan between children at byte {start}: {:?}",
                rest.iter().take(20).map(|b| *b as char).collect::<String>()
            )),
        }
    }

    /// The tokens of the current node between its cursor and `to`.
    fn gap(&mut self, to: u32) {
        self.gap_before(to, false);
    }

    /// The tokens between the cursor and `to`; before a node (`node`) a JSDoc type's leading `*`
    /// is that node's trivia.
    fn gap_before(&mut self, to: u32, node: bool) {
        let Some(frame) = self.frames.last() else {
            return;
        };
        let mut at = frame.cursor;
        while at < to && self.err.is_none() {
            let next = self.skip_trivia(at);
            if next >= to || (node && self.in_jsdoc_type && self.doc_trivia_only(next, to)) {
                break;
            }
            match self.token(next) {
                Ok((kind, start, end)) => {
                    if end > to {
                        break;
                    }
                    self.place_comments(start);
                    let from = if self.in_jsdoc_name { at } else { start };
                    self.out.push((kind, from, end));
                    at = end;
                }
                Err(reason) => self.fail(reason),
            }
        }
        if let Some(frame) = self.frames.last_mut()
            && to > frame.cursor
        {
            frame.cursor = to;
        }
    }

    /// ts-morph's comment nodes that come before a child starting at `start`.
    fn place_comments(&mut self, start: u32) {
        let Some(frame) = self.frames.last_mut() else {
            return;
        };
        if frame.comments.is_empty() {
            return;
        }
        let n = frame.comments.iter().take_while(|c| c.2 <= start).count();
        let placed: Vec<Item> = frame.comments.drain(..n).collect();
        self.out.extend(placed);
    }

    fn open(&mut self, kind: &'static str, start: u32) {
        // Inside a JSDoc type a line's leading `*` before a node is the node's own: scanned as an
        // `AsteriskToken` before its first child that is an identifier or a token.
        let cursor = self.doc_asterisk_before(start).unwrap_or(start);
        self.gap_before(start, true);
        self.place_comments(start);
        let at = self.out.len();
        if let Some(parent) = self.frames.last().map(|f| f.at) {
            self.opened_in.push((at, parent));
        }
        self.out.push((kind, start, start));
        self.frames.push(Frame {
            cursor,
            at,
            comments: Vec::new(),
        });
    }

    /// The first line-leading `*` among the trivia between the current cursor and `start`,
    /// inside a JSDoc type.
    fn doc_asterisk_before(&self, start: u32) -> Option<u32> {
        if !self.in_jsdoc_type {
            return None;
        }
        let cursor = self.frames.last()?.cursor;
        // The spaces and leading `*` right before `start`, after the last token before it.
        let mut from = start;
        while from > cursor {
            let b = self.byte(from - 1);
            if is_js_whitespace(b as char) || (b == b'*' && self.line_leading(from - 1)) {
                from -= 1;
            } else {
                break;
            }
        }
        (from..start).find(|&at| self.byte(at) == b'*')
    }

    fn close(&mut self, end: u32) {
        self.gap(end);
        if let Some(frame) = self.frames.pop() {
            // The comments after the last child: the list's own, wherever they end.
            let first = self.out.len();
            self.opened_in
                .extend((first..first + frame.comments.len()).map(|i| (i, frame.at)));
            self.out.extend(frame.comments);
            if let Some(item) = self.out.get_mut(frame.at) {
                item.2 = end;
            }
        }
        if let Some(parent) = self.frames.last_mut()
            && end > parent.cursor
        {
            parent.cursor = end;
        }
    }

    fn leaf(&mut self, kind: &'static str, start: u32, end: u32) {
        // A JSDoc type's leading `*` before an identifier is a token; before a keyword or a
        // literal it is trivia (`getChildren()` scans no token-like node).
        self.gap_before(start, kind != "Identifier");
        self.place_comments(start);
        // A leaf with no width (a missing name) lies at the edge of two nodes: it is placed by
        // the node it was emitted in.
        if start == end
            && let Some(parent) = self.frames.last().map(|f| f.at)
        {
            self.opened_in.push((self.out.len(), parent));
        }
        self.out.push((kind, start, end));
        if let Some(frame) = self.frames.last_mut()
            && end > frame.cursor
        {
            frame.cursor = end;
        }
    }

    // ---- positions -------------------------------------------------------------------------

    /// The end of the token before `start`: TypeScript's `pos` of a node starting there.
    fn pos_before(&self, start: u32) -> u32 {
        let mut at = start;
        loop {
            let before = at;
            while at > 0 {
                let prev = self.source[..at as usize].chars().next_back();
                match prev {
                    Some(c) if is_js_whitespace(c) || c == '\u{85}' => at -= c.len_utf8() as u32,
                    _ => break,
                }
            }
            // A line comment may end in spaces: they are the comment's, and `at` lies in it now.
            let i = self.comments.partition_point(|c| c.1 < at);
            if let Some(c) = self.comments.get(i)
                && c.0 < at
                && c.1 <= before
            {
                at = c.0;
            }
            if at == before {
                return at;
            }
        }
    }

    /// [`Self::pos_before`] inside a JSDoc type: a line's leading `*` is trivia too, but for one
    /// `token` says is a token of the walk.
    fn pos_before_doc(&self, start: u32, token: &dyn Fn(u32) -> bool) -> u32 {
        let mut at = self.pos_before(start);
        while self.doc_asterisk_ends_at(at) && !token(at - 1) {
            at = self.pos_before(at - 1);
        }
        at
    }

    /// Whether a line's leading `*` ends right at `at`.
    fn doc_asterisk_ends_at(&self, at: u32) -> bool {
        at > 0 && self.byte(at - 1) == b'*' && self.line_leading(at - 1)
    }

    /// Past spaces, comments and a line's leading `*`: where a node of a JSDoc type starts.
    fn skip_doc_trivia(&self, mut at: u32) -> u32 {
        loop {
            at = self.skip_trivia(at);
            if self.byte(at) == b'*' && self.line_leading(at) {
                at += 1;
            } else {
                return at;
            }
        }
    }

    /// The start of the first token at or after `at` that is `kind`, scanning tokens.
    fn find(&mut self, at: u32, kind: &str) -> u32 {
        let mut at = at;
        for _ in 0..64 {
            match self.token(at) {
                Ok((k, s, e)) => {
                    if k == kind {
                        return s;
                    }
                    at = e;
                }
                Err(reason) => {
                    self.fail(format!("looking for {kind}: {reason}"));
                    return at;
                }
            }
        }
        self.fail(format!("no {kind} after byte {at}"));
        at
    }

    // ---- JSDoc and ts-morph's comment nodes ------------------------------------------------

    /// The JSDoc nodes TypeScript gives a node starting at `start` (ending at `end`), whose
    /// parse function asks for them.
    fn docs(&mut self, start: u32, end: u32, how: Docs) {
        let pos = self.pos_before(start);
        // The parser asks only when a `/**` comment came before the node's first token.
        let mut flagged = false;
        let mut ranges = Vec::new();
        let mut collecting = how == Docs::TrailingAndLeading || pos == 0;
        // At the start of a file TypeScript finds those on its first line twice: as the comments after
        // position 0, then as those before the node.
        let mut twice = (how == Docs::TrailingAndLeading && pos == 0).then(Vec::new);
        let mut first_line = Vec::new();
        let mut at = pos;
        while at < start {
            if let Some(c) = self.comment_at(at) {
                let text = &self.source[c.0 as usize..c.1 as usize];
                let doc = text.starts_with("/**") && !text.starts_with("/**/");
                flagged |= doc;
                if collecting && doc && c.1 <= end {
                    ranges.push(c);
                    if let Some(twice) = &mut twice {
                        twice.push(c);
                    }
                }
                at = c.1;
                continue;
            }
            match self.char_at(at) {
                Some('\n') | Some('\r') => {
                    collecting = true;
                    first_line.extend(twice.take().unwrap_or_default());
                    at += 1;
                }
                Some(c) => at += c.len_utf8() as u32,
                None => break,
            }
        }
        if !flagged {
            return;
        }
        first_line.extend(twice.unwrap_or_default());
        // One found twice lies in itself by position: both are the node's.
        let parent = self.frames.last().map(|f| f.at);
        let parent = parent.filter(|_| !first_line.is_empty());
        for (s, e) in first_line.into_iter().chain(ranges) {
            self.placed
                .extend(parent.map(|parent| (self.out.len(), parent)));
            self.jsdoc(s, e);
        }
    }

    /// ts-morph's comment nodes among a container's children (`getNodes` of its
    /// `CommentNodeParser`): `children` are the children's `(pos, start, end)`.
    fn comment_nodes(&mut self, body_pos: u32, children: &[(u32, u32)]) -> Vec<Item> {
        let mut out = Vec::new();
        // Each comment node's full start: where the search that found it began.
        let full = |e: &Self, pos: u32, stop: bool, out: &mut Vec<Item>| {
            let before = out.len();
            e.comments_from(pos, stop, out);
            out[before..].iter().map(|c| (c.1, pos)).collect::<Vec<_>>()
        };
        let mut starts = Vec::new();
        if children.is_empty() {
            starts.extend(full(self, body_pos, false, &mut out));
        } else {
            for &(start, _) in children {
                starts.extend(full(self, self.pos_before(start), true, &mut out));
            }
            if let Some(&(_, end)) = children.last() {
                starts.extend(full(self, end, false, &mut out));
            }
        }
        self.full_starts.extend(starts);
        out
    }

    fn line_end(&self, mut at: u32) -> u32 {
        while (at as usize) < self.bytes.len() && !matches!(self.byte(at), b'\n' | b'\r') {
            at += 1;
        }
        at
    }

    fn line_start(&self, mut at: u32) -> u32 {
        while at > 0 && !matches!(self.byte(at - 1), b'\n' | b'\r') {
            at -= 1;
        }
        at
    }

    /// `getCommentNodes(pos, stopAtJsDoc)`.
    fn comments_from(&self, pos: u32, stop_at_doc: bool, out: &mut Vec<Item>) {
        let len = self.bytes.len() as u32;
        let mut at = pos;
        // The kind of comment at `at`: 1 single-line, 2 multi-line, 3 JSDoc.
        let kind_at = |at: u32| -> u8 {
            if self.byte(at) != b'/' {
                return 0;
            }
            match self.byte(at + 1) {
                b'/' => 1,
                b'*' if self.byte(at + 2) == b'*' => 3,
                b'*' => 2,
                _ => 0,
            }
        };
        let parse = |at: &mut u32, kind: u8| -> Item {
            let start = *at;
            if kind == 1 {
                *at += 2;
                while *at < len && !matches!(self.byte(*at), b'\n' | b'\r') {
                    *at += 1;
                }
                ("SingleLineCommentTrivia", start, *at)
            } else {
                *at += if kind == 3 { 3 } else { 2 };
                while *at < len {
                    if self.byte(*at) == b'*' && self.byte(*at + 1) == b'/' {
                        *at += 2;
                        break;
                    }
                    *at += 1;
                }
                ("MultiLineCommentTrivia", start, *at)
            }
        };
        let skip_trailing_line = |at: &mut u32| {
            if *at == 0 {
                return;
            }
            let mut line_end = self.line_end(*at);
            while *at < line_end {
                let kind = kind_at(*at);
                if kind != 0 {
                    let comment = parse(at, kind);
                    if comment.0 == "SingleLineCommentTrivia" {
                        return;
                    }
                    line_end = self.line_end(*at);
                } else {
                    let c = self.char_at(*at).unwrap_or(' ');
                    if !is_js_whitespace(c) && c != ',' {
                        return;
                    }
                    *at += c.len_utf8() as u32;
                }
            }
            while self.byte(*at) == b'\n' {
                *at += 1;
            }
        };
        skip_trailing_line(&mut at);
        let mut leading = Vec::new();
        while at < len {
            let kind = kind_at(at);
            if kind != 0 {
                if kind == 3 && stop_at_doc {
                    break;
                }
                leading.push(parse(&mut at, kind));
                skip_trailing_line(&mut at);
            } else {
                let c = self.char_at(at).unwrap_or('x');
                if !is_js_whitespace(c) {
                    break;
                }
                at += c.len_utf8() as u32;
            }
        }
        let max_end = if at == len || self.byte(at) == b'}' {
            at
        } else {
            self.line_start(at)
        };
        out.extend(leading.into_iter().filter(|c| c.2 <= max_end));
    }

    /// Opens a container's statement or member list, with ts-morph's comment nodes in it.
    fn open_container_list(&mut self, body_pos: u32, children: &[(u32, u32)]) {
        let comments = self.comment_nodes(body_pos, children);
        self.open("SyntaxList", body_pos);
        if let Some(frame) = self.frames.last_mut() {
            frame.comments = comments;
        }
    }

    // ---- statements ------------------------------------------------------------------------

    fn function_body(&mut self, body: &FunctionBody) {
        let (start, end) = (body.span.start, body.span.end);
        self.open("Block", start);
        self.leaf("OpenBraceToken", start, start + 1);
        let mut children: Vec<(u32, u32)> = body
            .directives
            .iter()
            .map(|d| (d.span.start, d.span.end))
            .collect();
        children.extend(
            body.statements
                .iter()
                .map(|s| (s.span().start, s.span().end)),
        );
        self.open_container_list(start + 1, &children);
        for d in &body.directives {
            let (start, end) = (d.span.start, d.span.end);
            self.open_documented("ExpressionStatement", start, end, Docs::Leading);
            self.leaf(
                "StringLiteral",
                d.expression.span.start,
                d.expression.span.end,
            );
            self.close(d.span.end);
        }
        for s in &body.statements {
            self.statement(s);
        }
        self.close(end - 1);
        self.leaf("CloseBraceToken", end - 1, end);
        self.close(end);
    }

    fn block(&mut self, b: &BlockStatement) {
        let (start, end) = (b.span.start, b.span.end);
        self.open_documented("Block", start, end, Docs::Leading);
        self.leaf("OpenBraceToken", start, start + 1);
        let children: Vec<(u32, u32)> = b
            .body
            .iter()
            .map(|s| (s.span().start, s.span().end))
            .collect();
        self.open_container_list(start + 1, &children);
        for s in &b.body {
            self.statement(s);
        }
        self.close(end - 1);
        self.leaf("CloseBraceToken", end - 1, end);
        self.close(end);
    }

    /// Opens a node whose parse function attaches JSDoc.
    fn open_documented(&mut self, kind: &'static str, start: u32, end: u32, how: Docs) {
        self.open(kind, start);
        self.docs(start, end, how);
    }

    fn statement(&mut self, s: &Statement) {
        if self.err.is_some() {
            return;
        }
        let span = s.span();
        let (start, end) = (span.start, span.end);
        match s {
            Statement::BlockStatement(b) => self.block(b),
            Statement::ExpressionStatement(x) => {
                self.open("ExpressionStatement", start);
                // One that opens with a parenthesis has no comment of its own: the parenthesis has it
                // (`parseExpressionOrLabeledStatement`).
                if self.byte(start) != b'(' {
                    self.docs(start, end, Docs::Leading);
                }
                self.expression(&x.expression);
                self.close(end);
            }
            Statement::VariableDeclaration(v) => {
                self.open_documented("VariableStatement", start, end, Docs::Leading);
                if v.declare {
                    self.fail("a declare variable statement inside a body");
                }
                self.declaration_list(v);
                self.close(end);
            }
            Statement::ReturnStatement(r) => {
                self.open_documented("ReturnStatement", start, end, Docs::Leading);
                if let Some(x) = &r.argument {
                    self.expression(x);
                }
                self.close(end);
            }
            Statement::IfStatement(i) => {
                self.open_documented("IfStatement", start, end, Docs::Leading);
                self.expression(&i.test);
                self.statement(&i.consequent);
                if let Some(a) = &i.alternate {
                    self.statement(a);
                }
                self.close(end);
            }
            Statement::ThrowStatement(t) => {
                self.open_documented("ThrowStatement", start, end, Docs::Leading);
                self.expression(&t.argument);
                self.close(end);
            }
            Statement::ForStatement(f) => {
                self.open_documented("ForStatement", start, end, Docs::Leading);
                match &f.init {
                    Some(ForStatementInit::VariableDeclaration(v)) => self.declaration_list(v),
                    Some(init) => {
                        if let Some(x) = init.as_expression() {
                            self.expression(x)
                        }
                    }
                    None => {}
                }
                if let Some(x) = &f.test {
                    self.expression(x);
                }
                if let Some(x) = &f.update {
                    self.expression(x);
                }
                self.statement(&f.body);
                self.close(end);
            }
            Statement::ForInStatement(f) => {
                self.open_documented("ForInStatement", start, end, Docs::Leading);
                self.for_left(&f.left);
                self.expression(&f.right);
                self.statement(&f.body);
                self.close(end);
            }
            Statement::ForOfStatement(f) => {
                self.open_documented("ForOfStatement", start, end, Docs::Leading);
                self.for_left(&f.left);
                self.expression(&f.right);
                self.statement(&f.body);
                self.close(end);
            }
            Statement::WhileStatement(w) => {
                self.open_documented("WhileStatement", start, end, Docs::Leading);
                self.expression(&w.test);
                self.statement(&w.body);
                self.close(end);
            }
            Statement::DoWhileStatement(w) => {
                self.open_documented("DoStatement", start, end, Docs::Leading);
                self.statement(&w.body);
                self.expression(&w.test);
                self.close(end);
            }
            Statement::BreakStatement(b) => {
                self.open_documented("BreakStatement", start, end, Docs::Leading);
                if let Some(l) = &b.label {
                    self.leaf("Identifier", l.span.start, l.span.end);
                }
                self.close(end);
            }
            Statement::ContinueStatement(b) => {
                self.open_documented("ContinueStatement", start, end, Docs::Leading);
                if let Some(l) = &b.label {
                    self.leaf("Identifier", l.span.start, l.span.end);
                }
                self.close(end);
            }
            Statement::EmptyStatement(_) => {
                self.open_documented("EmptyStatement", start, end, Docs::Leading);
                self.close(end);
            }
            Statement::DebuggerStatement(_) => {
                self.open_documented("DebuggerStatement", start, end, Docs::Leading);
                self.close(end);
            }
            Statement::LabeledStatement(l) => {
                self.open_documented("LabeledStatement", start, end, Docs::Leading);
                self.leaf("Identifier", l.label.span.start, l.label.span.end);
                self.statement(&l.body);
                self.close(end);
            }
            Statement::SwitchStatement(sw) => {
                self.open_documented("SwitchStatement", start, end, Docs::Leading);
                self.expression(&sw.discriminant);
                let brace = self.find(sw.discriminant.span().end, "OpenBraceToken");
                self.open("CaseBlock", brace);
                self.leaf("OpenBraceToken", brace, brace + 1);
                self.open("SyntaxList", brace + 1);
                for case in &sw.cases {
                    self.case(case);
                }
                self.close(end - 1);
                self.leaf("CloseBraceToken", end - 1, end);
                self.close(end);
                self.close(end);
            }
            Statement::TryStatement(t) => {
                self.open_documented("TryStatement", start, end, Docs::Leading);
                self.block(&t.block);
                if let Some(h) = &t.handler {
                    self.open("CatchClause", h.span.start);
                    if let Some(p) = &h.param {
                        let (ps, pe) = (p.span.start, p.span.end);
                        let pe = p
                            .type_annotation
                            .as_ref()
                            .map_or(pe, |t| t.span.end.max(pe));
                        self.open_documented(
                            "VariableDeclaration",
                            ps,
                            pe,
                            Docs::TrailingAndLeading,
                        );
                        self.binding(&p.pattern);
                        if let Some(t) = &p.type_annotation {
                            self.ts_type(&t.type_annotation);
                        }
                        self.close(pe);
                    }
                    self.block(&h.body);
                    self.close(h.span.end);
                }
                if let Some(f) = &t.finalizer {
                    self.block(f);
                }
                self.close(end);
            }
            Statement::FunctionDeclaration(f) => {
                self.open_documented("FunctionDeclaration", start, end, Docs::Leading);
                self.function_parts(f, start);
                self.close(end);
            }
            Statement::ClassDeclaration(c) => self.class("ClassDeclaration", c),
            Statement::TSTypeAliasDeclaration(t) => self.type_alias_at(t, start, end),
            Statement::TSInterfaceDeclaration(i) => self.interface_at(i, start, end),
            Statement::TSEnumDeclaration(en) => self.enum_at(en, start, end),
            // A namespace inside a function: the compiler parses it as a file's (and reports it),
            // so ts-morph walks it as one.
            Statement::TSNamespaceDeclaration(_) => self.top_statement(s),
            _ => self.fail("a statement kind this engine does not rebuild"),
        }
    }

    fn type_alias_at(&mut self, t: &TSTypeAliasDeclaration, start: u32, end: u32) {
        self.open_documented("TypeAliasDeclaration", start, end, Docs::Leading);
        self.modifiers(start, &[], t.id.span.start);
        self.leaf("Identifier", t.id.span.start, t.id.span.end);
        if let Some(tp) = &t.type_parameters {
            self.type_parameters(tp);
        }
        self.ts_type(&t.type_annotation);
        self.close(end);
    }

    fn interface_at(&mut self, i: &TSInterfaceDeclaration, start: u32, end: u32) {
        self.open_documented("InterfaceDeclaration", start, end, Docs::Leading);
        self.modifiers(start, &[], i.id.span.start);
        self.leaf("Identifier", i.id.span.start, i.id.span.end);
        if let Some(tp) = &i.type_parameters {
            self.type_parameters(tp);
        }
        if let (Some(first), Some(last)) = (i.extends.first(), i.extends.last()) {
            // After the type parameters, whose constraints are `extends` too.
            let after = i
                .type_parameters
                .as_ref()
                .map_or(i.id.span.end, |tp| tp.span.end);
            let keyword = self.find(after, "ExtendsKeyword");
            self.open("SyntaxList", keyword);
            self.open("HeritageClause", keyword);
            self.open("SyntaxList", first.span.start);
            for h in &i.extends {
                self.open("ExpressionWithTypeArguments", h.span.start);
                self.type_name_as_expression(&h.type_name);
                if let Some(ta) = &h.type_arguments {
                    self.type_arguments(ta);
                }
                self.close(h.span.end);
            }
            self.close(last.span.end);
            self.close(last.span.end);
            self.close(last.span.end);
        }
        let body = &i.body;
        let (bs, be) = (body.span.start, body.span.end);
        self.leaf("OpenBraceToken", bs, bs + 1);
        let children: Vec<(u32, u32)> = body
            .body
            .iter()
            .map(|m| (m.span().start, m.span().end))
            .collect();
        self.open_container_list(bs + 1, &children);
        for m in &body.body {
            self.signature_member(m);
        }
        self.close(be - 1);
        self.close(end);
    }

    fn enum_at(&mut self, en: &TSEnumDeclaration, start: u32, end: u32) {
        self.open_documented("EnumDeclaration", start, end, Docs::Leading);
        self.modifiers(start, &[], en.id.span.start);
        self.leaf("Identifier", en.id.span.start, en.id.span.end);
        let body = &en.body;
        let (bs, be) = (body.span.start, body.span.end);
        self.leaf("OpenBraceToken", bs, bs + 1);
        let children: Vec<(u32, u32)> = body
            .members
            .iter()
            .map(|m| (m.span.start, m.span.end))
            .collect();
        self.open_container_list(bs + 1, &children);
        for m in &body.members {
            self.open_documented("EnumMember", m.span.start, m.span.end, Docs::Leading);
            match &m.id {
                TSEnumMemberName::Identifier(i) => {
                    self.leaf("Identifier", i.span.start, i.span.end)
                }
                TSEnumMemberName::String(l) => self.leaf("StringLiteral", l.span.start, l.span.end),
                _ => self.fail("a computed enum member name"),
            }
            if let Some(x) = &m.initializer {
                self.expression(x);
            }
            self.close(m.span.end);
        }
        self.close(be - 1);
        self.close(end);
    }

    fn case(&mut self, case: &SwitchCase) {
        let (start, end) = (case.span.start, case.span.end);
        let kind = if case.test.is_some() {
            "CaseClause"
        } else {
            "DefaultClause"
        };
        self.open_documented(kind, start, end, Docs::Leading);
        if let Some(t) = &case.test {
            self.expression(t);
        }
        let after = case.test.as_ref().map_or(start, |t| t.span().end);
        let colon = self.find(after, "ColonToken");
        let children: Vec<(u32, u32)> = case
            .consequent
            .iter()
            .map(|s| (s.span().start, s.span().end))
            .collect();
        self.open_container_list(colon + 1, &children);
        for s in &case.consequent {
            self.statement(s);
        }
        let list_end = case.consequent.last().map_or(colon + 1, |s| s.span().end);
        self.close(list_end);
        self.close(end);
    }

    fn for_left(&mut self, left: &ForStatementLeft) {
        match left {
            ForStatementLeft::VariableDeclaration(v) => self.declaration_list(v),
            other => {
                if let Some(t) = other.as_assignment_target() {
                    self.assignment_target(t);
                }
            }
        }
    }

    /// TypeScript's `VariableDeclarationList`: the keyword, then the declarations.
    fn declaration_list(&mut self, v: &VariableDeclaration) {
        self.declaration_list_at(v, v.span.start);
    }

    /// The list starting at `start`, where its keyword is (after the statement's modifiers).
    fn declaration_list_at(&mut self, v: &VariableDeclaration, start: u32) {
        let Some(last) = v.declarations.last() else {
            self.fail("a variable declaration with no declarator");
            return;
        };
        let end = last.span.end;
        self.open("VariableDeclarationList", start);
        let first = v.declarations.first().map_or(end, |d| d.span.start);
        // `const`, `let`, `var`, `using` or `await using`: the list starts after them.
        let lo = self.pos_before(first);
        self.open("SyntaxList", lo);
        for d in &v.declarations {
            let (ds, de) = (d.span.start, d.span.end);
            self.open_documented("VariableDeclaration", ds, de, Docs::TrailingAndLeading);
            self.binding(&d.id);
            if let Some(t) = &d.type_annotation {
                self.ts_type(&t.type_annotation);
            }
            if let Some(x) = &d.init {
                self.expression(x);
            }
            self.close(de);
        }
        self.close(end);
        self.close(end);
    }

    // ---- functions -------------------------------------------------------------------------

    /// What follows a function's modifiers: `function`, `*`, name, type parameters,
    /// parameters, return type, body. `start` is where the function's modifiers start.
    fn function_parts(&mut self, f: &Function, start: u32) {
        if f.r#async {
            self.modifier_list(start, &["AsyncKeyword"]);
        }
        if let Some(id) = &f.id {
            self.leaf("Identifier", id.span.start, id.span.end);
        }
        self.signature(
            f.type_parameters.as_deref(),
            f.this_param.as_deref(),
            &f.params,
            f.return_type.as_deref(),
        );
        if let Some(body) = &f.body {
            self.function_body(body);
        }
    }

    /// A modifiers list starting at `start`, holding the given keywords as tokens.
    fn modifier_list(&mut self, start: u32, kinds: &[&str]) {
        self.open("SyntaxList", start);
        let mut at = start;
        for want in kinds {
            match self.token(at) {
                Ok((k, s, e)) if k == *want => {
                    self.leaf(k, s, e);
                    at = e;
                }
                _ => {
                    self.fail(format!("a modifier list without {want}"));
                    return;
                }
            }
        }
        self.close(at);
    }

    fn signature(
        &mut self,
        type_parameters: Option<&TSTypeParameterDeclaration>,
        this_param: Option<&TSThisParameter>,
        params: &FormalParameters,
        return_type: Option<&TSTypeAnnotation>,
    ) {
        if let Some(tp) = type_parameters {
            self.type_parameters(tp);
        }
        self.parameters(this_param, params);
        if let Some(r) = return_type {
            self.ts_type(&r.type_annotation);
        }
    }

    fn parameters(&mut self, this_param: Option<&TSThisParameter>, params: &FormalParameters) {
        let (start, end) = (params.span.start, params.span.end);
        let parenthesized = self.byte(start) == b'(';
        let (lo, hi) = if parenthesized {
            (start + 1, end - 1)
        } else {
            (start, end)
        };
        self.open("SyntaxList", lo);
        if let Some(t) = this_param {
            self.open_documented(
                "Parameter",
                t.span.start,
                t.span.end,
                Docs::TrailingAndLeading,
            );
            self.leaf("Identifier", t.this_span.start, t.this_span.end);
            if let Some(a) = &t.type_annotation {
                self.ts_type(&a.type_annotation);
            }
            self.close(t.span.end);
        }
        for p in &params.items {
            let (ps, pe) = (p.span.start, p.span.end);
            self.open_documented("Parameter", ps, pe, Docs::TrailingAndLeading);
            if !p.decorators.is_empty() {
                // Decorators and modifier keywords, in one list before the name.
                let name = p.pattern.span().start;
                self.modifiers(ps, &p.decorators, name);
                self.binding(&p.pattern);
                if let Some(t) = &p.type_annotation {
                    self.ts_type(&t.type_annotation);
                }
                if let Some(x) = &p.initializer {
                    self.expression(x);
                }
                self.close(pe);
                continue;
            }
            let mut modifiers = Vec::new();
            if let Some(a) = p.accessibility {
                modifiers.push(match a {
                    TSAccessibility::Public => "PublicKeyword",
                    TSAccessibility::Protected => "ProtectedKeyword",
                    TSAccessibility::Private => "PrivateKeyword",
                });
            }
            if p.r#override {
                modifiers.push("OverrideKeyword");
            }
            if p.readonly {
                modifiers.push("ReadonlyKeyword");
            }
            if !modifiers.is_empty() {
                self.modifier_list(ps, &modifiers);
            }
            self.binding(&p.pattern);
            if let Some(t) = &p.type_annotation {
                self.ts_type(&t.type_annotation);
            }
            if let Some(x) = &p.initializer {
                self.expression(x);
            }
            self.close(pe);
        }
        if let Some(rest) = &params.rest {
            let (rs, re) = (rest.span.start, rest.span.end);
            self.open_documented("Parameter", rs, re, Docs::TrailingAndLeading);
            self.binding(&rest.rest.argument);
            if let Some(t) = &rest.type_annotation {
                self.ts_type(&t.type_annotation);
            }
            self.close(re);
        }
        self.close(hi);
    }

    fn type_parameters(&mut self, tp: &TSTypeParameterDeclaration) {
        self.open("SyntaxList", tp.span.start + 1);
        for p in &tp.params {
            // `parseTypeParameter` attaches no JSDoc (it has no `withJSDoc`).
            self.open("TypeParameter", p.span.start);
            let mut modifiers = Vec::new();
            if p.r#const {
                modifiers.push("ConstKeyword");
            }
            if p.r#in {
                modifiers.push("InKeyword");
            }
            if p.out {
                modifiers.push("OutKeyword");
            }
            if !modifiers.is_empty() {
                self.modifier_list(p.span.start, &modifiers);
            }
            self.leaf("Identifier", p.name.span.start, p.name.span.end);
            if let Some(c) = &p.constraint {
                self.ts_type(c);
            }
            if let Some(d) = &p.default {
                self.ts_type(d);
            }
            self.close(p.span.end);
        }
        self.close(tp.span.end - 1);
    }

    fn type_arguments(&mut self, ta: &TSTypeParameterInstantiation) {
        self.open("SyntaxList", ta.span.start + 1);
        for t in &ta.params {
            self.ts_type(t);
        }
        self.close(ta.span.end - 1);
    }

    fn arrow(&mut self, a: &ArrowFunctionExpression) {
        let (start, end) = (a.span.start, a.span.end);
        self.open_documented("ArrowFunction", start, end, Docs::TrailingAndLeading);
        if a.r#async {
            self.modifier_list(start, &["AsyncKeyword"]);
        }
        self.signature(
            a.type_parameters.as_deref(),
            None,
            &a.params,
            a.return_type.as_deref(),
        );
        match &a.body {
            ArrowFunctionBody::FunctionBody(body) => self.function_body(body),
            other => {
                if let Some(x) = other.as_expression() {
                    self.expression(x);
                }
            }
        }
        self.close(end);
    }

    // ---- bindings and assignment targets ---------------------------------------------------

    /// An array hole: TypeScript's empty `OmittedExpression` sits after the comma before it
    /// (or after the `[`); `separated` says a comma still separates it from what came before.
    fn hole(&mut self, at: &mut u32, separated: &mut bool) {
        if *separated {
            *at = self.find(*at, "CommaToken") + 1;
        }
        self.leaf("OmittedExpression", *at, *at);
        *separated = true;
    }

    fn binding(&mut self, b: &BindingPattern) {
        match b {
            BindingPattern::BindingIdentifier(i) => {
                self.leaf("Identifier", i.span.start, i.span.end)
            }
            BindingPattern::ObjectPattern(o) => {
                let (start, end) = (o.span.start, o.span.end);
                self.open("ObjectBindingPattern", start);
                self.open("SyntaxList", start + 1);
                for p in &o.properties {
                    self.open("BindingElement", p.span.start);
                    if p.shorthand {
                        match &p.value {
                            BindingPattern::AssignmentPattern(a) => {
                                self.binding(&a.left);
                                self.expression(&a.right);
                            }
                            other => self.binding(other),
                        }
                    } else {
                        self.property_key(&p.key, p.span.start);
                        match &p.value {
                            BindingPattern::AssignmentPattern(a) => {
                                self.binding(&a.left);
                                self.expression(&a.right);
                            }
                            other => self.binding(other),
                        }
                    }
                    self.close(p.span.end);
                }
                if let Some(r) = &o.rest {
                    self.open("BindingElement", r.span.start);
                    self.binding(&r.argument);
                    self.close(r.span.end);
                }
                self.close(end - 1);
                self.close(end);
            }
            BindingPattern::ArrayPattern(a) => {
                let (start, end) = (a.span.start, a.span.end);
                self.open("ArrayBindingPattern", start);
                self.open("SyntaxList", start + 1);
                let (mut at, mut separated) = (start + 1, false);
                for el in &a.elements {
                    match el {
                        Some(p) => {
                            let span = p.span();
                            self.open("BindingElement", span.start);
                            match p {
                                BindingPattern::AssignmentPattern(x) => {
                                    self.binding(&x.left);
                                    self.expression(&x.right);
                                }
                                other => self.binding(other),
                            }
                            self.close(span.end);
                            (at, separated) = (span.end, true);
                        }
                        None => self.hole(&mut at, &mut separated),
                    }
                }
                if let Some(r) = &a.rest {
                    self.open("BindingElement", r.span.start);
                    self.binding(&r.argument);
                    self.close(r.span.end);
                }
                self.close(end - 1);
                self.close(end);
            }
            BindingPattern::AssignmentPattern(a) => {
                // Only reached where TypeScript has a binding element with an initializer.
                self.binding(&a.left);
                self.expression(&a.right);
            }
        }
    }

    fn assignment_target(&mut self, t: &AssignmentTarget) {
        match t {
            AssignmentTarget::ArrayAssignmentTarget(a) => {
                let (start, end) = (a.span.start, a.span.end);
                self.open("ArrayLiteralExpression", start);
                self.open("SyntaxList", start + 1);
                let (mut at, mut separated) = (start + 1, false);
                for el in &a.elements {
                    match el {
                        Some(x) => {
                            let span = x.span();
                            self.maybe_default(x);
                            (at, separated) = (span.end, true);
                        }
                        None => self.hole(&mut at, &mut separated),
                    }
                }
                if let Some(r) = &a.rest {
                    self.open("SpreadElement", r.span.start);
                    self.assignment_target(&r.target);
                    self.close(r.span.end);
                }
                self.close(end - 1);
                self.close(end);
            }
            AssignmentTarget::ObjectAssignmentTarget(o) => {
                let (start, end) = (o.span.start, o.span.end);
                self.open_documented("ObjectLiteralExpression", start, end, Docs::Leading);
                let mut children: Vec<(u32, u32)> = o
                    .properties
                    .iter()
                    .map(|p| (p.span().start, p.span().end))
                    .collect();
                if let Some(r) = &o.rest {
                    children.push((r.span.start, r.span.end));
                }
                self.open_container_list(start + 1, &children);
                for p in &o.properties {
                    match p {
                        AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(i) => {
                            self.open_documented(
                                "ShorthandPropertyAssignment",
                                i.span.start,
                                i.span.end,
                                Docs::Leading,
                            );
                            self.leaf("Identifier", i.binding.span.start, i.binding.span.end);
                            if let Some(x) = &i.init {
                                self.expression(x);
                            }
                            self.close(i.span.end);
                        }
                        AssignmentTargetProperty::AssignmentTargetPropertyProperty(p) => {
                            self.open_documented(
                                "PropertyAssignment",
                                p.span.start,
                                p.span.end,
                                Docs::Leading,
                            );
                            self.property_key(&p.name, p.span.start);
                            self.maybe_default(&p.binding);
                            self.close(p.span.end);
                        }
                    }
                }
                if let Some(r) = &o.rest {
                    self.open_documented(
                        "SpreadAssignment",
                        r.span.start,
                        r.span.end,
                        Docs::Leading,
                    );
                    self.assignment_target(&r.target);
                    self.close(r.span.end);
                }
                self.close(end - 1);
                self.close(end);
            }
            other => {
                if let Some(simple) = other.as_simple_assignment_target() {
                    self.simple_target(simple);
                }
            }
        }
    }

    /// An assignment target written in parentheses: oxc drops them, TypeScript keeps a
    /// `ParenthesizedExpression` for each pair. `from` is where the target's own text may start.
    fn parenthesized_target(
        &mut self,
        from: u32,
        target: oxc_span::Span,
        emit: &dyn Fn(&mut Emitter),
    ) {
        let mut opens = Vec::new();
        let mut at = from;
        while at < target.start {
            match self.token(at) {
                Ok(("OpenParenToken", s, e)) if s < target.start => {
                    opens.push(s);
                    at = e;
                }
                _ => break,
            }
        }
        for &s in &opens {
            self.open_documented("ParenthesizedExpression", s, s, Docs::TrailingAndLeading);
        }
        emit(self);
        let mut end = target.end;
        for _ in &opens {
            let close = self.find(end, "CloseParenToken");
            end = close + 1;
            self.close(end);
        }
    }

    fn maybe_default(&mut self, x: &AssignmentTargetMaybeDefault) {
        match x {
            AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(d) => {
                self.open("BinaryExpression", d.span.start);
                self.assignment_target(&d.binding);
                let eq = self.find(d.binding.span().end, "EqualsToken");
                self.leaf("EqualsToken", eq, eq + 1);
                self.expression(&d.init);
                self.close(d.span.end);
            }
            other => {
                if let Some(t) = other.as_assignment_target() {
                    self.assignment_target(t);
                }
            }
        }
    }

    fn simple_target(&mut self, t: &SimpleAssignmentTarget) {
        match t {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(i) => {
                self.leaf("Identifier", i.span.start, i.span.end)
            }
            SimpleAssignmentTarget::TSAsExpression(x) => self.as_expression(x),
            SimpleAssignmentTarget::TSSatisfiesExpression(x) => self.satisfies(x),
            SimpleAssignmentTarget::TSNonNullExpression(x) => {
                self.open("NonNullExpression", x.span.start);
                self.expression(&x.expression);
                self.close(x.span.end);
            }
            SimpleAssignmentTarget::TSTypeAssertion(x) => self.type_assertion(x),
            other => {
                if let Some(m) = other.as_member_expression() {
                    self.member(m);
                }
            }
        }
    }

    // ---- expressions -----------------------------------------------------------------------

    fn expression(&mut self, x: &Expression) {
        if self.err.is_some() {
            return;
        }
        let span = x.span();
        let (start, end) = (span.start, span.end);
        match x {
            Expression::Identifier(i) => self.leaf("Identifier", i.span.start, i.span.end),
            Expression::ThisExpression(_) => self.leaf("ThisKeyword", start, end),
            Expression::Super(_) => self.leaf("SuperKeyword", start, end),
            Expression::BooleanLiteral(b) => self.leaf(
                if b.value {
                    "TrueKeyword"
                } else {
                    "FalseKeyword"
                },
                start,
                end,
            ),
            Expression::NullLiteral(_) => self.leaf("NullKeyword", start, end),
            Expression::NumericLiteral(_) => self.leaf("NumericLiteral", start, end),
            Expression::BigIntLiteral(_) => self.leaf("BigIntLiteral", start, end),
            Expression::StringLiteral(_) => self.leaf("StringLiteral", start, end),
            Expression::RegExpLiteral(_) => self.leaf("RegularExpressionLiteral", start, end),
            Expression::TemplateLiteral(t) => self.template(t),
            Expression::TaggedTemplateExpression(t) => {
                self.open("TaggedTemplateExpression", start);
                self.expression(&t.tag);
                if let Some(ta) = &t.type_arguments {
                    self.type_arguments(ta);
                }
                self.template(&t.quasi);
                self.close(end);
            }
            Expression::ArrayExpression(a) => {
                self.open("ArrayLiteralExpression", start);
                self.open("SyntaxList", start + 1);
                let (mut at, mut separated) = (start + 1, false);
                for el in &a.elements {
                    match el {
                        ArrayExpressionElement::Elision(_) => self.hole(&mut at, &mut separated),
                        ArrayExpressionElement::SpreadElement(s) => {
                            self.spread("SpreadElement", s);
                            (at, separated) = (s.span.end, true);
                        }
                        other => {
                            if let Some(x) = other.as_expression() {
                                self.expression(x);
                                (at, separated) = (x.span().end, true);
                            }
                        }
                    }
                }
                self.close(end - 1);
                self.close(end);
            }
            Expression::ObjectExpression(o) => self.object(o),
            Expression::FunctionExpression(f) => {
                self.open_documented("FunctionExpression", start, end, Docs::TrailingAndLeading);
                self.function_parts(f, start);
                self.close(end);
            }
            Expression::ArrowFunctionExpression(a) => self.arrow(a),
            Expression::CallExpression(c) => self.call(c),
            Expression::NewExpression(n) => {
                self.open("NewExpression", start);
                self.expression(&n.callee);
                let mut after = n.callee.span().end;
                if let Some(ta) = &n.type_arguments {
                    self.type_arguments(ta);
                    after = ta.span.end;
                }
                let has_parens = self.byte(end.saturating_sub(1)) == b')'
                    && self.token(after).is_ok_and(|t| t.0 == "OpenParenToken");
                if has_parens {
                    let paren = self.find(after, "OpenParenToken");
                    self.arguments(&n.arguments, paren + 1, end - 1);
                }
                self.close(end);
            }
            Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_)
            | Expression::PrivateFieldExpression(_) => {
                if let Some(m) = x.as_member_expression() {
                    self.member(m);
                }
            }
            Expression::ChainExpression(c) => match &c.expression {
                ChainElement::CallExpression(call) => self.call(call),
                ChainElement::TSNonNullExpression(n) => {
                    self.open("NonNullExpression", n.span.start);
                    self.expression(&n.expression);
                    self.close(n.span.end);
                }
                other => {
                    if let Some(m) = other.as_member_expression() {
                        self.member(m);
                    }
                }
            },
            Expression::ParenthesizedExpression(p) => {
                self.open_documented(
                    "ParenthesizedExpression",
                    start,
                    end,
                    Docs::TrailingAndLeading,
                );
                self.expression(&p.expression);
                self.close(end);
            }
            Expression::UnaryExpression(u) => {
                let kind = match u.operator {
                    UnaryOperator::Typeof => "TypeOfExpression",
                    UnaryOperator::Void => "VoidExpression",
                    UnaryOperator::Delete => "DeleteExpression",
                    _ => "PrefixUnaryExpression",
                };
                self.open(kind, start);
                self.expression(&u.argument);
                self.close(end);
            }
            Expression::UpdateExpression(u) => {
                self.open(
                    if u.prefix {
                        "PrefixUnaryExpression"
                    } else {
                        "PostfixUnaryExpression"
                    },
                    start,
                );
                let from = if u.prefix { start + 2 } else { start };
                self.parenthesized_target(from, u.argument.span(), &|e: &mut Emitter| {
                    e.simple_target(&u.argument)
                });
                self.close(end);
            }
            Expression::BinaryExpression(b) => {
                self.binary(start, end, &b.left, b.operator.as_str(), &b.right)
            }
            Expression::LogicalExpression(b) => {
                self.binary(start, end, &b.left, b.operator.as_str(), &b.right)
            }
            Expression::PrivateInExpression(p) => {
                self.open("BinaryExpression", start);
                self.leaf("PrivateIdentifier", p.left.span.start, p.left.span.end);
                self.operator(p.left.span.end, "in");
                self.expression(&p.right);
                self.close(end);
            }
            Expression::AssignmentExpression(a) => {
                self.open("BinaryExpression", start);
                self.parenthesized_target(start, a.left.span(), &|e: &mut Emitter| {
                    e.assignment_target(&a.left)
                });
                self.operator(a.left.span().end, a.operator.as_str());
                self.expression(&a.right);
                self.close(end);
            }
            Expression::SequenceExpression(s) => {
                // `a, b, c` is `(a, b), c` in TypeScript: nested comma expressions.
                let n = s.expressions.len();
                for _ in 1..n {
                    self.open("BinaryExpression", start);
                }
                for (i, e) in s.expressions.iter().enumerate() {
                    self.expression(e);
                    if i > 0 {
                        self.close(e.span().end);
                    }
                    if i + 1 < n {
                        self.operator(e.span().end, ",");
                    }
                }
            }
            Expression::ConditionalExpression(c) => {
                self.open("ConditionalExpression", start);
                self.expression(&c.test);
                self.expression(&c.consequent);
                self.expression(&c.alternate);
                self.close(end);
            }
            Expression::AwaitExpression(a) => {
                self.open("AwaitExpression", start);
                self.expression(&a.argument);
                self.close(end);
            }
            Expression::YieldExpression(y) => {
                self.open("YieldExpression", start);
                if let Some(a) = &y.argument {
                    self.expression(a);
                }
                self.close(end);
            }
            Expression::TSAsExpression(a) => self.as_expression(a),
            Expression::TSSatisfiesExpression(s) => self.satisfies(s),
            Expression::TSNonNullExpression(n) => {
                self.open("NonNullExpression", start);
                self.expression(&n.expression);
                self.close(end);
            }
            Expression::TSTypeAssertion(t) => self.type_assertion(t),
            Expression::TSInstantiationExpression(t) => {
                self.open("ExpressionWithTypeArguments", start);
                self.expression(&t.expression);
                self.type_arguments(&t.type_arguments);
                self.close(end);
            }
            Expression::ImportExpression(i) => {
                self.open("CallExpression", start);
                self.leaf("ImportKeyword", start, start + 6);
                let paren = self.find(start + 6, "OpenParenToken");
                self.open("SyntaxList", paren + 1);
                self.expression(&i.source);
                if let Some(o) = &i.options {
                    self.expression(o);
                }
                self.close(end - 1);
                self.close(end);
            }
            Expression::ImportMeta(_) | Expression::NewTarget(_) => {
                // `import.meta`, `new.target`: the keyword and the dot are scanned, the name is
                // the node's one child.
                let name = if matches!(x, Expression::ImportMeta(_)) {
                    4
                } else {
                    6
                };
                self.open("MetaProperty", start);
                self.leaf("Identifier", end - name, end);
                self.close(end);
            }
            Expression::ClassExpression(c) => self.class("ClassExpression", c),
            Expression::JSXElement(j) => self.jsx_element(j),
            Expression::JSXFragment(f) => self.jsx_fragment(f),
            _ => self.fail("an expression kind this engine does not rebuild"),
        }
    }

    fn as_expression(&mut self, a: &TSAsExpression) {
        self.open("AsExpression", a.span.start);
        self.expression(&a.expression);
        self.ts_type(&a.type_annotation);
        self.close(a.span.end);
    }

    fn satisfies(&mut self, s: &TSSatisfiesExpression) {
        self.open("SatisfiesExpression", s.span.start);
        self.expression(&s.expression);
        self.ts_type(&s.type_annotation);
        self.close(s.span.end);
    }

    fn type_assertion(&mut self, t: &TSTypeAssertion) {
        self.open("TypeAssertionExpression", t.span.start);
        self.ts_type(&t.type_annotation);
        self.expression(&t.expression);
        self.close(t.span.end);
    }

    /// A binary operator token, which TypeScript makes a child node (so `>=` is one token).
    fn operator(&mut self, after: u32, text: &str) {
        let Some(kind) = operator_kind(text) else {
            self.fail(format!("operator {text}"));
            return;
        };
        let after = self.frames.last().map_or(after, |f| f.cursor.max(after));
        let start = self.skip_trivia(after);
        self.leaf(kind, start, start + text.len() as u32);
    }

    fn binary(&mut self, start: u32, end: u32, left: &Expression, op: &str, right: &Expression) {
        self.open("BinaryExpression", start);
        self.expression(left);
        self.operator(left.span().end, op);
        self.expression(right);
        self.close(end);
    }

    fn spread(&mut self, kind: &'static str, s: &SpreadElement) {
        self.open(kind, s.span.start);
        self.expression(&s.argument);
        self.close(s.span.end);
    }

    fn arguments(&mut self, args: &[Argument], lo: u32, hi: u32) {
        self.open("SyntaxList", lo);
        for a in args {
            match a {
                Argument::SpreadElement(s) => self.spread("SpreadElement", s),
                other => {
                    if let Some(x) = other.as_expression() {
                        self.expression(x);
                    }
                }
            }
        }
        self.close(hi);
    }

    fn call(&mut self, c: &CallExpression) {
        let (start, end) = (c.span.start, c.span.end);
        self.open("CallExpression", start);
        self.expression(&c.callee);
        let mut after = c.callee.span().end;
        if let Some(ta) = &c.type_arguments {
            self.type_arguments(ta);
            after = ta.span.end;
        }
        let paren = self.find(after, "OpenParenToken");
        self.arguments(&c.arguments, paren + 1, end - 1);
        self.close(end);
    }

    fn member(&mut self, m: &MemberExpression) {
        match m {
            MemberExpression::StaticMemberExpression(s) => {
                self.open("PropertyAccessExpression", s.span.start);
                self.expression(&s.object);
                self.leaf("Identifier", s.property.span.start, s.property.span.end);
                self.close(s.span.end);
            }
            MemberExpression::PrivateFieldExpression(s) => {
                self.open("PropertyAccessExpression", s.span.start);
                self.expression(&s.object);
                self.leaf("PrivateIdentifier", s.field.span.start, s.field.span.end);
                self.close(s.span.end);
            }
            MemberExpression::ComputedMemberExpression(c) => {
                self.open("ElementAccessExpression", c.span.start);
                self.expression(&c.object);
                self.expression(&c.expression);
                self.close(c.span.end);
            }
        }
    }

    fn template(&mut self, t: &TemplateLiteral) {
        let (start, end) = (t.span.start, t.span.end);
        if t.expressions.is_empty() {
            self.leaf("NoSubstitutionTemplateLiteral", start, end);
            return;
        }
        self.open("TemplateExpression", start);
        self.template_parts(
            start,
            end,
            &t.quasis,
            t.expressions.iter().map(Part::Expression).collect(),
        );
        self.close(end);
    }

    /// `TemplateHead`, then a list of spans, each an expression (or a type) and the literal
    /// after it.
    fn template_parts(
        &mut self,
        start: u32,
        end: u32,
        quasis: &[TemplateElement],
        parts: Vec<Part>,
    ) {
        let Some(first) = quasis.first() else {
            self.fail("a template without its text");
            return;
        };
        // A quasi's span is its text; the head runs from the backtick through `${`.
        self.leaf("TemplateHead", start, first.span.end + 2);
        self.open("SyntaxList", first.span.end + 2);
        let n = parts.len();
        for (i, part) in parts.into_iter().enumerate() {
            let quasi = quasis.get(i + 1);
            let Some(quasi) = quasi else {
                self.fail("a template span without its literal");
                return;
            };
            let part_start = match &part {
                Part::Expression(x) => x.span().start,
                Part::Type(t) => t.span().start,
            };
            let tail = i + 1 == n;
            let literal_end = if tail { end } else { quasi.span.end + 2 };
            self.open(
                if matches!(part, Part::Type(_)) {
                    "TemplateLiteralTypeSpan"
                } else {
                    "TemplateSpan"
                },
                part_start,
            );
            match part {
                Part::Expression(x) => self.expression(x),
                Part::Type(t) => self.ts_type(t),
            }
            self.leaf(
                if tail {
                    "TemplateTail"
                } else {
                    "TemplateMiddle"
                },
                quasi.span.start - 1,
                literal_end,
            );
            self.close(literal_end);
        }
        self.close(end);
    }

    fn object(&mut self, o: &ObjectExpression) {
        let (start, end) = (o.span.start, o.span.end);
        self.open_documented("ObjectLiteralExpression", start, end, Docs::Leading);
        self.leaf("OpenBraceToken", start, start + 1);
        let children: Vec<(u32, u32)> = o
            .properties
            .iter()
            .map(|p| (p.span().start, p.span().end))
            .collect();
        self.open_container_list(start + 1, &children);
        for p in &o.properties {
            match p {
                ObjectPropertyKind::SpreadProperty(s) => {
                    self.open_documented(
                        "SpreadAssignment",
                        s.span.start,
                        s.span.end,
                        Docs::Leading,
                    );
                    self.expression(&s.argument);
                    self.close(s.span.end);
                }
                ObjectPropertyKind::ObjectProperty(p) => self.property(p),
            }
        }
        self.close(end - 1);
        self.leaf("CloseBraceToken", end - 1, end);
        self.close(end);
    }

    fn property(&mut self, p: &ObjectProperty) {
        let (start, end) = (p.span.start, p.span.end);
        let function = match &p.value {
            Expression::FunctionExpression(f) => Some(f),
            _ => None,
        };
        match (p.kind, function) {
            (PropertyKind::Get, Some(f)) | (PropertyKind::Set, Some(f)) => {
                let kind = if p.kind == PropertyKind::Get {
                    "GetAccessor"
                } else {
                    "SetAccessor"
                };
                self.open_documented(kind, start, end, Docs::Leading);
                self.property_key(&p.key, start);
                self.method_rest(f);
                self.close(end);
            }
            (PropertyKind::Init, Some(f)) if p.method => {
                self.open_documented("MethodDeclaration", start, end, Docs::Leading);
                if f.r#async {
                    self.modifier_list(start, &["AsyncKeyword"]);
                }
                self.property_key(&p.key, start);
                self.method_rest(f);
                self.close(end);
            }
            _ if p.shorthand => {
                self.open_documented("ShorthandPropertyAssignment", start, end, Docs::Leading);
                self.property_key(&p.key, start);
                self.close(end);
            }
            _ => {
                self.open_documented("PropertyAssignment", start, end, Docs::Leading);
                self.property_key(&p.key, start);
                self.expression(&p.value);
                self.close(end);
            }
        }
    }

    /// A method's or accessor's type parameters, parameters, return type and body.
    fn method_rest(&mut self, f: &Function) {
        self.signature(
            f.type_parameters.as_deref(),
            f.this_param.as_deref(),
            &f.params,
            f.return_type.as_deref(),
        );
        if let Some(body) = &f.body {
            self.function_body(body);
        }
    }

    /// A property name; a computed one is TypeScript's `ComputedPropertyName`, `[` to `]`.
    fn property_key(&mut self, key: &PropertyKey, from: u32) {
        match key {
            PropertyKey::StaticIdentifier(i) => self.leaf("Identifier", i.span.start, i.span.end),
            PropertyKey::StaticStringLiteral(s) => {
                self.leaf("StringLiteral", s.span.start, s.span.end)
            }
            PropertyKey::StaticNumericLiteral(n) => {
                self.leaf("NumericLiteral", n.span.start, n.span.end)
            }
            PropertyKey::StaticBigIntLiteral(n) => {
                self.leaf("BigIntLiteral", n.span.start, n.span.end)
            }
            PropertyKey::PrivateIdentifier(p) => {
                self.leaf("PrivateIdentifier", p.span.start, p.span.end)
            }
            other => {
                let Some(x) = other.as_expression() else {
                    return;
                };
                let span = x.span();
                let open = self.find(from, "OpenBracketToken");
                let close = self.find(span.end, "CloseBracketToken");
                self.open("ComputedPropertyName", open);
                self.expression(x);
                self.close(close + 1);
            }
        }
    }

    // ---- modifiers and classes -------------------------------------------------------------

    /// TypeScript's `modifiers` list: the decorators and modifier keywords from `start` up to
    /// `stop` (where the node's own keyword or name starts), if there are any.
    fn modifiers(&mut self, start: u32, decorators: &[Decorator], stop: u32) {
        const MODIFIERS: [&str; 14] = [
            "AsyncKeyword",
            "StaticKeyword",
            "PublicKeyword",
            "PrivateKeyword",
            "ProtectedKeyword",
            "ReadonlyKeyword",
            "AbstractKeyword",
            "OverrideKeyword",
            "DeclareKeyword",
            "AccessorKeyword",
            "ExportKeyword",
            "DefaultKeyword",
            "ConstKeyword",
            "InKeyword",
        ];
        let mut at = start;
        let mut opened = false;
        loop {
            let next = self.skip_trivia(at);
            if next >= stop {
                break;
            }
            if let Some(d) = decorators.iter().find(|d| d.span.start == next) {
                if !opened {
                    self.open("SyntaxList", next);
                    opened = true;
                }
                self.open("Decorator", d.span.start);
                self.expression(&d.expression);
                self.close(d.span.end);
                at = d.span.end;
                continue;
            }
            match self.token(next) {
                Ok((k, s, e)) if MODIFIERS.contains(&k) || k == "OutKeyword" => {
                    if !opened {
                        self.open("SyntaxList", s);
                        opened = true;
                    }
                    self.leaf(k, s, e);
                    at = e;
                }
                _ => break,
            }
        }
        if opened {
            self.close(at);
        }
    }

    fn class(&mut self, kind: &'static str, c: &Class) {
        self.class_at(kind, c, c.span.start);
    }

    /// A class whose modifiers start at `start` (an `export` before it).
    fn class_at(&mut self, kind: &'static str, c: &Class, start: u32) {
        let end = c.span.end;
        self.open_documented(kind, start, end, Docs::Leading);
        // The `class` keyword comes after the decorators and modifiers (finding 4414).
        let from = c
            .decorators
            .iter()
            .map(|d| d.span.end)
            .max()
            .map_or(start, |e| e.max(start));
        let keyword = self.find(from, "ClassKeyword");
        self.modifiers(start, &c.decorators, keyword);
        if let Some(id) = &c.id {
            self.leaf("Identifier", id.span.start, id.span.end);
        }
        if let Some(tp) = &c.type_parameters {
            self.type_parameters(tp);
        }
        let mut clauses: Vec<(&'static str, u32)> = Vec::new();
        let after = c
            .type_parameters
            .as_ref()
            .map(|t| t.span.end)
            .or(c.id.as_ref().map(|i| i.span.end))
            .unwrap_or(keyword + 5);
        let mut after = after;
        if let Some(h) = &c.heritage {
            clauses.push(("ExtendsKeyword", self.find(after, "ExtendsKeyword")));
            after = h
                .type_arguments
                .as_ref()
                .map_or(h.expression.span().end, |t| t.span.end);
        }
        if !c.implements.is_empty() {
            clauses.push(("ImplementsKeyword", self.find(after, "ImplementsKeyword")));
        }
        clauses.sort_by_key(|c| c.1);
        if let Some(&(_, first)) = clauses.first() {
            let heritage_end = c
                .implements
                .last()
                .map(|i| i.span.end)
                .into_iter()
                .chain(c.heritage.as_ref().map(|h| {
                    h.type_arguments
                        .as_ref()
                        .map_or(h.expression.span().end, |t| t.span.end)
                }))
                .max()
                .unwrap_or(first);
            self.open("SyntaxList", first);
            for (keyword, at) in clauses {
                if keyword == "ExtendsKeyword" {
                    if let Some(h) = &c.heritage {
                        let s = h.expression.span().start;
                        let e = h
                            .type_arguments
                            .as_ref()
                            .map_or(h.expression.span().end, |t| t.span.end);
                        self.open("HeritageClause", at);
                        self.open("SyntaxList", s);
                        self.open("ExpressionWithTypeArguments", s);
                        self.expression(&h.expression);
                        if let Some(ta) = &h.type_arguments {
                            self.type_arguments(ta);
                        }
                        self.close(e);
                        self.close(e);
                        self.close(e);
                    }
                } else if let (Some(f), Some(l)) = (c.implements.first(), c.implements.last()) {
                    self.open("HeritageClause", at);
                    self.open("SyntaxList", f.span.start);
                    for i in &c.implements {
                        self.open("ExpressionWithTypeArguments", i.span.start);
                        self.type_name_as_expression(&i.expression);
                        if let Some(ta) = &i.type_arguments {
                            self.type_arguments(ta);
                        }
                        self.close(i.span.end);
                    }
                    self.close(l.span.end);
                    self.close(l.span.end);
                }
            }
            self.close(heritage_end);
        }
        let body = &c.body;
        let (bs, be) = (body.span.start, body.span.end);
        self.leaf("OpenBraceToken", bs, bs + 1);
        // A `;` among the members is a member of its own, a `SemicolonClassElement` holding the
        // token (finding 4412): oxc keeps no node for it.
        let mut members: Vec<(u32, u32, Option<&ClassElement>)> = Vec::new();
        let mut at = bs + 1;
        for m in &body.body {
            let span = m.span();
            members.extend(self.semicolons(at, span.start).map(|s| (s, s + 1, None)));
            members.push((span.start, span.end, Some(m)));
            at = span.end;
        }
        members.extend(self.semicolons(at, be - 1).map(|s| (s, s + 1, None)));
        let children: Vec<(u32, u32)> = members.iter().map(|m| (m.0, m.1)).collect();
        self.open_container_list(bs + 1, &children);
        for (s, e, m) in members {
            match m {
                Some(m) => self.class_element(m),
                None => {
                    self.open("SemicolonClassElement", s);
                    self.leaf("SemicolonToken", s, e);
                    self.close(e);
                }
            }
        }
        self.close(be - 1);
        self.close(end);
    }

    /// The starts of the `;` tokens from `from` up to `to`, while nothing else stands there.
    fn semicolons(&self, from: u32, to: u32) -> impl Iterator<Item = u32> + use<> {
        let mut found = Vec::new();
        let mut at = from;
        while let Ok(("SemicolonToken", s, e)) = self.token(at) {
            if e > to {
                break;
            }
            found.push(s);
            at = e;
        }
        found.into_iter()
    }

    /// A type name where TypeScript reads an expression: `implements A.B` is a property access.
    fn type_name_as_expression(&mut self, n: &TSTypeName) {
        match n {
            TSTypeName::IdentifierReference(i) => self.leaf("Identifier", i.span.start, i.span.end),
            TSTypeName::ThisExpression(t) => self.leaf("ThisKeyword", t.span.start, t.span.end),
            TSTypeName::QualifiedName(q) => {
                self.open("PropertyAccessExpression", q.span.start);
                self.type_name_as_expression(&q.left);
                self.leaf("Identifier", q.right.span.start, q.right.span.end);
                self.close(q.span.end);
            }
        }
    }

    fn class_element(&mut self, m: &ClassElement) {
        let span = m.span();
        let (start, end) = (span.start, span.end);
        match m {
            ClassElement::StaticBlock(b) => {
                self.open_documented("ClassStaticBlockDeclaration", start, end, Docs::Leading);
                let brace = self.find(start, "OpenBraceToken");
                self.open("Block", brace);
                self.leaf("OpenBraceToken", brace, brace + 1);
                let children: Vec<(u32, u32)> = b
                    .body
                    .iter()
                    .map(|s| (s.span().start, s.span().end))
                    .collect();
                self.open_container_list(brace + 1, &children);
                for s in &b.body {
                    self.statement(s);
                }
                self.close(end - 1);
                self.leaf("CloseBraceToken", end - 1, end);
                self.close(end);
                self.close(end);
            }
            ClassElement::MethodDefinition(d) => {
                let kind = match d.kind {
                    MethodDefinitionKind::Constructor => "Constructor",
                    MethodDefinitionKind::Get => "GetAccessor",
                    MethodDefinitionKind::Set => "SetAccessor",
                    MethodDefinitionKind::Method => "MethodDeclaration",
                };
                self.open_documented(kind, start, end, Docs::Leading);
                let key_start = d.key.span().start;
                // Where the modifiers stop: the accessor keyword, `*`, `[` or the name.
                let mut stop = key_start;
                if let PropertyKey::StaticIdentifier(_) = &d.key {
                } else if d.key.as_expression().is_some() {
                    stop = self.find(start, "OpenBracketToken").min(key_start);
                }
                let mut at = start;
                while at < stop {
                    match self.token(at) {
                        Ok((k, s, e)) => {
                            if matches!(k, "GetKeyword" | "SetKeyword" | "AsteriskToken")
                                && self.skip_trivia(e) <= stop
                                && s < stop
                            {
                                let next = self.token(e).map(|t| t.0).unwrap_or("");
                                let accessor_word = matches!(k, "GetKeyword" | "SetKeyword");
                                if !accessor_word || next != "OpenParenToken" {
                                    stop = s;
                                    break;
                                }
                            }
                            at = e;
                        }
                        Err(_) => break,
                    }
                }
                self.modifiers(start, &d.decorators, stop);
                if d.kind != MethodDefinitionKind::Constructor {
                    self.property_key(&d.key, start);
                }
                self.method_rest(&d.value);
                self.close(end);
            }
            ClassElement::PropertyDefinition(p) => {
                self.open_documented("PropertyDeclaration", start, end, Docs::Leading);
                let key_start = p.key.span().start;
                let stop = if p.key.as_expression().is_some() {
                    self.find(start, "OpenBracketToken").min(key_start)
                } else {
                    key_start
                };
                self.modifiers(start, &p.decorators, stop);
                self.property_key(&p.key, start);
                if let Some(t) = &p.type_annotation {
                    self.ts_type(&t.type_annotation);
                }
                if let Some(x) = &p.value {
                    self.expression(x);
                }
                self.close(end);
            }
            ClassElement::AccessorProperty(p) => {
                self.open_documented("PropertyDeclaration", start, end, Docs::Leading);
                let key_start = p.key.span().start;
                let stop = if p.key.as_expression().is_some() {
                    self.find(start, "OpenBracketToken").min(key_start)
                } else {
                    key_start
                };
                self.modifiers(start, &p.decorators, stop);
                self.property_key(&p.key, start);
                if let Some(t) = &p.type_annotation {
                    self.ts_type(&t.type_annotation);
                }
                if let Some(x) = &p.value {
                    self.expression(x);
                }
                self.close(end);
            }
            ClassElement::TSIndexSignature(_) => {
                if let ClassElement::TSIndexSignature(i) = m {
                    self.index_signature(i, start, end);
                }
            }
        }
    }

    // ---- JSX -------------------------------------------------------------------------------

    fn jsx_element(&mut self, j: &JSXElement) {
        let (start, end) = (j.span.start, j.span.end);
        let o = &j.opening_element;
        let Some(closing) = &j.closing_element else {
            self.open("JsxSelfClosingElement", start);
            self.jsx_tag(o);
            self.close(end);
            return;
        };
        self.open("JsxElement", start);
        self.open("JsxOpeningElement", o.span.start);
        self.jsx_tag(o);
        self.close(o.span.end);
        self.jsx_children(&j.children, o.span.end, closing.span.start);
        self.open("JsxClosingElement", closing.span.start);
        self.jsx_name(&closing.name);
        self.close(closing.span.end);
        self.close(end);
    }

    /// A tag's name, type arguments and attributes.
    fn jsx_tag(&mut self, o: &JSXOpeningElement) {
        self.jsx_name(&o.name);
        let mut at = o.name.span().end;
        if let Some(ta) = &o.type_arguments {
            self.type_arguments(ta);
            at = ta.span.end;
        }
        let attrs_end = o.attributes.last().map_or(at, |a| a.span().end);
        self.open("JsxAttributes", at);
        self.open("SyntaxList", at);
        for a in &o.attributes {
            match a {
                JSXAttributeItem::Attribute(a) => {
                    self.open("JsxAttribute", a.span.start);
                    match &a.name {
                        JSXAttributeName::Identifier(i) => {
                            self.leaf("Identifier", i.span.start, i.span.end)
                        }
                        JSXAttributeName::NamespacedName(n) => self.jsx_namespaced(n),
                    }
                    match &a.value {
                        Some(JSXAttributeValue::StringLiteral(l)) => {
                            self.leaf("StringLiteral", l.span.start, l.span.end)
                        }
                        Some(JSXAttributeValue::ExpressionContainer(c)) => self.jsx_expression(c),
                        Some(JSXAttributeValue::Element(e)) => self.jsx_element(e),
                        Some(JSXAttributeValue::Fragment(f)) => self.jsx_fragment(f),
                        None => {}
                    }
                    self.close(a.span.end);
                }
                JSXAttributeItem::SpreadAttribute(s) => {
                    self.open("JsxSpreadAttribute", s.span.start);
                    self.expression(&s.argument);
                    self.close(s.span.end);
                }
            }
        }
        self.close(attrs_end);
        self.close(attrs_end);
    }

    fn jsx_namespaced(&mut self, n: &JSXNamespacedName) {
        self.open("JsxNamespacedName", n.span.start);
        self.leaf("Identifier", n.namespace.span.start, n.namespace.span.end);
        self.leaf("Identifier", n.name.span.start, n.name.span.end);
        self.close(n.span.end);
    }

    fn jsx_name(&mut self, n: &JSXElementName) {
        match n {
            JSXElementName::Identifier(i) => self.leaf("Identifier", i.span.start, i.span.end),
            JSXElementName::IdentifierReference(i) => {
                self.leaf("Identifier", i.span.start, i.span.end)
            }
            JSXElementName::NamespacedName(n) => self.jsx_namespaced(n),
            JSXElementName::ThisExpression(t) => self.leaf("ThisKeyword", t.span.start, t.span.end),
            JSXElementName::MemberExpression(m) => self.jsx_member(m),
        }
    }

    fn jsx_member(&mut self, m: &JSXMemberExpression) {
        self.open("PropertyAccessExpression", m.span.start);
        match &m.object {
            JSXMemberExpressionObject::IdentifierReference(i) => {
                self.leaf("Identifier", i.span.start, i.span.end)
            }
            JSXMemberExpressionObject::ThisExpression(t) => {
                self.leaf("ThisKeyword", t.span.start, t.span.end)
            }
            JSXMemberExpressionObject::MemberExpression(inner) => self.jsx_member(inner),
        }
        self.leaf("Identifier", m.property.span.start, m.property.span.end);
        self.close(m.span.end);
    }

    fn jsx_expression(&mut self, c: &JSXExpressionContainer) {
        self.open("JsxExpression", c.span.start);
        if let Some(x) = c.expression.as_expression() {
            self.expression(x);
        }
        self.close(c.span.end);
    }

    fn jsx_children(&mut self, children: &[JSXChild], lo: u32, hi: u32) {
        self.open("SyntaxList", lo);
        for child in children {
            match child {
                JSXChild::Text(t) => self.leaf("JsxText", t.span.start, t.span.end),
                JSXChild::Element(e) => self.jsx_element(e),
                JSXChild::Fragment(f) => self.jsx_fragment(f),
                JSXChild::ExpressionContainer(c) => self.jsx_expression(c),
                JSXChild::Spread(s) => {
                    self.open("JsxExpression", s.span.start);
                    self.expression(&s.expression);
                    self.close(s.span.end);
                }
            }
        }
        self.close(hi);
    }

    fn jsx_fragment(&mut self, f: &JSXFragment) {
        let (start, end) = (f.span.start, f.span.end);
        self.open("JsxFragment", start);
        let (o, c) = (&f.opening_fragment, &f.closing_fragment);
        self.open("JsxOpeningFragment", o.span.start);
        self.close(o.span.end);
        self.jsx_children(&f.children, o.span.end, c.span.start);
        self.open("JsxClosingFragment", c.span.start);
        self.close(c.span.end);
        self.close(end);
    }

    // ---- types -----------------------------------------------------------------------------

    fn ts_type(&mut self, t: &TSType) {
        if self.err.is_some() {
            return;
        }
        let span = t.span();
        let (start, end) = (span.start, span.end);
        let keyword = |k: &'static str| -> Option<&'static str> { Some(k) };
        let simple = match t {
            TSType::TSAnyKeyword(_) => keyword("AnyKeyword"),
            TSType::TSBigIntKeyword(_) => keyword("BigIntKeyword"),
            TSType::TSBooleanKeyword(_) => keyword("BooleanKeyword"),
            TSType::TSIntrinsicKeyword(_) => keyword("IntrinsicKeyword"),
            TSType::TSNeverKeyword(_) => keyword("NeverKeyword"),
            TSType::TSNumberKeyword(_) => keyword("NumberKeyword"),
            TSType::TSObjectKeyword(_) => keyword("ObjectKeyword"),
            TSType::TSStringKeyword(_) => keyword("StringKeyword"),
            TSType::TSSymbolKeyword(_) => keyword("SymbolKeyword"),
            TSType::TSUndefinedKeyword(_) => keyword("UndefinedKeyword"),
            TSType::TSUnknownKeyword(_) => keyword("UnknownKeyword"),
            TSType::TSVoidKeyword(_) => keyword("VoidKeyword"),
            _ => None,
        };
        if let Some(kind) = simple {
            self.leaf(kind, start, end);
            return;
        }
        match t {
            TSType::TSThisType(_) => {
                // Not a token: its one child is the `this` keyword, scanned.
                self.open("ThisType", start);
                self.close(end);
            }
            TSType::TSNullKeyword(_) => {
                self.open("LiteralType", start);
                self.leaf("NullKeyword", start, end);
                self.close(end);
            }
            TSType::TSTypeReference(r) => {
                self.open("TypeReference", start);
                self.type_name(&r.type_name);
                if let Some(ta) = &r.type_arguments {
                    self.type_arguments(ta);
                }
                self.close(end);
            }
            TSType::TSUnionType(u) => self.type_list("UnionType", start, end, &u.types),
            TSType::TSIntersectionType(u) => {
                self.type_list("IntersectionType", start, end, &u.types)
            }
            TSType::TSArrayType(a) => {
                self.open("ArrayType", start);
                self.ts_type(&a.element_type);
                self.close(end);
            }
            TSType::TSParenthesizedType(p) => {
                self.open("ParenthesizedType", start);
                self.ts_type(&p.type_annotation);
                self.close(end);
            }
            TSType::TSIndexedAccessType(i) => {
                self.open("IndexedAccessType", start);
                self.ts_type(&i.object_type);
                self.ts_type(&i.index_type);
                self.close(end);
            }
            TSType::TSTypeOperatorType(o) => {
                self.open("TypeOperator", start);
                self.ts_type(&o.type_annotation);
                self.close(end);
            }
            TSType::TSTypeQuery(q) => self.type_query(q, start, end),
            TSType::TSLiteralType(l) => self.literal_type(l, start, end),
            TSType::TSTemplateLiteralType(t) => {
                if t.types.is_empty() {
                    self.open("LiteralType", start);
                    self.leaf("NoSubstitutionTemplateLiteral", start, end);
                    self.close(end);
                } else {
                    self.open("TemplateLiteralType", start);
                    self.template_parts(
                        start,
                        end,
                        &t.quasis,
                        t.types.iter().map(Part::Type).collect(),
                    );
                    self.close(end);
                }
            }
            TSType::TSTupleType(tu) => {
                self.open("TupleType", start);
                self.open("SyntaxList", start + 1);
                for el in &tu.element_types {
                    self.tuple_element(el);
                }
                self.close(end - 1);
                self.close(end);
            }
            TSType::TSNamedTupleMember(m) => {
                self.open_documented("NamedTupleMember", start, end, Docs::Leading);
                self.leaf("Identifier", m.label.span.start, m.label.span.end);
                self.tuple_element(&m.element_type);
                self.close(end);
            }
            TSType::TSFunctionType(f) => {
                self.open_documented("FunctionType", start, end, Docs::Leading);
                self.signature(
                    f.type_parameters.as_deref(),
                    f.this_param.as_deref(),
                    &f.params,
                    Some(&f.return_type),
                );
                self.close(end);
            }
            TSType::TSConstructorType(f) => {
                self.open_documented("ConstructorType", start, end, Docs::Leading);
                if f.r#abstract {
                    self.modifier_list(start, &["AbstractKeyword"]);
                }
                self.signature(
                    f.type_parameters.as_deref(),
                    None,
                    &f.params,
                    Some(&f.return_type),
                );
                self.close(end);
            }
            TSType::TSConditionalType(c) => {
                self.open("ConditionalType", start);
                self.ts_type(&c.check_type);
                self.ts_type(&c.extends_type);
                self.ts_type(&c.true_type);
                self.ts_type(&c.false_type);
                self.close(end);
            }
            TSType::TSInferType(i) => {
                self.open("InferType", start);
                let p = &i.type_parameter;
                self.open("TypeParameter", p.span.start);
                self.leaf("Identifier", p.name.span.start, p.name.span.end);
                if let Some(c) = &p.constraint {
                    self.ts_type(c);
                }
                self.close(p.span.end);
                self.close(end);
            }
            TSType::TSTypeLiteral(l) => {
                self.open("TypeLiteral", start);
                let children: Vec<(u32, u32)> = l
                    .members
                    .iter()
                    .map(|m| (m.span().start, m.span().end))
                    .collect();
                self.open_container_list(start + 1, &children);
                for m in &l.members {
                    self.signature_member(m);
                }
                self.close(end - 1);
                self.close(end);
            }
            TSType::TSTypePredicate(p) => self.type_predicate(p, start, end),
            TSType::TSMappedType(m) => self.mapped_type(m, start, end),
            TSType::TSImportType(i) => {
                self.open("ImportType", start);
                self.import_type_parts(i);
                self.close(end);
            }
            // JSDoc's `?T`, `T?`, `!T`, `T!` and `?` inside a JSDoc type: their `?` or `!` a token.
            TSType::JSDocNullableType(n) if self.in_jsdoc_type => {
                self.open("JSDocNullableType", start);
                self.ts_type(&n.type_annotation);
                self.close(end);
            }
            TSType::JSDocNonNullableType(n) if self.in_jsdoc_type => {
                self.open("JSDocNonNullableType", start);
                self.ts_type(&n.type_annotation);
                self.close(end);
            }
            TSType::JSDocUnknownType(_) if self.in_jsdoc_type => {
                self.open("JSDocUnknownType", start);
                self.close(end);
            }
            _ => self.fail("a type kind this engine does not rebuild"),
        }
    }

    /// `typeof x` (`TypeQuery`), or `typeof import('x').Y`, which is one `ImportType` in TypeScript.
    fn type_query(&mut self, q: &TSTypeQuery, start: u32, end: u32) {
        if let TSTypeQueryExprName::TSImportType(i) = &q.expr_name {
            // `typeof import('x').Y` is one `ImportType` in TypeScript.
            self.open("ImportType", start);
            self.import_type_parts(i);
            if let Some(ta) = &q.type_arguments {
                self.type_arguments(ta);
            }
            self.close(end);
            return;
        }
        self.open("TypeQuery", start);
        if let Some(n) = q.expr_name.as_ts_type_name() {
            self.type_name(n);
        }
        if let Some(ta) = &q.type_arguments {
            self.type_arguments(ta);
        }
        self.close(end);
    }

    /// A literal type: the literal (a keyword, a number, a string, a template, a negative number).
    fn literal_type(&mut self, l: &TSLiteralType, start: u32, end: u32) {
        self.open("LiteralType", start);
        match &l.literal {
            TSLiteral::BooleanLiteral(b) => self.leaf(
                if b.value {
                    "TrueKeyword"
                } else {
                    "FalseKeyword"
                },
                b.span.start,
                b.span.end,
            ),
            TSLiteral::NumericLiteral(n) => self.leaf("NumericLiteral", n.span.start, n.span.end),
            TSLiteral::BigIntLiteral(n) => self.leaf("BigIntLiteral", n.span.start, n.span.end),
            TSLiteral::StringLiteral(s) => self.leaf("StringLiteral", s.span.start, s.span.end),
            TSLiteral::TemplateLiteral(t) => self.template(t),
            TSLiteral::UnaryExpression(u) => {
                self.open("PrefixUnaryExpression", u.span.start);
                self.expression(&u.argument);
                self.close(u.span.end);
            }
        }
        self.close(end);
    }

    /// `x is T`, `this is T`, `asserts x`.
    fn type_predicate(&mut self, p: &TSTypePredicate, start: u32, end: u32) {
        self.open("TypePredicate", start);
        match &p.parameter_name {
            TSTypePredicateName::Identifier(i) => self.leaf("Identifier", i.span.start, i.span.end),
            TSTypePredicateName::This(t) => {
                self.open("ThisType", t.span.start);
                self.close(t.span.end);
            }
        }
        if let Some(a) = &p.type_annotation {
            self.ts_type(&a.type_annotation);
        }
        self.close(end);
    }

    /// `{ readonly [K in T as N]?: V }`, its modifiers' tokens where they are signed.
    fn mapped_type(&mut self, m: &TSMappedType, start: u32, end: u32) {
        self.open("MappedType", start);
        if let Some(TSMappedTypeModifierOperator::Plus | TSMappedTypeModifierOperator::Minus) =
            m.readonly
        {
            let t = self.token(start + 1);
            if let Ok((k, s, e)) = t {
                self.leaf(k, s, e);
            }
        } else if m.readonly.is_some() {
            let s = self.find(start + 1, "ReadonlyKeyword");
            self.leaf("ReadonlyKeyword", s, s + 8);
        }
        let bracket = self.find(start + 1, "OpenBracketToken");
        let constraint_end = m.constraint.span().end;
        self.open("TypeParameter", self.skip_trivia(bracket + 1));
        self.leaf("Identifier", m.key.span.start, m.key.span.end);
        self.ts_type(&m.constraint);
        self.close(constraint_end);
        if let Some(n) = &m.name_type {
            self.ts_type(n);
        }
        let close = self.find(
            m.name_type
                .as_ref()
                .map_or(constraint_end, |n| n.span().end),
            "CloseBracketToken",
        );
        match m.optional {
            Some(TSMappedTypeModifierOperator::Plus | TSMappedTypeModifierOperator::Minus) => {
                if let Ok((k, s, e)) = self.token(close + 1) {
                    self.leaf(k, s, e);
                }
            }
            Some(_) => {
                let q = self.find(close + 1, "QuestionToken");
                self.leaf("QuestionToken", q, q + 1);
            }
            None => {}
        }
        let mut after = close + 1;
        if let Some(t) = &m.type_annotation {
            self.ts_type(t);
            after = t.span().end;
        }
        // The members TypeScript parses for error recovery: always a list, here empty.
        let list = self.pos_before(end - 1).max(after);
        self.open("SyntaxList", list);
        self.close(list);
        self.close(end);
    }

    fn tuple_element(&mut self, el: &TSTupleElement) {
        match el {
            TSTupleElement::TSOptionalType(o) => {
                self.open("OptionalType", o.span.start);
                self.ts_type(&o.type_annotation);
                self.close(o.span.end);
            }
            // `...name: T[]`: a named member with its `...`, not a rest type.
            TSTupleElement::TSRestType(r)
                if matches!(r.type_annotation, TSType::TSNamedTupleMember(_)) =>
            {
                if let TSType::TSNamedTupleMember(m) = &r.type_annotation {
                    self.open_documented(
                        "NamedTupleMember",
                        r.span.start,
                        r.span.end,
                        Docs::Leading,
                    );
                    self.leaf("Identifier", m.label.span.start, m.label.span.end);
                    self.tuple_element(&m.element_type);
                    self.close(r.span.end);
                }
            }
            TSTupleElement::TSRestType(r) => {
                self.open("RestType", r.span.start);
                self.ts_type(&r.type_annotation);
                self.close(r.span.end);
            }
            other => {
                if let Some(t) = other.as_ts_type() {
                    self.ts_type(t);
                }
            }
        }
    }

    fn signature_member(&mut self, m: &TSSignature) {
        let span = m.span();
        let (start, end) = (span.start, span.end);
        match m {
            TSSignature::TSPropertySignature(p) => {
                self.open_documented("PropertySignature", start, end, Docs::Leading);
                if p.readonly {
                    self.modifier_list(start, &["ReadonlyKeyword"]);
                }
                self.property_key(&p.key, start);
                if let Some(t) = &p.type_annotation {
                    self.ts_type(&t.type_annotation);
                }
                self.close(end);
            }
            TSSignature::TSMethodSignature(p) => {
                // An accessor's is a class's accessor with no body (`parseAccessorDeclaration`), its
                // `get` or `set` a token.
                let kind = match p.kind {
                    TSMethodSignatureKind::Method => "MethodSignature",
                    TSMethodSignatureKind::Get => "GetAccessor",
                    TSMethodSignatureKind::Set => "SetAccessor",
                };
                self.open_documented(kind, start, end, Docs::Leading);
                self.property_key(&p.key, start);
                self.signature(
                    p.type_parameters.as_deref(),
                    p.this_param.as_deref(),
                    &p.params,
                    p.return_type.as_deref(),
                );
                self.close(end);
            }
            TSSignature::TSCallSignatureDeclaration(c) => {
                self.open_documented("CallSignature", start, end, Docs::Leading);
                self.signature(
                    c.type_parameters.as_deref(),
                    c.this_param.as_deref(),
                    &c.params,
                    c.return_type.as_deref(),
                );
                self.close(end);
            }
            TSSignature::TSIndexSignature(i) => self.index_signature(i, start, end),
            // `new <T>(…): R`: the keyword, then a call signature's parts.
            TSSignature::TSConstructSignatureDeclaration(c) => {
                self.open_documented("ConstructSignature", start, end, Docs::Leading);
                self.signature(
                    c.type_parameters.as_deref(),
                    None,
                    &c.params,
                    c.return_type.as_deref(),
                );
                self.close(end);
            }
        }
    }

    fn index_signature(&mut self, i: &TSIndexSignature, start: u32, end: u32) {
        self.open_documented("IndexSignature", start, end, Docs::Leading);
        let bracket = self.find(start, "OpenBracketToken");
        self.modifiers(start, &[], bracket);
        let p = &i.parameter;
        self.open("SyntaxList", bracket + 1);
        self.open("Parameter", p.span.start);
        let name_end = p.span.start + p.name.len() as u32;
        self.leaf("Identifier", p.span.start, name_end);
        self.ts_type(&p.type_annotation.type_annotation);
        self.close(p.span.end);
        self.close(p.span.end);
        self.ts_type(&i.type_annotation.type_annotation);
        self.close(end);
    }

    fn type_list(&mut self, kind: &'static str, start: u32, end: u32, types: &[TSType]) {
        self.open(kind, start);
        self.open("SyntaxList", start);
        for t in types {
            self.ts_type(t);
        }
        self.close(end);
        self.close(end);
    }

    fn import_type_parts(&mut self, i: &TSImportType) {
        self.open("LiteralType", i.source.span.start);
        self.leaf("StringLiteral", i.source.span.start, i.source.span.end);
        self.close(i.source.span.end);
        if let Some(o) = &i.options {
            self.object(o);
        }
        if let Some(q) = &i.qualifier {
            self.import_qualifier(q);
        }
        if let Some(ta) = &i.type_arguments {
            self.type_arguments(ta);
        }
    }

    fn import_qualifier(&mut self, q: &TSImportTypeQualifier) {
        match q {
            TSImportTypeQualifier::Identifier(i) => {
                self.leaf("Identifier", i.span.start, i.span.end)
            }
            TSImportTypeQualifier::QualifiedName(n) => {
                self.open("QualifiedName", n.span.start);
                self.import_qualifier(&n.left);
                self.leaf("Identifier", n.right.span.start, n.right.span.end);
                self.close(n.span.end);
            }
        }
    }

    fn type_name(&mut self, n: &TSTypeName) {
        match n {
            TSTypeName::IdentifierReference(i) => self.leaf("Identifier", i.span.start, i.span.end),
            // `typeof this.x`: TypeScript reads an entity name, reserved words allowed, so `this`
            // is an identifier there (`parseEntityName(true)`).
            TSTypeName::ThisExpression(t) => self.leaf("Identifier", t.span.start, t.span.end),
            TSTypeName::QualifiedName(q) => {
                self.open("QualifiedName", q.span.start);
                self.type_name(&q.left);
                self.leaf("Identifier", q.right.span.start, q.right.span.end);
                self.close(q.span.end);
            }
        }
    }
}

enum Part<'x, 'a> {
    Expression(&'x Expression<'a>),
    Type(&'x TSType<'a>),
}
