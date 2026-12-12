//! A port of what eess-md reads from the `yaml` package (2.9.0) when it decides whether a line-1
//! `---` block is front matter: `parseDocument(text)` with default options, then the first error's
//! code and line, or whether the document is a mapping with a key (`yamlRefusal`,
//! `packages/md/src/model/prose.ts`). The lexer, parser and composer are the package's, step for
//! step, on UTF-16 offsets as JavaScript holds them; values are built only as far as key equality
//! and the tags' errors need them.
mod compose;
mod cst;
mod directives;
mod lexer;
mod parser;
mod schema;

use crate::num::i64_of;
use compose::{Code, Ctx, Kind, Node, PropsOpts, YamlError};
use cst::{Text, Tok, Ty};
use directives::{Directives, Version};

/// What the `yaml` package makes of a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The document's first error: its code and its line in the block (from 1; the package's
    /// `linePos[0].line`, or 1 when it has none).
    Error { code: &'static str, line: i64 },
    /// No error, and the document is not a mapping.
    NotMap,
    /// No error, and the document is a mapping with no key.
    NoKey,
    /// A mapping with a key: front matter.
    Map,
}

/// Why the port gives no verdict: the block nests deeper than it follows, or reaches a state the
/// package itself would throw on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Declined {
    TooDeep,
    Internal,
}

/// How deep a block may nest and still be composed on the caller's thread: composing recurses per
/// level (up to 1 MiB of stack at 96 levels in a debug build, finding 4764).
const SHALLOW: usize = 100;

/// The stack a deeper block is composed on, to [`parser::MAX_DEPTH`]: about 10 KiB a level in a
/// debug build and 2 KiB in a release build, so 500 levels take up to 5 MiB; reserved, not used.
const DEEP_STACK: usize = 64 << 20;

/// The `yaml` package's verdict on `text`.
pub fn judge(text: &str) -> Result<Verdict, Declined> {
    let text = Text::new(text);
    let lexemes = lexer::lex(&text);
    let parsed = parser::parse(&text, &lexemes)?;
    if parsed.deepest <= SHALLOW {
        return verdict(&text, parsed);
    }
    // A deep block is composed (and its tokens dropped) on a thread with a stack sized for it.
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(DEEP_STACK)
            .spawn_scoped(scope, || verdict(&text, parsed))
            .map_err(|_| Declined::Internal)?
            .join()
            .unwrap_or(Err(Declined::Internal))
    })
}

/// The verdict on the parsed `text`: its first error, or what its document is.
fn verdict(text: &Text, parsed: parser::Parsed) -> Result<Verdict, Declined> {
    let (errors, contents) = compose_first(text, &parsed.tokens)?;
    if let Some(first) = errors.first() {
        return Ok(Verdict::Error {
            code: first.code.as_str(),
            line: line_of(&parsed.line_starts, first.pos),
        });
    }
    Ok(match contents {
        Some(Kind::Map(pairs)) if pairs.is_empty() => Verdict::NoKey,
        Some(Kind::Map(_)) => Verdict::Map,
        _ => Verdict::NotMap,
    })
}

/// `LineCounter.linePos(offset).line`.
fn line_of(line_starts: &[i64], offset: i64) -> i64 {
    let (mut low, mut high) = (0usize, line_starts.len());
    while low < high {
        let mid = (low + high) >> 1;
        if line_starts.get(mid).is_some_and(|&s| s < offset) {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    if line_starts.get(low) == Some(&offset) {
        return i64_of(low) + 1;
    }
    if low == 0 {
        return 0;
    }
    i64_of(low)
}

/// A document the composer has built: its errors and its contents.
struct Doc {
    errors: Vec<YamlError>,
    contents: Option<Kind>,
}

/// The composer (`compose/composer.js`) up to the point `parseDocument` stops: the first
/// document's errors (with `MULTIPLE_DOCS` when a second starts) and contents.
fn compose_first(text: &Text, tokens: &[Tok]) -> Result<(Vec<YamlError>, Option<Kind>), Declined> {
    let mut stream_directives = Directives::new();
    let mut at_directives = false;
    let mut errors: Vec<YamlError> = Vec::new();
    let mut doc: Option<Doc> = None;
    for token in tokens {
        match token {
            Tok::Directive { offset, src } => {
                for e in stream_directives.add(text.src(*src)) {
                    if !e.warning {
                        errors.push(YamlError {
                            pos: i64_of(*offset) + e.offset,
                            code: Code::BadDirective,
                        });
                    }
                }
                at_directives = true;
            }
            Tok::Document { offset, .. } => {
                if let Some(mut first) = doc.take() {
                    // A second document: `parseDocument` reports it on the first and stops.
                    first.errors.push(YamlError {
                        pos: i64_of(*offset),
                        code: Code::MultipleDocs,
                    });
                    return Ok((first.errors, first.contents));
                }
                let directives = stream_directives.at_document();
                let (contents, doc_start) = compose_doc(text, directives, token, &mut errors)?;
                if at_directives && !doc_start {
                    errors.push(YamlError {
                        pos: i64_of(*offset),
                        code: Code::MissingChar,
                    });
                }
                doc = Some(Doc {
                    errors: std::mem::take(&mut errors),
                    contents: Some(contents.kind),
                });
                at_directives = false;
            }
            Tok::Source(st)
                if matches!(
                    st.ty,
                    Ty::ByteOrderMark | Ty::Space | Ty::Comment | Ty::Newline
                ) => {}
            Tok::Error { offset, .. } => {
                let error = YamlError {
                    pos: i64_of(*offset),
                    code: Code::UnexpectedToken,
                };
                match doc.as_mut() {
                    Some(d) if !at_directives => d.errors.push(error),
                    _ => errors.push(error),
                }
            }
            Tok::DocEnd { offset, src, end } => match doc.as_mut() {
                None => errors.push(YamlError {
                    pos: i64_of(*offset),
                    code: Code::UnexpectedToken,
                }),
                Some(d) => {
                    let mut scratch = errors.clone();
                    let mut ctx = Ctx {
                        text,
                        at_key: false,
                        at_root: false,
                        directives: &Directives::new(),
                        version: Version::V12,
                        errors: &mut scratch,
                    };
                    let at = i64_of(*offset) + i64_of(text.src(*src).len());
                    compose::resolve_end(&mut ctx, end.as_deref(), at, true);
                    d.errors.extend(scratch);
                    errors.clear();
                }
            },
            other => errors.push(YamlError {
                pos: i64_of(other.offset()),
                code: Code::UnexpectedToken,
            }),
        }
    }
    match doc {
        Some(mut d) => {
            d.errors.extend(errors);
            Ok((d.errors, d.contents))
        }
        None => {
            // `forceDoc`: an empty document, with any error of the stream.
            if at_directives {
                errors.push(YamlError {
                    pos: i64_of(text.len()),
                    code: Code::MissingChar,
                });
            }
            Ok((errors, None))
        }
    }
}

/// `composeDoc`: the contents, and whether the document has a `---` marker.
fn compose_doc(
    text: &Text,
    directives: Directives,
    token: &Tok,
    errors: &mut Vec<YamlError>,
) -> Result<(Node, bool), Declined> {
    let Tok::Document {
        offset,
        start,
        value,
        end,
    } = token
    else {
        return Err(Declined::Internal);
    };
    let version = if directives.explicit {
        directives.version
    } else {
        Version::V12
    };
    let mut ctx = Ctx {
        text,
        at_key: false,
        at_root: true,
        directives: &directives,
        version,
        errors,
    };
    let next = compose::next_for_doc(text, value.as_deref(), end.as_deref());
    let props = compose::resolve_props(
        &mut ctx,
        start,
        &PropsOpts {
            flow: false,
            indicator: Ty::DocStart,
            next,
            offset: i64_of(*offset),
            parent_indent: 0,
            start_on_newline: true,
        },
    );
    let doc_start = props.found.is_some();
    if doc_start
        && value
            .as_deref()
            .is_some_and(|v| matches!(v.ty(), Ty::BlockMap | Ty::BlockSeq))
        && !props.has_newline
    {
        ctx.error_at(props.end, Code::MissingChar);
    }
    let contents = match value.as_deref() {
        Some(v) => compose::compose_node(&mut ctx, v, &props, 0)?,
        None => compose::compose_empty_node(&mut ctx, props.end, Some(start), &props)?,
    };
    let content_end = contents.range[2];
    compose::resolve_end(&mut ctx, end.as_deref(), content_end, false);
    Ok((contents, doc_start))
}

#[cfg(test)]
mod tests {
    use super::{Declined, Verdict, judge};

    /// Key equality on resolved values, offsets in UTF-16 with `\r\n` lines, YAML 1.1 and `%TAG`
    /// directives, the core schema's known tags, and block scalars. Every expected verdict is the
    /// real `yaml` package's (2.9.0, stock eess's): `parseDocument`, then the first error's code
    /// and `linePos[0].line`, or `isMap` and the item count.
    #[test]
    fn the_verdicts_are_the_yaml_package_s() {
        let cases: &[(&str, Verdict)] = &[
            (
                "0x10: a\n16: b",
                Verdict::Error {
                    code: "DUPLICATE_KEY",
                    line: 2,
                },
            ),
            (
                "0o10: a\n8: b",
                Verdict::Error {
                    code: "DUPLICATE_KEY",
                    line: 2,
                },
            ),
            (
                "9007199254740993: a\n9007199254740992: b",
                Verdict::Error {
                    code: "DUPLICATE_KEY",
                    line: 2,
                },
            ),
            (
                "0x20000000000001: a\n9007199254740992: b",
                Verdict::Error {
                    code: "DUPLICATE_KEY",
                    line: 2,
                },
            ),
            (".nan: 1\n.nan: 2", Verdict::Map),
            (
                "-0: a\n0: b",
                Verdict::Error {
                    code: "DUPLICATE_KEY",
                    line: 2,
                },
            ),
            (
                "\"\\x61\": 1\na: 2",
                Verdict::Error {
                    code: "DUPLICATE_KEY",
                    line: 2,
                },
            ),
            (
                "a: 1\r\nb: 2\r\na: 3",
                Verdict::Error {
                    code: "DUPLICATE_KEY",
                    line: 3,
                },
            ),
            (
                "😀😀: 1\n\"😀😀\": 2",
                Verdict::Error {
                    code: "DUPLICATE_KEY",
                    line: 2,
                },
            ),
            (
                "%YAML 1.1\n--- {yes: 1, true: 2}",
                Verdict::Error {
                    code: "DUPLICATE_KEY",
                    line: 2,
                },
            ),
            (
                "%YAML 1.1\n--- {1:30: a, 90: b}",
                Verdict::Error {
                    code: "DUPLICATE_KEY",
                    line: 2,
                },
            ),
            ("%YAML 1.1\n--- {<<: a, <<: b}", Verdict::Map),
            (
                "<<: a\n<<: b",
                Verdict::Error {
                    code: "DUPLICATE_KEY",
                    line: 2,
                },
            ),
            (
                "%TAG !e! tag:example.com,2000:\n--- !e!%FF x",
                Verdict::Error {
                    code: "TAG_RESOLVE_FAILED",
                    line: 2,
                },
            ),
            (
                "a: !!timestamp x",
                Verdict::Error {
                    code: "TAG_RESOLVE_FAILED",
                    line: 1,
                },
            ),
            (
                "!!set {a: 1}",
                Verdict::Error {
                    code: "TAG_RESOLVE_FAILED",
                    line: 1,
                },
            ),
            ("!!set\na:\nb:", Verdict::Map),
            (
                "!!omap [a: 1, a: 2]",
                Verdict::Error {
                    code: "TAG_RESOLVE_FAILED",
                    line: 1,
                },
            ),
            (
                "a: |\n  x\n y",
                Verdict::Error {
                    code: "BAD_INDENT",
                    line: 3,
                },
            ),
            ("a: >\n  x\n\n  y\nb: 1", Verdict::Map),
            ("\u{feff}a: 1", Verdict::Map),
            (
                "a: \"\\U00110000\"",
                Verdict::Error {
                    code: "BAD_DQ_ESCAPE",
                    line: 1,
                },
            ),
            (
                "[a]: c\n\n[a, b]: d",
                Verdict::Error {
                    code: "IMPOSSIBLE",
                    line: 3,
                },
            ),
            ("", Verdict::NotMap),
            (
                ": a\n: b",
                Verdict::Error {
                    code: "DUPLICATE_KEY",
                    line: 2,
                },
            ),
        ];
        for (block, want) in cases {
            assert_eq!(judge(block).as_ref(), Ok(want), "{block:?}");
        }
    }

    /// The parser declines past its depth (finding 4764: below the 606 levels where the package's
    /// own stack ran out first), and reads a block just inside it, composed on a thread of its own.
    #[test]
    fn a_block_nested_past_the_limit_is_declined() {
        let deep = "[".repeat(super::parser::MAX_DEPTH) + &"]".repeat(super::parser::MAX_DEPTH);
        assert_eq!(judge(&deep), Err(Declined::TooDeep));
        let inside =
            "[".repeat(super::parser::MAX_DEPTH - 3) + &"]".repeat(super::parser::MAX_DEPTH - 3);
        assert_eq!(judge(&inside), Ok(Verdict::NotMap));
        let shallow = "[".repeat(50) + &"]".repeat(50);
        assert_eq!(judge(&shallow), Ok(Verdict::NotMap));
    }
}
