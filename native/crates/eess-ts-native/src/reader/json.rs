//! A `.json` file of a project as TypeScript reads one (`ScriptKind.JSON`, `parseJsonText`): one
//! statement, an `ExpressionStatement` of the file's value, with every node at its place in the
//! file (finding 5755). The JavaScript parser reads a file that opens with `{` as a block and gives
//! up on its first key: read so, a JSON module held no node, and no body matcher found a property
//! in it.
use oxc_allocator::{Allocator, TakeIn};
use oxc_ast::ast::{Expression, Program, Statement};
use oxc_ast_visit::VisitMut;
use oxc_parser::{ParseOptions, Parser, ParserReturn};
use oxc_span::{GetSpan, SourceType, Span};

/// Whether TypeScript reads the file at `path` as JSON: its extension, in any case
/// (`getScriptKindFromFileName`).
pub fn is_json(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("json"))
}

/// The source type a file is parsed with: TypeScript for a JSON file (neither JavaScript nor
/// JSX, as `ScriptKind.JSON` is not), else as its extension names, a module by default.
pub fn source_type(path: &str) -> SourceType {
    if is_json(path) {
        SourceType::ts()
    } else {
        SourceType::from_path(path).unwrap_or_default()
    }
}

mod recover;

/// The file parsed as TypeScript reads it: a JSON file as one value (`parse_value`), any other
/// as a program of its source type.
pub fn parse<'a>(allocator: &'a Allocator, source: &'a str, path: &str) -> ParserReturn<'a> {
    if is_json(path)
        && let Some((parsed, _)) = parse_value(allocator, source, false)
    {
        return parsed;
    }
    Parser::new(allocator, source, source_type(path)).parse()
}

/// [`parse`] with the file's tokens, each by its start and end in the file's text.
pub fn parse_with_tokens<'a>(
    allocator: &'a Allocator,
    source: &'a str,
    path: &str,
) -> (ParserReturn<'a>, Vec<(u32, u32)>) {
    if is_json(path)
        && let Some(parsed) = parse_value(allocator, source, true)
    {
        return parsed;
    }
    let parsed = Parser::new(allocator, source, source_type(path))
        .with_config(oxc_parser::config::TokensParserConfig)
        .parse();
    let tokens = parsed.tokens.iter().map(|t| (t.start(), t.end())).collect();
    (parsed, tokens)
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
    if parsed.fatal_error || !parsed.diagnostics.is_empty() || parsed.program.body.len() != 1 {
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
        let parsed = parse(&allocator, source, "/p/data.json");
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
        let parsed = parse(&allocator, source, "x.JSON");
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
        let parsed = parse(&allocator, source, "x.json");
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
        // A method marked optional is not mirrored (finding 5884).
        for source in ["", "  // c\n", "{ a?() {} }"] {
            let parsed = parse(&allocator, source, "x.json");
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
            let parsed = parse(&allocator, source, "x.json");
            assert!(parsed.diagnostics.is_empty(), "{source:?}");
            assert!(
                matches!(
                    parsed.program.body.as_slice(),
                    [Statement::ExpressionStatement(_)]
                ),
                "{source:?}"
            );
        }
        let parsed = parse(&allocator, "{ a = 1 }", "x.json");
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
        let (_, tokens) = parse_with_tokens(&allocator, source, "x.json");
        let texts: Vec<&str> = tokens
            .iter()
            .map(|&(s, e)| &source[s as usize..e as usize])
            .collect();
        assert_eq!(texts, ["{", "\"a\"", ":", "1", "}", "x"]);
    }
}
