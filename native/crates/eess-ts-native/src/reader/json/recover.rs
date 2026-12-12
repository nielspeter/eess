//! TypeScript's `parseJsonText` over a text that is not one value (finding 5772): several values
//! become one `ArrayLiteralExpression` of them, with no brackets; a value with a syntax error keeps
//! every node TypeScript parsed of it. Mirrored here over the text's tokens, as the edits that make
//! the text one value the TypeScript parser reads without an error: what TypeScript finds missing
//! is inserted where its node starts or ends (a `{`, `}`, `]`, `,`, `:`, an empty name for a
//! missing value), and what it skips is blanked. A value is any expression
//! (`parseAssignmentExpressionOrHigher`: an operator, a call, a parenthesis, a function, finding
//! 5861), read whole where it goes on past JSON's own forms; a spread and a computed name too; a
//! method or an accessor whole (finding 5869); a `/` as TypeScript's parser rescans it, a regular
//! expression where a value starts; a template with its substitutions; a call's arguments with the
//! list's recovery. Not mirrored, `None` (finding 5884): a name marked `?` or `!`, a shorthand with
//! an initializer, an escape in a name, and an expression TypeScript recovers inside otherwise.

/// The text as TypeScript reads it, and where it differs from the file's.
pub struct Recovered {
    /// The file's text, blanked where TypeScript skips a token, with the insertions.
    pub text: String,
    /// Each insertion: its offset in the file's text and its length, in order.
    pub inserted: Vec<(u32, u32)>,
    /// [`Recovered::text`] with the skipped tokens written back: the recovered text's offsets,
    /// every token of the file at its place (what ts-morph's `getChildren()` scans between
    /// children), and the insertions (finding 5860).
    pub restored: String,
    /// The file's offsets of the `:` inserted for a shorthand's `=` (finding 5884).
    pub shorthand: Vec<u32>,
    /// A shorthand's name's end and its marks' end (`{ a? }`), in the file's offsets: TypeScript's
    /// node ends after them, oxc's at the name (finding 5884).
    pub marked: Vec<(u32, u32)>,
}

impl Recovered {
    /// The offset in the file's text of an offset in the recovered text: one inside an insertion
    /// is where the insertion stands.
    pub fn original(&self, offset: u32) -> u32 {
        let mut shift = 0;
        for &(at, length) in &self.inserted {
            if offset < at + shift {
                break;
            }
            if offset < at + shift + length {
                return at;
            }
            shift += length;
        }
        offset - shift
    }

    /// The insertion an offset in the recovered text lies in (`inside`) or ends at: its offset in
    /// the file's text.
    pub fn insertion(&self, offset: u32, inside: bool) -> Option<u32> {
        let mut shift = 0;
        for &(at, length) in &self.inserted {
            let (from, to) = (at + shift, at + shift + length);
            if (inside && from <= offset && offset < to) || (!inside && offset == to) {
                return Some(at);
            }
            if offset < from {
                break;
            }
            shift += length;
        }
        None
    }

    /// Whether the text is read as written: nothing inserted, nothing skipped.
    pub fn as_written(&self) -> bool {
        self.inserted.is_empty() && self.restored == self.text
    }
}

/// The text recovered as `parseJsonText` reads it, or `None` where it holds no value (TypeScript
/// reads no statement) or a token this mirror does not follow.
pub fn recover(source: &str) -> Option<Recovered> {
    let tokens = tokens(source)?;
    let mut parser = Recover {
        source,
        tokens,
        at: 0,
        prev_end: 0,
        lists: Vec::new(),
        edits: Vec::new(),
        blanks: Vec::new(),
        shorthand: Vec::new(),
        marked: Vec::new(),
    };
    // Several values or one, TypeScript reads them alike: one array of several (finding 5859).
    parser.values()?;
    Some(parser.into_recovered())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tok {
    OpenBrace,
    CloseBrace,
    OpenBracket,
    CloseBracket,
    OpenParen,
    CloseParen,
    Comma,
    Colon,
    Minus,
    /// `...`.
    Spread,
    /// Any other punctuation or operator: its text tells which.
    Punct,
    Str,
    Num,
    /// `true`, `false` or `null`.
    Literal,
    /// A word that is not reserved: a name.
    Ident,
    /// A reserved word other than `true`, `false` and `null`.
    Keyword,
    /// A template literal, its substitutions in it.
    Template,
    /// A regular expression: where a value starts, TypeScript rescans a `/` as one.
    Regex,
    Eof,
}

#[derive(Clone, Copy)]
struct Token {
    kind: Tok,
    start: u32,
    end: u32,
}

const RESERVED: &[&str] = &[
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "new",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
];

/// The reserved words an expression starts with (`isStartOfExpression`): the binary operators among
/// them by TypeScript's error tolerance.
const EXPRESSION_KEYWORDS: &[&str] = &[
    "this",
    "super",
    "function",
    "class",
    "new",
    "delete",
    "typeof",
    "void",
    "import",
    "in",
    "instanceof",
];

/// Words that, before a property's name, TypeScript reads as a modifier or an accessor's keyword.
const MODIFIERS: &[&str] = &[
    "get",
    "set",
    "async",
    "static",
    "public",
    "private",
    "protected",
    "readonly",
    "abstract",
    "declare",
    "override",
    "accessor",
];

/// Words that continue an expression after a value (`x as T`).
const CONTINUING: &[&str] = &["as", "satisfies", "in", "instanceof"];

/// TypeScript's punctuation, the longest first. `>` is always one token: the parser rescans it.
/// `/` is not here: whether it divides or opens a regular expression is told by what precedes it
/// ([`tokens`]) and where the parser reads it ([`Recover::regex`]).
const PUNCTUATORS: &[&str] = &[
    "...", "===", "!==", "**=", "<<=", "&&=", "||=", "??=", "=>", "==", "!=", "<=", "&&", "||",
    "??", "?.", "++", "--", "+=", "-=", "*=", "%=", "&=", "|=", "^=", "**", "<<", "(", ")", "{",
    "}", "[", "]", ";", ",", ":", "?", ".", "~", "!", "<", ">", "=", "+", "-", "*", "%", "&", "|",
    "^", "@", "#",
];

/// The operators an expression may start with (`isStartOfExpression`): the unary ones, and the
/// binary ones by TypeScript's error tolerance.
const STARTING: &[&str] = &[
    "+", "~", "!", "++", "--", "<", "@", "#", "*", "%", "**", "<<", ">", "<=", "==", "!=", "===",
    "!==", "&", "^", "|", "&&", "||", "??", "/", "/=",
];

fn word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$' || byte >= 0x80
}

/// The text's tokens, ending with the end of the file; `None` at a token this mirror does not
/// scan (an escape in a name, a string, template or regular expression that does not close).
fn tokens(source: &str) -> Option<Vec<Token>> {
    tokens_from(source, 0, None)
}

/// Whether a token ends an operand: a `/` after it divides.
fn ends_operand(source: &str, token: Token) -> bool {
    match token.kind {
        Tok::Str
        | Tok::Num
        | Tok::Literal
        | Tok::Ident
        | Tok::Template
        | Tok::Regex
        | Tok::CloseParen
        | Tok::CloseBracket
        | Tok::CloseBrace => true,
        Tok::Keyword => matches!(
            &source[token.start as usize..token.end as usize],
            "this" | "super"
        ),
        _ => false,
    }
}

/// [`tokens`] from `from`, after the token `before`: a `/` opens a regular expression where no
/// operand ends before it.
fn tokens_from(source: &str, from: usize, before: Option<Token>) -> Option<Vec<Token>> {
    let bytes = source.as_bytes();
    let mut out: Vec<Token> = Vec::new();
    let mut i = from;
    while i < bytes.len() {
        let byte = bytes[i];
        let start = i;
        if let Some(c) = source[i..].chars().next()
            && (c.is_whitespace() || c == '\u{feff}')
        {
            i += c.len_utf8();
            continue;
        }
        let kind = match byte {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                i = source[i..]
                    .find(['\n', '\r', '\u{2028}', '\u{2029}'])
                    .map_or(bytes.len(), |n| i + n);
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i = i + 2 + source[i + 2..].find("*/")? + 2;
                continue;
            }
            b'/' => {
                let previous = out.last().copied().or(before);
                if previous.is_some_and(|t| ends_operand(source, t)) {
                    i += if bytes.get(i + 1) == Some(&b'=') {
                        2
                    } else {
                        1
                    };
                    Tok::Punct
                } else {
                    i = super::super::tsx_mask::literal_end(source, i, true).0;
                    Tok::Regex
                }
            }
            b'"' | b'\'' => {
                i = super::super::tsx_mask::literal_end(source, i, false).0;
                Tok::Str
            }
            b'`' => {
                // A template that does not close runs to the end of the text, as TypeScript's
                // scanner reads it (finding 5884).
                i = template_end(bytes, i).or_else(|| {
                    let (end, open) = super::super::tsx_mask::literal_end(source, i, false);
                    open.then_some(end)
                })?;
                Tok::Template
            }
            b'0'..=b'9' => {
                i = number_end(bytes, i);
                Tok::Num
            }
            b'.' if bytes.get(i + 1).is_some_and(u8::is_ascii_digit) => {
                i = number_end(bytes, i);
                Tok::Num
            }
            // A name, its escapes read (finding 5884).
            _ if word_byte(byte) || byte == b'\\' => {
                i = super::super::tsx_mask::name_end(source, i)?;
                match &source[start..i] {
                    "true" | "false" | "null" => Tok::Literal,
                    word if RESERVED.contains(&word) => Tok::Keyword,
                    _ => Tok::Ident,
                }
            }
            _ => {
                let rest = &source[i..];
                let mut text = *PUNCTUATORS.iter().find(|p| rest.starts_with(**p))?;
                // `?.5` is a `?` and a number.
                if text == "?." && bytes.get(i + 2).is_some_and(u8::is_ascii_digit) {
                    text = "?";
                }
                i += text.len();
                match text {
                    "{" => Tok::OpenBrace,
                    "}" => Tok::CloseBrace,
                    "[" => Tok::OpenBracket,
                    "]" => Tok::CloseBracket,
                    "(" => Tok::OpenParen,
                    ")" => Tok::CloseParen,
                    "," => Tok::Comma,
                    ":" => Tok::Colon,
                    "-" => Tok::Minus,
                    "..." => Tok::Spread,
                    _ => Tok::Punct,
                }
            }
        };
        out.push(token(kind, start, i)?);
    }
    out.push(token(Tok::Eof, bytes.len(), bytes.len())?);
    Some(out)
}

fn token(kind: Tok, start: usize, end: usize) -> Option<Token> {
    Some(Token {
        kind,
        start: u32::try_from(start).ok()?,
        end: u32::try_from(end).ok()?,
    })
}

/// The end of the string opening at `i`; `None` where it does not close on its line.
fn string_end(bytes: &[u8], i: usize) -> Option<usize> {
    let quote = bytes[i];
    let mut j = i + 1;
    while j < bytes.len() {
        match bytes[j] {
            b'\\' => j += 2,
            b'\n' | b'\r' => return None,
            byte if byte == quote => return Some(j + 1),
            _ => j += 1,
        }
    }
    None
}

/// The end of the template opening at `i`, each substitution read to its `}`; `None` where it
/// does not close.
fn template_end(bytes: &[u8], i: usize) -> Option<usize> {
    let mut j = i + 1;
    while j < bytes.len() {
        match bytes[j] {
            b'\\' => j += 2,
            b'`' => return Some(j + 1),
            b'$' if bytes.get(j + 1) == Some(&b'{') => j = substitution_end(bytes, j + 2)?,
            _ => j += 1,
        }
    }
    None
}

/// Just after the `}` that closes a template's substitution opening before `i`: its strings,
/// templates, comments and regular expressions read whole, its braces counted.
fn substitution_end(bytes: &[u8], mut i: usize) -> Option<usize> {
    let mut depth = 0usize;
    // Whether an operand ends before `i`: a `/` there divides.
    let mut operand = false;
    while i < bytes.len() {
        let byte = bytes[i];
        match byte {
            b'}' if depth == 0 => return Some(i + 1),
            b'}' => {
                depth -= 1;
                operand = true;
                i += 1;
            }
            b'{' => {
                depth += 1;
                operand = false;
                i += 1;
            }
            b'"' | b'\'' => {
                i = string_end(bytes, i)?;
                operand = true;
            }
            b'`' => {
                i = template_end(bytes, i)?;
                operand = true;
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && !matches!(bytes[i], b'\n' | b'\r') {
                    i += 1;
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i = i + 2 + bytes[i + 2..].windows(2).position(|w| w == b"*/")? + 2;
            }
            b'/' if !operand => {
                i = regex_end(bytes, i)?;
                operand = true;
            }
            _ if byte.is_ascii_whitespace() => i += 1,
            _ => {
                operand = word_byte(byte) || matches!(byte, b')' | b']');
                i += 1;
            }
        }
    }
    None
}

/// The end of the regular expression opening at `i`, its flags read; `None` where it does not
/// close on its line.
fn regex_end(bytes: &[u8], i: usize) -> Option<usize> {
    let mut j = i + 1;
    let mut class = false;
    while j < bytes.len() {
        match bytes[j] {
            b'\\' => j += 2,
            b'\n' | b'\r' => return None,
            b'[' => {
                class = true;
                j += 1;
            }
            b']' => {
                class = false;
                j += 1;
            }
            b'/' if !class => {
                j += 1;
                while j < bytes.len() && word_byte(bytes[j]) {
                    j += 1;
                }
                return Some(j);
            }
            _ => j += 1,
        }
    }
    None
}

/// The end of the number opening at `i`: its digits, letters, dots and an exponent's sign.
fn number_end(bytes: &[u8], i: usize) -> usize {
    let mut j = i + 1;
    let hex = bytes[i] == b'0' && matches!(bytes.get(j), Some(b'x' | b'X'));
    while j < bytes.len() {
        let byte = bytes[j];
        let sign = matches!(byte, b'+' | b'-') && !hex && matches!(bytes[j - 1], b'e' | b'E');
        if !(byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'.' || sign) {
            break;
        }
        j += 1;
    }
    j
}

/// Whether TypeScript parses `text` as one expression without an error (`parseExpression`).
fn one_expression(text: &str) -> bool {
    use oxc_allocator::Allocator;
    use oxc_ast::ast::Statement;
    let allocator = Allocator::default();
    let wrapped = format!("({text}\n)");
    let parsed = oxc_parser::Parser::new(&allocator, &wrapped, oxc_span::SourceType::ts()).parse();
    !parsed.fatal_error
        && parsed.diagnostics.is_empty()
        && matches!(
            parsed.program.body.as_slice(),
            [Statement::ExpressionStatement(_)]
        )
}

/// The list a token is read in: `ParsingContext.ObjectLiteralMembers`, `ArrayLiteralMembers` or
/// `ArgumentExpressions`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum List {
    Object,
    Array,
    Arguments,
}

struct Recover<'s> {
    source: &'s str,
    tokens: Vec<Token>,
    at: usize,
    /// Where the last token read or skipped ends: where a node ends, and where a missing one stands.
    prev_end: u32,
    /// The lists being read, outermost first.
    lists: Vec<List>,
    /// Each insertion of one character: its offset, `0` to come first there, and the character.
    edits: Vec<(u32, u8, char)>,
    blanks: Vec<(u32, u32)>,
    /// Where a shorthand's `=` is read as a `:`.
    shorthand: Vec<u32>,
    /// A shorthand's name's end, and where the marks after it end.
    marked: Vec<(u32, u32)>,
}

impl Recover<'_> {
    fn tok(&self) -> Token {
        self.tokens[self.at.min(self.tokens.len() - 1)]
    }
    fn kind_at(&self, ahead: usize) -> Tok {
        self.tokens
            .get(self.at + ahead)
            .map_or(Tok::Eof, |t| t.kind)
    }
    fn text(&self, token: Token) -> &str {
        &self.source[token.start as usize..token.end as usize]
    }
    /// Whether the current token is punctuation of one of these texts.
    fn punct(&self, texts: &[&str]) -> bool {
        let token = self.tok();
        token.kind == Tok::Punct && texts.contains(&self.text(token))
    }
    /// The current token read: an unterminated string or regular expression closed where
    /// TypeScript's scanner ends it (finding 5884), for oxc to read it as one.
    fn bump(&mut self) {
        let token = self.tok();
        if matches!(token.kind, Tok::Str | Tok::Regex | Tok::Template) {
            let regex = token.kind == Tok::Regex;
            let (end, open) =
                super::super::tsx_mask::literal_end(self.source, token.start as usize, regex);
            if open && end == token.end as usize {
                let close = if regex {
                    '/'
                } else {
                    char::from(self.source.as_bytes()[token.start as usize])
                };
                self.insert(u32::try_from(end).unwrap_or(token.end), close);
            }
        }
        self.prev_end = token.end;
        self.at += 1;
    }
    /// A token TypeScript moves past without a node (`nextToken()` in its list recovery).
    fn skip(&mut self) {
        let token = self.tok();
        self.blanks.push((token.start, token.end));
        self.prev_end = token.end;
        self.at += 1;
    }
    fn insert(&mut self, at: u32, text: char) {
        self.edits.push((at, 1, text));
    }

    /// The tokens from the current one on, the current one `first` (ending where it says), the
    /// rest scanned after it.
    fn rescan(&mut self, first: Token) -> Option<()> {
        let rest = tokens_from(self.source, first.end as usize, Some(first))?;
        self.tokens.truncate(self.at);
        self.tokens.push(first);
        self.tokens.extend(rest);
        Some(())
    }

    /// `reScanSlashToken`: where a value starts, a `/` or `/=` opens a regular expression.
    fn regex(&mut self) -> Option<()> {
        let start = self.tok().start;
        let end = super::super::tsx_mask::literal_end(self.source, start as usize, true).0;
        self.rescan(token(Tok::Regex, start as usize, end)?)
    }

    /// Where no value starts, TypeScript's scanner reads a `/` or `/=`, not the regular
    /// expression [`tokens`] took it to open.
    fn slash(&mut self) -> Option<()> {
        let start = self.tok().start as usize;
        let length = if self.source.as_bytes().get(start + 1) == Some(&b'=') {
            2
        } else {
            1
        };
        self.rescan(token(Tok::Punct, start, start + length)?)
    }

    /// `parseJsonText`'s loop: each value by its first token, until the end of the file. Whether
    /// the values are several.
    fn values(&mut self) -> Option<bool> {
        if self.tok().kind == Tok::Eof {
            return None;
        }
        let mut first: Option<u32> = None;
        let mut count = 0;
        while self.tok().kind != Tok::Eof {
            let start = self.tok().start;
            first.get_or_insert(start);
            self.top_value()?;
            count += 1;
            if self.tok().kind != Tok::Eof {
                self.insert(self.prev_end, ',');
            }
        }
        if count > 1 {
            self.edits.push((first?, 0, '['));
            self.insert(self.prev_end, ']');
        }
        Some(count > 1)
    }

    fn top_value(&mut self) -> Option<()> {
        match self.tok().kind {
            Tok::OpenBracket => self.array(),
            Tok::Literal => {
                self.bump();
                Some(())
            }
            Tok::Minus if self.kind_at(1) == Tok::Num && self.kind_at(2) != Tok::Colon => {
                self.bump();
                self.bump();
                // `parsePrefixUnaryExpression`: `-1[0]` reads the element access first.
                let lhs = matches!(
                    self.tok().kind,
                    Tok::OpenBracket | Tok::OpenParen | Tok::Template
                ) || self.punct(&[".", "?.", "!", "++", "--"]);
                (!lhs).then_some(())
            }
            Tok::Num | Tok::Str if self.kind_at(1) != Tok::Colon => {
                self.bump();
                Some(())
            }
            _ => self.object(),
        }
    }

    /// `parseAssignmentExpressionOrHigher`: a missing value is an empty name where the last token
    /// ends; a value of JSON's own forms by its tokens; any other expression as
    /// [`Recover::expression`] reads it.
    fn value(&mut self) -> Option<()> {
        if !self.starts_expression() {
            self.insert(self.prev_end, '_');
            return Some(());
        }
        let mark = (
            self.at,
            self.prev_end,
            self.lists.len(),
            self.edits.len(),
            self.blanks.len(),
        );
        if self.punct(&["/", "/="]) {
            self.regex()?;
        }
        let read = match self.tok().kind {
            Tok::OpenBrace => self.object(),
            Tok::OpenBracket => self.array(),
            // A template whose substitutions TypeScript recovers inside is read as it reads them.
            Tok::Template if !one_expression(self.text(self.tok())) => None,
            Tok::Str | Tok::Num | Tok::Literal | Tok::Ident | Tok::Template | Tok::Regex => {
                self.bump();
                Some(())
            }
            // A `-` with no operand: an empty name after it.
            Tok::Minus if !self.starts_expression_at(1) => {
                self.bump();
                self.insert(self.prev_end, '_');
                Some(())
            }
            Tok::Minus if self.kind_at(1) == Tok::Num => {
                self.bump();
                self.bump();
                Some(())
            }
            _ => None,
        };
        if read.is_some() && !self.continues() {
            return Some(());
        }
        // The expression goes on past JSON's forms: read it whole, from where it starts; else a
        // call TypeScript recovers inside.
        let restore = |this: &mut Self| {
            (this.at, this.prev_end) = (mark.0, mark.1);
            this.lists.truncate(mark.2);
            this.edits.truncate(mark.3);
            this.blanks.truncate(mark.4);
        };
        restore(self);
        if self.expression().is_some() {
            return Some(());
        }
        restore(self);
        if self.call().is_some() {
            return Some(());
        }
        restore(self);
        self.mirrored(false)
    }

    /// A value (or, `member`, an object's member) TypeScript recovers inside, read by the mirror
    /// of its parser (finding 5884): its edits taken, the tokens it read passed.
    fn mirrored(&mut self, member: bool) -> Option<()> {
        use super::super::tsx_mask::{JsonList, json_read};
        let lists: Vec<JsonList> = self
            .lists
            .iter()
            .map(|list| match list {
                List::Object => JsonList::Object,
                List::Array => JsonList::Array,
                List::Arguments => JsonList::Arguments,
            })
            .collect();
        // From where the last token ends: the value's full start, as TypeScript's missing nodes
        // stand there.
        let read = json_read(self.source, self.prev_end as usize, &lists, member)?;
        let end = u32::try_from(read.end).ok()?;
        for (at, text) in read.inserts {
            let at = u32::try_from(at).ok()?;
            for c in text.chars() {
                self.insert(at, c);
            }
        }
        for (start, end) in read.blanks {
            self.blanks
                .push((u32::try_from(start).ok()?, u32::try_from(end).ok()?));
        }
        // The tokens after it as TypeScript's scanner goes on from its end, after an operand.
        let rest = tokens_from(
            self.source,
            end as usize,
            token(Tok::Ident, end as usize, end as usize),
        )?;
        self.tokens.truncate(self.at);
        self.tokens.extend(rest);
        self.prev_end = end;
        Some(())
    }

    /// The tokens from here on where a run of them up to a comma or a closing bracket not its own
    /// can end: at no bracket of its own open.
    fn run_ends(&self) -> Vec<usize> {
        let mut depth = 0u32;
        let mut ends = Vec::new();
        for (i, token) in self.tokens.iter().enumerate().skip(self.at) {
            match token.kind {
                Tok::Eof => break,
                Tok::Comma if depth == 0 => break,
                Tok::OpenBrace | Tok::OpenBracket | Tok::OpenParen => depth += 1,
                Tok::CloseBrace | Tok::CloseBracket | Tok::CloseParen => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                }
                _ => {}
            }
            if depth == 0 {
                ends.push(i);
            }
        }
        ends
    }

    /// An expression whose tokens this mirror does not read one by one: the longest run of tokens
    /// from here, up to a comma or a closing bracket not its own, that TypeScript parses as one
    /// expression without an error, the token after it not going on with it (an `=>` after what
    /// is no arrow's parameters does not, finding 5869). `None` where no run is so: TypeScript
    /// recovers inside the expression.
    fn expression(&mut self) -> Option<()> {
        let start = self.tok().start as usize;
        let end = self
            .run_ends()
            .into_iter()
            .rev()
            .find(|&i| one_expression(&self.source[start..self.tokens[i].end as usize]))?;
        self.at = end + 1;
        self.prev_end = self.tokens[end].end;
        if !self.continues() {
            return Some(());
        }
        let read = &self.source[start..self.prev_end as usize];
        (self.punct(&["=>"]) && !one_expression(&format!("{read} => 0"))).then_some(())
    }

    /// A method, an accessor or a generator in an object (`parseObjectLiteralElement`), read
    /// whole: the longest run of tokens from here, up to a comma or a closing bracket not its
    /// own, that TypeScript parses as one member of an object without an error (finding 5869).
    fn member(&mut self) -> Option<()> {
        let start = self.tok().start as usize;
        let end = self.run_ends().into_iter().rev().find(|&i| {
            one_expression(&format!(
                "{{{}}}",
                &self.source[start..self.tokens[i].end as usize]
            ))
        })?;
        self.at = end + 1;
        self.prev_end = self.tokens[end].end;
        Some(())
    }

    /// A call TypeScript recovers inside (`parseArgumentList`, finding 5869): a name and its
    /// members, `(`, the arguments as a list with its recovery, `)` where it stands or missing;
    /// then nothing that goes on with it.
    fn call(&mut self) -> Option<()> {
        if self.tok().kind != Tok::Ident {
            return None;
        }
        self.bump();
        while self.punct(&["."]) && self.kind_at(1) == Tok::Ident {
            self.bump();
            self.bump();
        }
        if self.tok().kind != Tok::OpenParen {
            return None;
        }
        self.bump();
        self.list(List::Arguments)?;
        self.close(Tok::CloseParen, ')');
        (!self.continues()).then_some(())
    }

    /// Whether the current token goes on with an expression that ends before it.
    fn continues(&self) -> bool {
        let token = self.tok();
        match token.kind {
            Tok::OpenParen | Tok::OpenBracket | Tok::Minus | Tok::Template => true,
            Tok::Punct => !matches!(self.text(token), ";" | "~" | "@" | "#"),
            Tok::Ident | Tok::Keyword => CONTINUING.contains(&self.text(token)),
            _ => false,
        }
    }

    /// `isStartOfExpression`.
    fn starts_expression(&self) -> bool {
        self.starts_expression_at(0)
    }

    fn starts_expression_at(&self, ahead: usize) -> bool {
        let Some(&token) = self.tokens.get(self.at + ahead) else {
            return false;
        };
        match token.kind {
            Tok::OpenBrace
            | Tok::OpenBracket
            | Tok::OpenParen
            | Tok::Str
            | Tok::Num
            | Tok::Literal
            | Tok::Ident
            | Tok::Template
            | Tok::Regex
            | Tok::Minus => true,
            Tok::Keyword => EXPRESSION_KEYWORDS.contains(&self.text(token)),
            Tok::Punct => STARTING.contains(&self.text(token)),
            _ => false,
        }
    }

    /// `parseObjectLiteralExpression`: a missing `{` where the object's first token starts, a
    /// missing `}` where its last ends.
    fn object(&mut self) -> Option<()> {
        if self.tok().kind == Tok::OpenBrace {
            self.bump();
        } else {
            self.insert(self.tok().start, '{');
        }
        self.list(List::Object)?;
        self.close(Tok::CloseBrace, '}');
        Some(())
    }

    fn array(&mut self) -> Option<()> {
        self.bump();
        self.list(List::Array)?;
        self.close(Tok::CloseBracket, ']');
        Some(())
    }

    /// `parseExpectedMatchingBrackets`.
    fn close(&mut self, kind: Tok, text: char) {
        if self.tok().kind == kind {
            self.bump();
        } else {
            self.insert(self.prev_end, text);
        }
    }

    /// `parseDelimitedList` with its recovery: a missing comma, and a token no list here takes
    /// skipped.
    fn list(&mut self, list: List) -> Option<()> {
        self.lists.push(list);
        loop {
            // A regular expression where no value starts is a `/` to TypeScript's scanner.
            if self.tok().kind == Tok::Regex && !self.is_element(list) {
                self.slash()?;
            }
            if self.is_element(list) {
                // Progress is told by where the last token read ends: the mirror (finding 5884)
                // rescans the tokens after what it read.
                let before = self.prev_end;
                self.element(list)?;
                if self.tok().kind == Tok::Comma {
                    self.bump();
                    continue;
                }
                if self.is_terminator(list) {
                    break;
                }
                self.insert(self.prev_end, ',');
                if self.prev_end == before {
                    self.skip();
                }
                continue;
            }
            if self.is_terminator(list) {
                break;
            }
            // `abortParsingListOrMoveToNextToken`.
            let taken = self
                .lists
                .iter()
                .any(|&outer| self.is_element(outer) || self.is_terminator(outer));
            if taken {
                break;
            }
            self.skip();
        }
        self.lists.pop();
        Some(())
    }

    /// `isListElement`.
    fn is_element(&self, list: List) -> bool {
        match (list, self.tok().kind) {
            (_, Tok::Spread) | (List::Array, Tok::Comma) => true,
            (List::Object, Tok::OpenBracket) => true,
            (List::Object, Tok::Punct) => self.punct(&["*", "."]),
            (List::Object, kind) => matches!(
                kind,
                Tok::Str | Tok::Num | Tok::Ident | Tok::Keyword | Tok::Literal
            ),
            (List::Array, _) => self.punct(&["."]) || self.starts_expression(),
            (List::Arguments, _) => self.starts_expression(),
        }
    }

    fn is_terminator(&self, list: List) -> bool {
        matches!(
            (list, self.tok().kind),
            (_, Tok::Eof)
                | (List::Object, Tok::CloseBrace)
                | (List::Array, Tok::CloseBracket)
                | (List::Arguments, Tok::CloseParen)
        ) || (list == List::Arguments && self.punct(&[";"]))
    }

    fn element(&mut self, list: List) -> Option<()> {
        match self.tok().kind {
            // `parseSpreadElement`, `SpreadAssignment`.
            Tok::Spread => {
                self.bump();
                return self.value();
            }
            // A comma here is an omitted element, of no token.
            Tok::Comma => return Some(()),
            _ if list != List::Object => return self.value(),
            Tok::OpenBracket => {
                let start = self.at;
                self.computed_name()?;
                if self.tok().kind == Tok::OpenParen || self.punct(&["<"]) {
                    self.at = start;
                    return self.mirrored(true).or_else(|| self.member());
                }
            }
            // A generator method (finding 5869); a `.` (no member) as TypeScript's parser reads it
            // (finding 5884).
            Tok::Punct if self.punct(&["*"]) => {
                return self.mirrored(true).or_else(|| self.member());
            }
            Tok::Punct => return self.mirrored(true),
            _ => {
                let name = self.tok();
                let next = self.kind_at(1);
                // An accessor or a method after a modifier, or a method (finding 5869).
                if (name.kind == Tok::Ident
                    && MODIFIERS.contains(&self.text(name))
                    && !matches!(next, Tok::Colon | Tok::Comma | Tok::CloseBrace | Tok::Eof))
                    || next == Tok::OpenParen
                    || (next == Tok::Punct && self.text(self.tokens[self.at + 1]) == "<")
                {
                    return self.mirrored(true).or_else(|| self.member());
                }
                self.bump();
                // A name marked optional or definite (finding 5884): the marks are the member's
                // tokens to TypeScript and no part of an object to oxc, blanked and scanned back.
                let name_end = self.prev_end;
                if self.punct(&["?"]) {
                    self.skip();
                }
                if self.punct(&["!"]) {
                    self.skip();
                }
                let marks = (name_end, self.prev_end);
                // A method so marked: not mirrored.
                if self.tok().kind == Tok::OpenParen || self.punct(&["<"]) {
                    return None;
                }
                // A shorthand property, and one with an initializer (`{ a = 1 }`, finding 5884):
                // its `=` read as a `:` where TypeScript reads a `ShorthandPropertyAssignment`.
                if name.kind == Tok::Ident && self.tok().kind != Tok::Colon {
                    if !self.punct(&["="]) {
                        if marks.1 > marks.0 {
                            self.marked.push(marks);
                        }
                        return Some(());
                    }
                    let equals = self.tok().start;
                    self.skip();
                    self.insert(equals, ':');
                    self.shorthand.push(equals);
                    return self.value();
                }
            }
        }
        // A computed name marked optional or definite: not mirrored.
        if self.punct(&["?", "!"]) {
            return None;
        }
        if self.tok().kind == Tok::Colon {
            self.bump();
        } else {
            self.insert(self.prev_end, ':');
        }
        self.value()
    }

    /// `parseComputedPropertyName`: `[`, an expression TypeScript parses without an error, `]`.
    fn computed_name(&mut self) -> Option<()> {
        let open = self.at;
        let mut depth = 0u32;
        let mut close = None;
        for (i, token) in self.tokens.iter().enumerate().skip(open) {
            match token.kind {
                Tok::Eof => return None,
                Tok::OpenBrace | Tok::OpenBracket | Tok::OpenParen => depth += 1,
                Tok::CloseBrace | Tok::CloseBracket | Tok::CloseParen => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let close = close?;
        let inner = &self.source[self.tokens[open].end as usize..self.tokens[close].start as usize];
        if self.tokens[close].kind != Tok::CloseBracket || !one_expression(inner) {
            return None;
        }
        self.at = close + 1;
        self.prev_end = self.tokens[close].end;
        Some(())
    }

    fn into_recovered(mut self) -> Recovered {
        self.edits.sort_by_key(|&(at, order, _)| (at, order));
        let mut text = self.source.as_bytes().to_vec();
        for &(start, end) in &self.blanks {
            text[start as usize..end as usize].fill(b' ');
        }
        let with_edits = |text: &[u8]| {
            let mut out = String::with_capacity(text.len() + self.edits.len());
            let mut from = 0usize;
            for &(at, _, piece) in &self.edits {
                out.push_str(&String::from_utf8_lossy(&text[from..at as usize]));
                out.push(piece);
                from = at as usize;
            }
            out.push_str(&String::from_utf8_lossy(&text[from..]));
            out
        };
        let mut inserted: Vec<(u32, u32)> = Vec::new();
        for &(at, _, _) in &self.edits {
            match inserted.last_mut() {
                Some(last) if last.0 == at => last.1 += 1,
                _ => inserted.push((at, 1)),
            }
        }
        Recovered {
            text: with_edits(&text),
            inserted,
            restored: with_edits(self.source.as_bytes()),
            shorthand: self.shorthand,
            marked: self.marked,
        }
    }
}
