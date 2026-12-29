//! Whether the parser read a text to its end and left nothing of it out. It says that it gave up only where
//! it hands back no program at all. At a character it does not know it stops, and hands back the statements
//! before it; what TypeScript's checker refuses and its parser reads it can drop, and go on: a second class
//! after `extends`, a decorator before `export {…}`. A rule asked of such a program passes over the rest, and
//! nothing says so (bugs 1163 and 1169). So a program is taken only if every part of the text is in it.
use oxc_ast::ast::{
    Comment, CommentKind, Declaration, Directive, ExportDefaultDeclarationKind, Program, Statement,
    TSModuleBlock, TSNamespaceDeclarationBody,
};
use oxc_ast::{AstKind, ast::Decorator};
use oxc_ast_visit::Visit;
use oxc_parser::{Kind, ParserReturn};
use oxc_span::{GetSpan, Span};

use super::GaveUp;

/// The first place in `source` that is in neither the program nor a comment of it, and what the parser said
/// there.
///
/// What stands between two statements is asked of every file; `words` (the text's names and literals) only
/// where the parser had something to say, since they take a second reading. Whether it ever drops one inside a
/// statement and says nothing is asked by `native/conformance/replay/whole-files.mjs`, of TypeScript's own
/// tree: in no file and no made form so far.
pub(super) fn left_out(
    parsed: &ParserReturn,
    source: &str,
    words: impl FnOnce() -> Vec<Word>,
) -> Option<GaveUp> {
    let program = &parsed.program;
    if let Some(comment) = program.comments.iter().find(|c| from_html(c)) {
        return Some(GaveUp {
            said: html(comment.kind),
            at: comment.span.start,
        });
    }
    let text = Text {
        source,
        comments: &program.comments,
    };
    let hashbang = program.hashbang.as_ref().map_or(0, |h| h.span.end);
    let end = u32::try_from(source.len()).unwrap_or(u32::MAX);
    let at = text
        .outside(&program.directives, &program.body, Span::new(hashbang, end))
        .or_else(|| match parsed.diagnostics.is_empty() {
            true => None,
            false => word_outside(program, source, words()),
        })?;
    Some(GaveUp {
        said: said_near(parsed, at),
        at,
    })
}

/// Whether the parser made a comment of `<!--` or of `-->` at a line's start, as a browser does in a plain
/// script. TypeScript makes one of neither, in JavaScript too: it reads code behind the first, and has an
/// error at the second.
pub(super) fn from_html(comment: &Comment) -> bool {
    matches!(comment.kind, CommentKind::HtmlOpen | CommentKind::HtmlClose)
}

/// Why a file with such a comment is not read, and what to write instead. `-- >` is no way to write the
/// second: no line break may stand before a postfix `--`.
fn html(kind: CommentKind) -> String {
    match kind {
        CommentKind::HtmlClose => "`-->` at the start of a line begins a comment in a plain script and is an error to TypeScript. Write `//` before it, or move `--` to the line above",
        _ => "`<!--` begins a comment in a plain script and is code to TypeScript, so eess-ts cannot tell which it is. Write `//` before it if it is a comment, `< !--` if it is code",
    }
    .to_string()
}

/// The parser's own words nearest to `at`.
fn said_near(parsed: &ParserReturn, at: u32) -> String {
    let near = parsed.diagnostics.iter().min_by_key(|d| {
        d.labels.first().map_or(u32::MAX, |label| {
            let end = label.offset() + label.len();
            match (label.offset()..end).contains(&at) {
                true => 0,
                false => label.offset().abs_diff(at),
            }
        })
    });
    near.map_or_else(
        // The one thing it is known to drop without a word: decorators before `export {…}`, `export *`,
        // `export =` and their like.
        || "the parser left out what stands here".to_string(),
        |d| on_one_line(&d.message),
    )
}

/// The parser's words, a control character it quotes from the text written out: a line break after a stray
/// `#`, a NUL.
pub(super) fn on_one_line(said: &str) -> String {
    let mut line = String::with_capacity(said.len());
    for c in said.chars() {
        if c.is_control() {
            line.extend(c.escape_default());
        } else {
            line.push(c);
        }
    }
    line
}

/// A text and the comments in it, in their order.
struct Text<'p> {
    source: &'p str,
    comments: &'p [Comment],
}

impl Text<'_> {
    /// The first place in `within` that is in no statement of `body`, no directive and no comment; in the
    /// block of a module likewise.
    fn outside(&self, directives: &[Directive], body: &[Statement], within: Span) -> Option<u32> {
        let mut at = within.start;
        for directive in directives {
            if let Some(found) = self.code(at, directive.span.start) {
                return Some(found);
            }
            at = at.max(directive.span.end);
        }
        for statement in body {
            let found = self
                .code(at, start(statement))
                .or_else(|| block(statement).and_then(|block| self.outside_in(block)));
            if found.is_some() {
                return found;
            }
            at = at.max(statement.span().end);
        }
        self.code(at, within.end)
    }

    fn outside_in(&self, block: &TSModuleBlock) -> Option<u32> {
        let braces = Span::new(block.span.start + 1, block.span.end.saturating_sub(1));
        self.outside(&block.directives, &block.body, braces)
    }

    /// The first place from `from` to `to` that is neither white space nor in a comment.
    fn code(&self, from: u32, to: u32) -> Option<u32> {
        let mut at = from;
        let first = self.comments.partition_point(|c| c.span.start < from);
        for comment in &self.comments[first..] {
            if comment.span.start >= to {
                break;
            }
            let found = self.not_blank(at, comment.span.start);
            if found.is_some() {
                return found;
            }
            at = at.max(comment.span.end);
        }
        self.not_blank(at, to)
    }

    fn not_blank(&self, from: u32, to: u32) -> Option<u32> {
        let between = self.source.get(from as usize..to as usize)?;
        let blank =
            |c: char| c.is_whitespace() || matches!(c, '\u{feff}' | '\u{200b}' | '\u{180e}');
        let found = between.find(|c| !blank(c))?;
        u32::try_from(found).ok().map(|found| from + found)
    }
}

/// Where a statement starts: at the first decorator of the class it exports, where that stands before
/// `export`.
fn start(statement: &Statement) -> u32 {
    let class = match statement {
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::ClassDeclaration(class) => Some(class),
            _ => None,
        },
        Statement::ExportDefaultDeclaration(export) => match &export.declaration {
            ExportDefaultDeclarationKind::ClassDeclaration(class) => Some(class),
            _ => None,
        },
        _ => None,
    };
    let own = statement.span().start;
    let first = class.and_then(|class| class.decorators.first());
    first.map_or(own, |first: &Decorator| own.min(first.span.start))
}

/// The block of the module a statement declares.
fn block<'s, 'a>(statement: &'s Statement<'a>) -> Option<&'s TSModuleBlock<'a>> {
    let declaration = match statement {
        Statement::ExportDeclaration(export) => Some(&export.declaration),
        _ => statement.as_declaration(),
    };
    match declaration? {
        Declaration::TSExternalModuleDeclaration(module) => module.body.as_deref(),
        Declaration::TSGlobalDeclaration(global) => Some(&global.body),
        Declaration::TSNamespaceDeclaration(namespace) => {
            let mut body = &namespace.body;
            loop {
                match body {
                    TSNamespaceDeclarationBody::TSModuleBlock(block) => return Some(block),
                    TSNamespaceDeclarationBody::TSNamespaceDeclaration(inner) => body = &inner.body,
                }
            }
        }
        _ => None,
    }
}

/// A name, a keyword or a literal of a text, by its token.
pub(super) type Word = (Kind, Span);

/// Whether a token of `kind` is one [`left_out`] is to be given.
pub(super) fn is_word(kind: Kind) -> bool {
    is_name_or_literal(kind) || kind.is_any_keyword()
}

/// A word that is a keyword in some places (`type`, `of`) is none of these, since it stands in no node of its
/// own where it is one: `const { ...a: type } = b`, whose `type` the parser drops, is read as
/// `const { ...a } = b`.
fn is_name_or_literal(kind: Kind) -> bool {
    kind.is_number()
        || matches!(
            kind,
            Kind::Ident
                | Kind::PrivateIdentifier
                | Kind::Str
                | Kind::RegExp
                | Kind::NoSubstitutionTemplate
                | Kind::TemplateHead
                | Kind::JSXText
        )
}

/// Where the names and the literals of `program` stand, in their order.
pub(super) fn held(program: &Program) -> Vec<Span> {
    let mut held = Held(Vec::new());
    held.visit_program(program);
    held.0.sort_unstable_by_key(|span| (span.start, span.end));
    held.0
}

/// The start of the first of `words`, in their order, that `program` does not hold: a name or a literal that
/// is none of its own; and any word written with a `\` that begins no `\u` escape, since the parser reads the
/// character after it into the word, whatever it opens.
fn word_outside(program: &Program, source: &str, words: Vec<Word>) -> Option<u32> {
    let held = held(program);
    let swallows = |kind: Kind, word: Span| {
        let text = word.source_text(source);
        (kind.is_any_keyword() || matches!(kind, Kind::Ident | Kind::PrivateIdentifier))
            && text.matches('\\').count() > text.matches("\\u").count()
    };
    let holds = |word: Span| {
        let after = held.partition_point(|span| span.start < word.end);
        // A template's text starts after its backtick, and may be empty.
        after > 0 && {
            let span = held[after - 1];
            span.start >= word.start || span.end > word.start
        }
    };
    words
        .into_iter()
        .find(|&(kind, word)| swallows(kind, word) || (is_name_or_literal(kind) && !holds(word)))
        .map(|(_, word)| word.start)
}

/// Where the names and the literals of a program stand.
struct Held(Vec<Span>);

impl<'a> Visit<'a> for Held {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        if matches!(
            kind,
            AstKind::IdentifierName(_)
                | AstKind::IdentifierReference(_)
                | AstKind::BindingIdentifier(_)
                | AstKind::LabelIdentifier(_)
                | AstKind::PrivateIdentifier(_)
                | AstKind::TSIndexSignatureName(_)
                | AstKind::JSXIdentifier(_)
                | AstKind::JSXText(_)
                | AstKind::StringLiteral(_)
                | AstKind::NumericLiteral(_)
                | AstKind::BigIntLiteral(_)
                | AstKind::RegExpLiteral(_)
                | AstKind::TemplateElement(_)
                | AstKind::Directive(_)
        ) {
            self.0.push(kind.span());
        }
    }
}

#[cfg(test)]
mod tests {
    use oxc_allocator::Allocator;

    use super::super::{parse, with_tokens, words};
    use super::word_outside;

    /// The forms of `native/conformance/replay/whole-files.mjs`, which asks TypeScript of each what it holds:
    /// one for every kind of error the parser goes on after, and for each way it is known to leave something
    /// out. Each is read or refused as its line says, and one that is read holds each of its own words,
    /// whether the parser had something to say or not.
    #[test]
    fn a_text_is_read_whole_or_not_at_all() {
        let forms = include_str!("../../../../../conformance/replay/whole-files.forms.jsonl");
        let mut wrong = Vec::new();
        let mut read = 0;
        for line in forms.lines() {
            let [expected, path, text]: [String; 3] = serde_json::from_str(line).unwrap();
            let allocator = Allocator::default();
            let answer = parse(&allocator, &text, &path);
            let said = match &answer {
                Ok(_) => "read",
                Err(_) => "refused",
            };
            if said != expected {
                let why = answer.as_ref().err();
                wrong.push(format!("{said}, not {expected}: {line} {why:?}"));
            }
            let Ok(parsed) = answer else { continue };
            read += 1;
            if parsed.program.hashbang.is_none() && !super::super::is_json(&path) {
                let kind = super::super::source_type(&path);
                let given = words(&with_tokens(&allocator, allocator.alloc_str(&text), kind));
                if let Some(at) = word_outside(&parsed.program, &text, given) {
                    wrong.push(format!("read without what stands at {at}: {line}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert!(read > 200, "{read} forms were read");
    }

    /// What is said of each way of leaving something out, by the line it stands on.
    #[test]
    fn what_was_left_out_is_said_where_it_stands() {
        let said = |text: &str| {
            let allocator = Allocator::default();
            let gave_up = parse(&allocator, text, "/p/a.ts").err().unwrap();
            (gave_up.line(text), gave_up.said)
        };
        let of = |line: usize, said: &str| (line, said.to_string());
        assert_eq!(said("a()\n#\nb()"), of(2, r"Invalid Character `\n`"));
        assert_eq!(
            said("a()\nclass A extends B, c() {}"),
            of(2, "Classes can only extend a single class.")
        );
        assert_eq!(
            said("const a = 1\n@dec(b()) export { a }"),
            of(2, "the parser left out what stands here")
        );
        let (line, html) = said("a()\nb <!--c()");
        assert_eq!(line, 2);
        assert!(html.contains("`< !--` if it is code"), "{html}");
        let (line, utf_16) = said("\u{fffd}\u{fffd}a\0(\0)\0");
        assert_eq!(line, 1);
        assert!(utf_16.ends_with("Save it as UTF-8"), "{utf_16}");
    }
}
