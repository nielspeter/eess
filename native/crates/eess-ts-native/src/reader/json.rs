//! A `.json` file of a project as TypeScript reads one (`ScriptKind.JSON`, `parseJsonText`): one
//! statement, an `ExpressionStatement` of the file's value, with every node at its place in the
//! file (finding 5755). The JavaScript parser reads a file that opens with `{` as a block and gives
//! up on its first key: read so, a JSON module held no node, and no body matcher found a property
//! in it.
#![expect(
    clippy::disallowed_types,
    reason = "the one place that parses a file of a project, and hands back why where the parser gives up"
)]
use oxc_allocator::{Allocator, TakeIn};
use oxc_ast::ast::{
    CallExpression, Expression, JSXOpeningElement, NewExpression, Program, Statement,
    TSInstantiationExpression, TaggedTemplateExpression,
};
use oxc_ast_visit::{Visit, VisitMut, walk};
use oxc_parser::{ParseOptions, Parser, ParserReturn};
use oxc_span::{GetSpan, SourceType, Span};

/// Whether TypeScript reads the file at `path` as JSON: its extension, in any case
/// (`getScriptKindFromFileName`).
pub fn is_json(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("json"))
}

/// The source type a file is parsed with: TypeScript for a JSON file (neither JavaScript nor
/// JSX, as `ScriptKind.JSON` is not), else as its extension names, and TypeScript where that names nothing
/// (`ensureScriptKind`); a module by default.
///
/// JavaScript is read with JSX, whatever its extension (`getLanguageVariant`): read as plain JavaScript,
/// a `.js` file stopped the parser at its first tag (bug 1164).
pub fn source_type(path: &str) -> SourceType {
    if is_json(path) {
        return SourceType::ts();
    }
    let kind = by_extension(path).unwrap_or_else(SourceType::ts);
    if kind.is_javascript() {
        kind.with_jsx(true)
    } else {
        kind
    }
}

/// The source type the extension of `path` names, in any case (`getScriptKindFromFileName`).
fn by_extension(path: &str) -> Option<SourceType> {
    let (_, name) = path.rsplit_once('/').unwrap_or(("", path));
    SourceType::from_path(name.to_ascii_lowercase()).ok()
}

/// Whether TypeScript reads the file at `path` as TypeScript or JavaScript, by its extension.
pub fn is_code(path: &str) -> bool {
    !is_json(path) && by_extension(path).is_some()
}

/// Whether the file at `path`, which an import led to, is code or JSON: a stylesheet (`./a.css?raw`) is no
/// source of the project, whatever the parser makes of it. One with no extension is: no import leads to
/// it, so it was named.
pub fn is_source(path: &str) -> bool {
    let (_, name) = path.rsplit_once('/').unwrap_or(("", path));
    is_json(path) || by_extension(path).is_some() || !name.contains('.')
}

/// Why the parser gave up on a file, and where: it hands back a program with nothing in it then, which
/// says of the file what an empty file says. So no caller is handed that program, only this (bugs 1163
/// and 1164: every rule passed over such a file, and nothing said so).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GaveUp {
    /// The parser's own words.
    pub said: String,
    /// The offset in the file, in bytes.
    pub at: u32,
}

impl GaveUp {
    /// The line of `source` it stands on.
    pub fn line(&self, source: &str) -> usize {
        let before = source.get(..self.at as usize).unwrap_or(source);
        before.matches('\n').count() + 1
    }

    /// Why nothing is answered of the file at `path`, for an answer about that file alone.
    pub fn of(&self, path: &str, source: &str) -> String {
        format!(
            "{path}:{}: eess-ts cannot read the file: {}",
            self.line(source),
            self.said
        )
    }
}

/// What the parser made of a file, or why it gave up.
type Read<T> = Result<T, GaveUp>;

/// `parsed`, unless the parser gave up on `source` or left something of it out ([`whole::left_out`]);
/// `words` is as there.
fn read_whole<'a>(
    parsed: ParserReturn<'a>,
    source: &str,
    words: impl FnOnce() -> Vec<whole::Word>,
) -> Read<ParserReturn<'a>> {
    if !parsed.fatal_error {
        return match whole::left_out(&parsed, source, words) {
            Some(gave_up) => Err(gave_up),
            None => Ok(parsed),
        };
    }
    // It gives up where it can go no further, so of what it says the last place is the one.
    let stopped = parsed
        .diagnostics
        .iter()
        .map(|d| (d.labels.first().map_or(0, oxc_span::LabeledSpan::offset), d))
        .max_by_key(|(at, _)| *at);
    Err(GaveUp {
        said: stopped.map_or_else(String::new, |(_, d)| whole::on_one_line(&d.message)),
        at: stopped.map_or(0, |(at, _)| at),
    })
}

/// Why a file in UTF-16 is not read, whose text the engine and the host decode as UTF-8 (`reader::lossy`):
/// both bytes of its mark are then a U+FFFD, and a NUL stands beside each plain letter. TypeScript's compiler
/// decodes it.
fn in_utf_16(source: &str) -> Option<GaveUp> {
    let marked = source.starts_with("\u{fffd}\u{fffd}") && source.contains('\0');
    marked.then(|| GaveUp {
        said: "the file is written in UTF-16, which eess-ts does not read. Save it as UTF-8"
            .to_string(),
        at: 0,
    })
}

/// `source` as the parser is given it. It reads a `#!` line only at the very start and stops at one that
/// follows a byte order mark, where TypeScript has taken the mark off: so the line is given it first, and
/// blanks for the bytes of the mark, every place in the text staying where it is.
fn before_the_mark<'a>(allocator: &'a Allocator, source: &'a str) -> &'a str {
    match source.strip_prefix("\u{feff}#!") {
        Some(rest) => allocator.alloc_str(&format!("#!   {rest}")),
        None => source,
    }
}

mod recover;
mod whole;

/// The file parsed as TypeScript reads it: a JSON file as one value (`parse_value`), any other
/// as a program of its source type; or why the parser gave up on it. The one place a file of a project is
/// parsed: `oxc_parser::Parser` is a disallowed type elsewhere (`clippy.toml`).
pub fn parse<'a>(allocator: &'a Allocator, source: &'a str, path: &str) -> Read<ParserReturn<'a>> {
    if let Some(gave_up) = in_utf_16(source) {
        return Err(gave_up);
    }
    if is_json(path)
        && let Some((parsed, _)) = parse_value(allocator, source, false)
    {
        return Ok(parsed);
    }
    let text = before_the_mark(allocator, source);
    let read = |kind| {
        let parsed = Parser::new(allocator, text, kind).parse();
        let mut parsed = read_whole(parsed, source, || {
            words(&with_tokens(allocator, text, kind))
        })?;
        parsed.program.source_text = source;
        Ok(parsed)
    };
    with_types(source_type(path), read, |parsed| &parsed.program)
}

/// `text` parsed as `kind`, and its tokens.
fn with_tokens<'a>(allocator: &'a Allocator, text: &'a str, kind: SourceType) -> ParserReturn<'a> {
    Parser::new(allocator, text, kind)
        .with_config(oxc_parser::config::TokensParserConfig)
        .parse()
}

/// The names, the keywords and the literals of a text parsed with its tokens.
fn words(parsed: &ParserReturn) -> Vec<whole::Word> {
    let words = parsed.tokens.iter().filter(|t| whole::is_word(t.kind()));
    words
        .map(|t| (t.kind(), Span::new(t.start(), t.end())))
        .collect()
}

/// What `read` makes of a file of `kind`; a JavaScript file it gives up on, read with types too. TypeScript's
/// parser takes them in JavaScript (its checker is who complains), so 0.16.0 judged a file of Flow's.
/// Second and not first: with types, `f<A>(b)` is a call, and in JavaScript two comparisons to TypeScript,
/// so a file that needs them and holds one is not read otherwise than TypeScript reads it, but refused.
fn with_types<'a, T>(
    kind: SourceType,
    read: impl Fn(SourceType) -> Read<T>,
    program: impl Fn(&T) -> &Program<'a>,
) -> Read<T> {
    let gave_up = match read(kind) {
        Err(gave_up) if kind.is_javascript() => gave_up,
        read => return read,
    };
    match read(kind.with_typescript(true)) {
        Ok(typed) if !calls_with_types(program(&typed)) => Ok(typed),
        _ => Err(gave_up),
    }
}

/// Where the names and the literals the program of a file holds stand, or why the file is not read: for an
/// instrument that knows from elsewhere which there are (`native/conformance/replay/whole-files.mjs`).
pub fn held_words(source: &str, path: &str) -> Read<Vec<(u32, u32)>> {
    let allocator = Allocator::default();
    let parsed = parse(&allocator, source, path)?;
    let held = whole::held(&parsed.program);
    Ok(held.iter().map(|span| (span.start, span.end)).collect())
}

/// [`parse`], of a text a project's read has parsed before: one the parser gives up on refused the project
/// (`project::unread`), so none comes here.
#[expect(
    clippy::expect_used,
    reason = "the same text parsed twice: a read that let a file the parser gave up on into a project is a defect of eess, which must not pass for an empty file"
)]
pub fn parse_again<'a>(allocator: &'a Allocator, source: &'a str, path: &str) -> ParserReturn<'a> {
    parse(allocator, source, path)
        .map_err(|gave_up| gave_up.of(path, source))
        .expect("a file of the project that was parsed when the project was read")
}

/// [`parse_again`], with the file's tokens.
#[expect(clippy::expect_used, reason = "as `parse_again`")]
pub fn tokens_again<'a>(
    allocator: &'a Allocator,
    source: &'a str,
    path: &str,
) -> (ParserReturn<'a>, Vec<(u32, u32)>) {
    parse_with_tokens(allocator, source, path)
        .map_err(|gave_up| gave_up.of(path, source))
        .expect("a file of the project that was parsed when the project was read")
}

/// Whether an expression of `program` is given type arguments.
fn calls_with_types(program: &Program) -> bool {
    struct Given(bool);
    impl<'a> Visit<'a> for Given {
        fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
            self.0 |= it.type_arguments.is_some();
            walk::walk_call_expression(self, it);
        }
        fn visit_new_expression(&mut self, it: &NewExpression<'a>) {
            self.0 |= it.type_arguments.is_some();
            walk::walk_new_expression(self, it);
        }
        fn visit_tagged_template_expression(&mut self, it: &TaggedTemplateExpression<'a>) {
            self.0 |= it.type_arguments.is_some();
            walk::walk_tagged_template_expression(self, it);
        }
        fn visit_jsx_opening_element(&mut self, it: &JSXOpeningElement<'a>) {
            self.0 |= it.type_arguments.is_some();
            walk::walk_jsx_opening_element(self, it);
        }
        fn visit_ts_instantiation_expression(&mut self, it: &TSInstantiationExpression<'a>) {
            self.0 = true;
            walk::walk_ts_instantiation_expression(self, it);
        }
    }
    let mut given = Given(false);
    given.visit_program(program);
    given.0
}

/// [`parse`] with the file's tokens, each by its start and end in the file's text.
pub fn parse_with_tokens<'a>(
    allocator: &'a Allocator,
    source: &'a str,
    path: &str,
) -> Read<(ParserReturn<'a>, Vec<(u32, u32)>)> {
    if let Some(gave_up) = in_utf_16(source) {
        return Err(gave_up);
    }
    if is_json(path)
        && let Some((parsed, tokens)) = parse_value(allocator, source, true)
    {
        return Ok((parsed, tokens));
    }
    let text = before_the_mark(allocator, source);
    let read = |kind| {
        let parsed = with_tokens(allocator, text, kind);
        let given = words(&parsed);
        let mut parsed = read_whole(parsed, source, || given)?;
        parsed.program.source_text = source;
        let tokens = parsed.tokens.iter().map(|t| (t.start(), t.end())).collect();
        Ok((parsed, tokens))
    };
    with_types(source_type(path), read, |(parsed, _)| &parsed.program)
}

/// A JSON text as one expression statement of its value, as `parseJsonText` reads it: several
/// values one array of them, a broken value what TypeScript keeps of it (`recover`); the text in
/// parentheses, read as a program, every span then moved back to the text's own offsets. `None`
/// for a text TypeScript reads no value of (nothing but trivia), or one the recovery does not
/// follow and that is not one expression: read as a program, as before (finding 5772).
fn parse_value<'a>(
    allocator: &'a Allocator,
    source: &'a str,
    tokens: bool,
) -> Option<(ParserReturn<'a>, Vec<(u32, u32)>)> {
    let recovered = recover::recover(source);
    let text = recovered.as_ref().map_or(source, |r| r.text.as_str());
    parse_wrapped(allocator, text, source, recovered.as_ref(), tokens)
}

/// A JSON file TypeScript reads otherwise than it is written (several values, a broken value):
/// parsed in the offsets of the text as TypeScript reads it, for the file walk to scan as
/// ts-morph does and move back to the file's offsets (finding 5860).
pub struct Recovery<'a> {
    pub parsed: ParserReturn<'a>,
    /// The text the walk scans: the recovered text with every token TypeScript skipped written
    /// back, so each token of the file is where the parse has it, and the insertions with them.
    pub text: &'a str,
    recovered: recover::Recovered,
}

impl Recovery<'_> {
    /// The offset in the file of an offset in [`Recovery::text`].
    pub fn original(&self, offset: u32) -> u32 {
        self.recovered.original(offset)
    }

    /// Whether `offset` of [`Recovery::text`] lies in what the recovery inserted: a token
    /// TypeScript found missing, of no width in the file.
    pub fn inserted(&self, offset: u32) -> bool {
        self.recovered.insertion(offset, true).is_some()
    }

    /// Whether `offset` of [`Recovery::text`] lies in the `:` read for a shorthand's `=`: its
    /// property is TypeScript's `ShorthandPropertyAssignment` (finding 5884).
    pub fn shorthand(&self, offset: u32) -> bool {
        self.recovered
            .insertion(offset, true)
            .is_some_and(|at| self.recovered.shorthand.contains(&at))
    }

    /// Each shorthand's name's end and its `?` or `!` marks' end, in the file's offsets.
    pub fn marked(&self) -> &[(u32, u32)] {
        &self.recovered.marked
    }

    /// The offset in the file of the insertion that ends at `offset` of [`Recovery::text`].
    pub fn after_insertion(&self, offset: u32) -> Option<u32> {
        self.recovered.insertion(offset, false)
    }
}

/// The file at `path` parsed as [`Recovery`] where it is a JSON file TypeScript reads otherwise
/// than it is written; `None` for any other file.
pub fn parse_recovered<'a>(
    allocator: &'a Allocator,
    source: &str,
    path: &str,
) -> Option<Recovery<'a>> {
    if !is_json(path) {
        return None;
    }
    let recovered = recover::recover(source)?;
    if recovered.as_written() {
        return None;
    }
    let text: &'a str = allocator.alloc_str(&recovered.restored);
    let (parsed, _) = parse_wrapped(allocator, &recovered.text, text, None, false)?;
    Some(Recovery {
        parsed,
        text,
        recovered,
    })
}

/// `text` in parentheses, read as a program, every span moved back over the parenthesis and, with
/// `recovered`, over what the recovery inserted: the program of `source`.
fn parse_wrapped<'a>(
    allocator: &'a Allocator,
    text: &str,
    source: &'a str,
    recovered: Option<&recover::Recovered>,
    tokens: bool,
) -> Option<(ParserReturn<'a>, Vec<(u32, u32)>)> {
    let len = u32::try_from(source.len()).ok()?;
    // A line break before the `)`: a line comment at the end of the text does not swallow it.
    let wrapped = allocator.alloc_str(&format!("({text}\n)"));
    // A parenthesis inside the value is a node of its own (`ParenthesizedExpression`, finding 5861).
    let options = ParseOptions {
        preserve_parens: true,
        ..ParseOptions::default()
    };
    let parser = Parser::new(allocator, wrapped, SourceType::ts()).with_options(options);
    let mut parsed = if tokens {
        parser
            .with_config(oxc_parser::config::TokensParserConfig)
            .parse()
    } else {
        parser.parse()
    };
    let whole = !parsed.fatal_error
        && parsed.diagnostics.is_empty()
        && !parsed.program.comments.iter().any(whole::from_html);
    if !whole || parsed.program.body.len() != 1 {
        return None;
    }
    let mut back = Back { len, recovered };
    let program: &mut Program<'a> = &mut parsed.program;
    let Some(Statement::ExpressionStatement(statement)) = program.body.first_mut() else {
        return None;
    };
    // The parentheses around the text are not the file's: its value is what they hold.
    statement.expression = match &mut statement.expression {
        Expression::ParenthesizedExpression(wrapper) => wrapper.expression.take_in(&allocator),
        _ => return None,
    };
    back.visit_expression(&mut statement.expression);
    // `parseJsonText`'s statement spans its value: `getStart()` is the value's.
    statement.span = statement.expression.span();
    program.span = Span::new(0, len);
    program.source_text = source;
    for comment in program.comments.iter_mut() {
        back.visit_span(&mut comment.span);
        comment.attached_to = back.at(comment.attached_to);
    }
    // The parentheses and what the recovery inserted are no tokens of the file.
    let tokens = parsed
        .tokens
        .iter()
        .map(|t| (back.at(t.start()), back.at(t.end())))
        .filter(|(start, end)| start < end)
        .collect();
    Some((parsed, tokens))
}

/// Moves every span back over the opening parenthesis and what the recovery inserted, none past
/// the text's end.
struct Back<'r> {
    len: u32,
    recovered: Option<&'r recover::Recovered>,
}

impl Back<'_> {
    fn at(&self, offset: u32) -> u32 {
        let offset = offset.saturating_sub(1);
        self.recovered
            .map_or(offset, |r| r.original(offset))
            .min(self.len)
    }
}

impl<'a> VisitMut<'a> for Back<'_> {
    fn visit_span(&mut self, span: &mut Span) {
        *span = Span::new(self.at(span.start), self.at(span.end));
    }

    /// A property whose `:` the recovery wrote for a shorthand's `=` (`{ a = 1 }`, finding 5884)
    /// is TypeScript's `ShorthandPropertyAssignment`.
    fn visit_object_property(&mut self, it: &mut oxc_ast::ast::ObjectProperty<'a>) {
        oxc_ast_visit::walk_mut::walk_object_property(self, it);
        if let Some(recovered) = self.recovered {
            let (key, value) = (it.key.span().end, it.value.span().start);
            if recovered
                .shorthand
                .iter()
                .any(|&at| key <= at && at < value)
            {
                it.shorthand = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxc_ast::ast::ObjectPropertyKind;

    #[test]
    fn a_json_file_is_one_statement_of_its_value_at_its_offsets() {
        let allocator = Allocator::default();
        let source = "// head\n{ \"name\": \"x\", \"n\": [1, -2] } /* tail */";
        let parsed = parse(&allocator, source, "/p/data.json").unwrap();
        assert!(parsed.diagnostics.is_empty());
        let program = &parsed.program;
        assert_eq!(program.span, Span::new(0, source.len() as u32));
        assert_eq!(program.body.len(), 1);
        let Statement::ExpressionStatement(statement) = &program.body[0] else {
            panic!("an expression statement");
        };
        let open = source.find('{').unwrap() as u32;
        let close = source.rfind('}').unwrap() as u32 + 1;
        assert_eq!(statement.span, Span::new(open, close));
        let Expression::ObjectExpression(object) = &statement.expression else {
            panic!("the object itself, no parentheses");
        };
        let ObjectPropertyKind::ObjectProperty(first) = &object.properties[0] else {
            panic!("a property");
        };
        assert_eq!(first.span.source_text(source), "\"name\": \"x\"");
        let comments: Vec<&str> = program
            .comments
            .iter()
            .map(|c| c.span.source_text(source))
            .collect();
        assert_eq!(comments, ["// head", "/* tail */"]);
    }

    #[test]
    fn a_line_comment_at_the_end_does_not_hide_the_close() {
        let allocator = Allocator::default();
        let source = "[{ \"a\": true }] // end";
        let parsed = parse(&allocator, source, "x.JSON").unwrap();
        assert!(parsed.diagnostics.is_empty());
        assert_eq!(parsed.program.body.len(), 1);
        assert_eq!(
            parsed.program.comments[0].span.source_text(source),
            "// end"
        );
    }

    /// Every node's kind and span, as the TypeScript 5.9 of eess 8595143 reads these texts
    /// (`ts.createSourceFile(…, ScriptKind.JSON)`, its `getStart()` and `end`, finding 5772).
    fn nodes(source: &str) -> Vec<String> {
        use oxc_ast::AstKind;
        let allocator = Allocator::default();
        let parsed = parse(&allocator, source, "x.json").unwrap();
        assert!(parsed.diagnostics.is_empty(), "{source:?}");
        let semantic = oxc_semantic::SemanticBuilder::new()
            .with_build_nodes(true)
            .build(&parsed.program)
            .semantic;
        semantic
            .nodes()
            .iter()
            .filter_map(|node| {
                let kind = match node.kind() {
                    AstKind::ArrayExpression(_) => "Array",
                    AstKind::ObjectExpression(_) => "Object",
                    AstKind::ObjectProperty(p) if p.shorthand => "Shorthand",
                    AstKind::ObjectProperty(_) => "Property",
                    AstKind::StringLiteral(_) => "String",
                    AstKind::NumericLiteral(_) => "Number",
                    AstKind::IdentifierReference(_) => "Identifier",
                    _ => return None,
                };
                let span = node.kind().span();
                Some(format!("{kind} {}-{}", span.start, span.end))
            })
            .collect()
    }

    #[test]
    fn several_values_are_one_array_of_them() {
        assert_eq!(
            nodes("{ \"a\": 1 } { \"b\": 2 }"),
            [
                "Array 0-21",
                "Object 0-10",
                "Property 2-8",
                "String 2-5",
                "Number 7-8",
                "Object 11-21",
                "Property 13-19",
                "String 13-16",
                "Number 18-19"
            ]
        );
        assert_eq!(nodes("1 2"), ["Array 0-3", "Number 0-1", "Number 2-3"]);
    }

    #[test]
    fn trailing_text_is_an_object_of_what_follows() {
        assert_eq!(
            nodes("{ \"a\": 1 } x"),
            [
                "Array 0-12",
                "Object 0-10",
                "Property 2-8",
                "String 2-5",
                "Number 7-8",
                "Object 11-12",
                "Shorthand 11-12",
                "Identifier 11-12"
            ]
        );
    }

    #[test]
    fn a_broken_value_keeps_what_typescript_parsed() {
        // A missing value: an empty name where the colon ends.
        assert_eq!(
            nodes("{ \"a\": }"),
            ["Object 0-8", "Property 2-6", "String 2-5", "Identifier 6-6"]
        );
        // A missing comma.
        assert_eq!(
            nodes("{ \"a\": 1 \"b\": 2 }"),
            [
                "Object 0-17",
                "Property 2-8",
                "String 2-5",
                "Number 7-8",
                "Property 9-15",
                "String 9-12",
                "Number 14-15"
            ]
        );
        // A missing `]`: the array ends where its last element does.
        assert_eq!(
            nodes("{ \"a\": [1, 2 }"),
            [
                "Object 0-14",
                "Property 2-12",
                "String 2-5",
                "Array 7-12",
                "Number 8-9",
                "Number 11-12"
            ]
        );
    }

    /// TypeScript reads a value as any expression (finding 5861): an operator after a value of
    /// the file's own is another value (TypeScript 5.9: `{ "a": 1 } + ( 2` is several values).
    #[test]
    fn a_value_is_any_expression() {
        assert_eq!(nodes("{ \"a\": 1 } + ( 2")[0], "Array 0-16");
        assert_eq!(
            nodes("{ \"a\": 1 + 2, \"b\": [1][0] }"),
            [
                "Object 0-27",
                "Property 2-12",
                "String 2-5",
                "Number 7-8",
                "Number 11-12",
                "Property 14-25",
                "String 14-17",
                "Array 19-22",
                "Number 20-21",
                "Number 23-24"
            ]
        );
    }

    #[test]
    fn a_text_of_no_value_or_of_tokens_not_mirrored_is_read_as_a_program() {
        let allocator = Allocator::default();
        // A method marked optional is not mirrored (finding 5884), and no program either.
        assert!(parse(&allocator, "{ a?() {} }", "x.json").is_err());
        for source in ["", "  // c\n"] {
            let parsed = parse(&allocator, source, "x.json").unwrap();
            assert!(
                !matches!(
                    parsed.program.body.first(),
                    Some(Statement::ExpressionStatement(_))
                ) || !parsed.diagnostics.is_empty(),
                "{source:?}"
            );
        }
        assert!(!is_json("x.ts"));
        assert!(!is_json("json"));
    }

    /// The forms of finding 5884, each read as one value: names marked `?` or `!`, a shorthand's
    /// initializer (a `ShorthandPropertyAssignment`), an escaped name, unterminated literals, and
    /// expressions TypeScript recovers inside.
    #[test]
    fn recovered_forms_are_read_as_one_value() {
        use oxc_ast::ast::ObjectPropertyKind;
        let allocator = Allocator::default();
        for source in [
            "{ \"a\"?: 1, \"b\"!: 2, c? }",
            "{ \\u0061: 1 }",
            "[/ab(c\n, \"open\n, 1]",
            "{ \"a\": (1 \"b\": 2 }",
            "{ \"a\": new A(1 \"b\": 2 }",
            "{ a() { return ( }, \"b\": 1 }",
            "{ ., \"a\": 1 }",
        ] {
            let parsed = parse(&allocator, source, "x.json").unwrap();
            assert!(parsed.diagnostics.is_empty(), "{source:?}");
            assert!(
                matches!(
                    parsed.program.body.as_slice(),
                    [Statement::ExpressionStatement(_)]
                ),
                "{source:?}"
            );
        }
        let parsed = parse(&allocator, "{ a = 1 }", "x.json").unwrap();
        let Some(Statement::ExpressionStatement(statement)) = parsed.program.body.first() else {
            panic!("one value");
        };
        let Expression::ObjectExpression(object) = &statement.expression else {
            panic!("an object");
        };
        let ObjectPropertyKind::ObjectProperty(property) = &object.properties[0] else {
            panic!("a property");
        };
        assert!(property.shorthand);
    }

    #[test]
    fn the_tokens_are_the_file_s() {
        let allocator = Allocator::default();
        let source = "{ \"a\": 1 } x";
        let (_, tokens) = parse_with_tokens(&allocator, source, "x.json").unwrap();
        let texts: Vec<&str> = tokens
            .iter()
            .map(|&(s, e)| &source[s as usize..e as usize])
            .collect();
        assert_eq!(texts, ["{", "\"a\"", ":", "1", "}", "x"]);
    }

    /// What the parser makes of `text` as a file at `path`: `Ok` with the number of its statements.
    fn read_as(path: &str, text: &str) -> Result<usize, (usize, String)> {
        let allocator = Allocator::default();
        parse(&allocator, text, path)
            .map(|parsed| parsed.program.body.len())
            .map_err(|gave_up| (gave_up.line(text), gave_up.said))
    }

    /// Bug 1164: every JavaScript file is read with JSX, and one that needs types with them.
    #[test]
    fn a_javascript_file_is_read_with_jsx_and_with_types_where_it_needs_them() {
        let page = "const a = <b c={1}>d</b>\nf(a)\n";
        let typed = "import type { A } from './a'\nfunction f(a: ?A): A { return <b/> }\n";
        for path in ["a.js", "a.mjs", "a.cjs", "a.jsx"] {
            assert_eq!(read_as(path, page), Ok(2), "{path}");
            assert_eq!(read_as(path, typed), Ok(2), "{path}");
        }
        assert!(read_as("a.ts", page).is_err());
        // Two comparisons to TypeScript in JavaScript: read so where nothing else needs types…
        assert_eq!(read_as("a.js", "f<A>(b)\n"), Ok(1));
        // …and in a file that needs them, no call is made of it: the file is given up on.
        assert!(read_as("a.js", "type A = 1\nf<A>(b)\n").is_err());
        assert!(read_as("a.js", "type A = 1\nnew F<A>()\n").is_err());
        assert_eq!(read_as("a.ts", "type A = 1\nf<A>(b)\n"), Ok(2));
    }

    /// Bug 1163: a file the parser gives up on is no program with nothing in it.
    #[test]
    fn a_file_the_parser_gives_up_on_is_said_so_by_its_line() {
        for path in ["a.ts", "a.tsx", "a.js", "a.d.ts"] {
            let (line, said) = read_as(path, "eval('1')\nconst = 1\n").unwrap_err();
            assert_eq!(line, 2, "{path}: {said}");
            assert!(!said.is_empty());
        }
        assert_eq!(read_as("a.ts", ""), Ok(0));
        assert!(is_source("a.d.cts") && is_source("a.JSON") && !is_source("a.css"));
        let allocator = Allocator::default();
        assert!(parse_with_tokens(&allocator, "const = 1", "a.ts").is_err());
    }
}
