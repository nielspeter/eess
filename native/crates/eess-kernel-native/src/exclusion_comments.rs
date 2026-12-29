//! `exclusion-comments.ts`: the `eess-exclude` waiver directives of one file.
//!
//! `// eess-exclude <id>[, <id>]: <why>` waives the next line; `// eess-exclude-start <ids>: <why>`
//! to `// eess-exclude-end` waives a region; the same three as `<!-- … -->` in a file that is not
//! code, and as `{/* … */}` in a file that may hold JSX, which has no other comment between two tags
//! (bug 1171). A directive with no reason is read, and reported.
//!
//! A language whose comments the kernel cannot lex (Python's `#`) has its directives read from the
//! comments its dialect's lexer found, each with its line, as the same three after that language's
//! introducer ([`parse_lexed_comments`]; ADR-012, the amendment of 2026-12-19).
use std::sync::OnceLock;

use serde::Serialize;

use crate::js;
use crate::mask::{
    JsxWaiver, mask_everything, mask_jsx, mask_markdown_code_spans, mask_non_comment_spans,
};
use crate::violation::Violation;

/// `ExclusionComment`
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExclusionComment {
    pub rule_id: String,
    pub reason: String,
    pub file: String,
    pub line: u32,
    pub is_block: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_line: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WarningKind {
    Undocumented,
    Malformed,
    /// A comment a dialect's lexer lent that names a directive and is none, for it begins with something else
    /// (`# noqa: E501  # eess-exclude …`; plan 0686, task 43).
    Unread,
}

/// `ExclusionWarning`
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ExclusionWarning {
    pub message: String,
    pub file: String,
    pub line: u32,
    pub kind: WarningKind,
    /// What opens a comment in the file the directive is in (`//`, or the introducer a dialect's
    /// lexer gave, [`parse_lexed_comments`]), so what is said of it is written as that file writes
    /// a directive. Never serialised: stock's warning has no such member.
    #[serde(skip)]
    pub introducer: &'static str,
    /// The id an undocumented waiver, or one that is not read, names (`None` for a malformed directive): what is
    /// said of it belongs to the rule of that id, and to no other (bug 0815). Not a field of stock's warning, so not
    /// written.
    #[serde(skip)]
    pub rule_id: Option<String>,
}

/// What opens the comments the kernel reads a directive in: `//` in a file it lexes itself.
pub const SLASHES: &str = "//";

/// What opens the comment JSX has between two tags, where `//` is text on the page (bug 1171).
pub const BRACES: &str = "{/*";

/// A directive as a file writes it whose comments open with `introducer`: what a remedy tells an author to write.
pub fn written(introducer: &str, directive: &str) -> String {
    let closed = if introducer == BRACES { " */}" } else { "" };
    format!("{introducer} {directive}{closed}")
}

/// `ParseResult`
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ParseResult {
    pub exclusions: Vec<ExclusionComment>,
    pub warnings: Vec<ExclusionWarning>,
}

fn ends_with_extension(path: &str, extensions: &[&str]) -> bool {
    let Some(dot) = path.rfind('.') else {
        return false;
    };
    let extension = &path[dot + 1..];
    extensions.iter().any(|e| e.eq_ignore_ascii_case(extension))
}

/// `CODE_LIKE`: `/\.(?:[cm]?[jt]sx?|vue|svelte)$/i`
pub fn is_code_like(path: &str) -> bool {
    ends_with_extension(
        path,
        &[
            "js", "ts", "jsx", "tsx", "cjs", "cts", "cjsx", "ctsx", "mjs", "mts", "mjsx", "mtsx",
            "vue", "svelte",
        ],
    )
}

/// Whether a file at `path` may hold JSX: TypeScript reads it in every JavaScript file, and in a `.tsx`.
fn may_hold_jsx(path: &str) -> bool {
    ends_with_extension(
        path,
        &[
            "js", "jsx", "tsx", "cjs", "cjsx", "ctsx", "mjs", "mjsx", "mtsx",
        ],
    )
}

/// `MARKDOWN_LIKE`: `/\.(?:md|markdown|mdx)$/i`
pub fn is_markdown_like(path: &str) -> bool {
    ends_with_extension(path, &["md", "markdown", "mdx"])
}

struct Patterns {
    single: regress::Regex,
    block_start: regress::Regex,
    block_end: regress::Regex,
    html_single: regress::Regex,
    html_start: regress::Regex,
    html_end: regress::Regex,
}

fn patterns() -> &'static Patterns {
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        #[expect(
            clippy::expect_used,
            reason = "the six directive patterns are constants that compile"
        )]
        let re = |s: &str| regress::Regex::new(s).expect("directive pattern");
        Patterns {
            single: re(r"^[ \t]*eess-exclude[ \t]+(.+)"),
            block_start: re(r"^[ \t]*eess-exclude-start(?:[ \t]+(.*))?[ \t]*$"),
            block_end: re(r"^[ \t]*eess-exclude-end\b"),
            html_single: re(r"<!--\s*eess-exclude\s+(.+?)\s*-->"),
            html_start: re(r"<!--\s*eess-exclude-start\s+(.+?)\s*-->"),
            html_end: re(r"<!--\s*eess-exclude-end\s*-->"),
        }
    })
}

/// The first group of a match, or `None` when the pattern does not match; `Some(None)` is a match
/// whose group took no part.
fn group(regex: &regress::Regex, text: &str) -> Option<Option<String>> {
    regex
        .find(text)
        .map(|m| m.group(1).map(|r| text[r].to_string()))
}

fn ids_and_reason(content: &str) -> (Vec<String>, String) {
    let ids = |part: &str| {
        part.split(',')
            .map(js::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    };
    match content.find(':') {
        None => (ids(content), String::new()),
        Some(colon) => (
            ids(&content[..colon]),
            js::trim(&content[colon + 1..]).to_string(),
        ),
    }
}

fn warn_undocumented(
    warnings: &mut Vec<ExclusionWarning>,
    ids: &[String],
    directive: &str,
    (file, introducer): (&str, &'static str),
    line: u32,
) {
    for id in ids {
        let bare = written(introducer, &format!("{directive} {id}"));
        let fix = written(introducer, &format!("{directive} {id}: <why>"));
        warnings.push(ExclusionWarning {
            message: format!(
                "Undocumented exclusion at {file}:{line} — {bare}\n  Fix: Add a reason — {fix}"
            ),
            file: file.to_string(),
            line,
            kind: WarningKind::Undocumented,
            introducer,
            rule_id: Some(id.clone()),
        });
    }
}

/// What a dialect that can parse its own language blanks before the kernel's mask runs
/// (`ParseExclusionOptions.mask`): `(source text, file path) -> text`.
pub type MaskNonComment<'a> = &'a dyn Fn(&str, &str) -> String;

/// How `parseExclusionComments` reads a file by its path: `CODE_LIKE.test(filePath)`, then
/// `MARKDOWN_LIKE.test(filePath)` where it is not code, decide the default mask, and
/// `htmlFormsApply(filePath)` (`!CODE_LIKE.test(filePath)`) whether the HTML forms are read. Each
/// test reads the path again, so a path the host holds is written for each (finding 5874).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Classified {
    pub code: bool,
    pub markdown: bool,
    pub html: bool,
}

impl Classified {
    /// `filePath`'s, read as text each time.
    pub fn of(file_path: &str) -> Self {
        Self {
            code: is_code_like(file_path),
            markdown: is_markdown_like(file_path),
            html: !is_code_like(file_path),
        }
    }
}

/// `parseExclusionComments(sourceText, filePath, { mask })`
pub fn parse_exclusion_comments(
    source: &str,
    file_path: &str,
    mask: Option<MaskNonComment>,
) -> ParseResult {
    parse_classified(source, file_path, Classified::of(file_path), mask)
}

/// [`parse_exclusion_comments`] of a file whose path was read as `class` says; `file_path` is what
/// its comments and warnings name.
pub fn parse_classified(
    source: &str,
    file_path: &str,
    class: Classified,
    mask: Option<MaskNonComment>,
) -> ParseResult {
    // No mask adds the word, so a text without it has no directive. (JavaScript reads on; the
    // answer is the same.)
    if !source.contains("eess-exclude") {
        return ParseResult::default();
    }
    let lent = mask.map(|injected| injected(source, file_path));
    let text = lent.as_deref().unwrap_or(source);
    let (masked, in_braces) = if class.code && may_hold_jsx(file_path) {
        mask_jsx(text)
    } else if class.code {
        (mask_non_comment_spans(text), Vec::new())
    } else if class.markdown {
        (mask_markdown_code_spans(text), Vec::new())
    } else {
        (mask_everything(text), Vec::new())
    };
    let lines = masked
        .split('\n')
        .enumerate()
        .map(|(i, line)| (u32::try_from(i + 1).unwrap_or(u32::MAX), line));
    scan_lines(lines, in_braces, file_path, SLASHES, (class.html, false))
}

/// The directives of a file whose language the kernel cannot lex (ADR-012, the amendment of
/// 2026-12-19): read from `comments`, what the dialect's own lexer found to be comments in it, each
/// with its line (from 1, in the file's order) and its text from `introducer` (Python's `#`) to the
/// end of its line. A lent text is read only where it begins with the introducer (blanks before it
/// aside): a whole line lent by mistake, a `#` in a string on it, is no comment. The three directives are read after the introducer as they are after `//`, and
/// the HTML forms are not read. The kernel's masks are not applied: no mask of the kernel's lexes
/// such a language (the code-like one takes an apostrophe in a comment for a string), and what is a
/// comment is what the dialect's tokens say. `file_path` is what the comments and warnings name.
pub fn parse_lexed_comments<'c>(
    comments: impl IntoIterator<Item = (u32, &'c str)>,
    file_path: &str,
    introducer: &'static str,
) -> ParseResult {
    let lines = comments.into_iter();
    scan_lines(lines, Vec::new(), file_path, introducer, (false, true))
}

/// The directives of `lines`, each with its line number, read after `introducer`: its first, where a
/// line's other text is blanked (a mask's output), or where `anchored` only one the line begins with
/// (a lent comment); and in the HTML forms where `html`. With them those `in_braces`, each at the line its braces close
/// on. `parseExclusionComments`' loop.
fn scan_lines<'l>(
    lines: impl Iterator<Item = (u32, &'l str)>,
    in_braces: Vec<JsxWaiver>,
    file_path: &str,
    introducer: &'static str,
    (html, anchored): (bool, bool),
) -> ParseResult {
    let mut scan = Scan {
        file: file_path,
        introducer,
        result: ParseResult::default(),
        open: Vec::new(),
    };
    let mut in_braces = in_braces.into_iter().peekable();
    for (line_num, line) in lines {
        while let Some(waiver) = in_braces.next_if(|w| w.line <= line_num) {
            scan.introducer = BRACES;
            let text = waiver.text.as_str();
            scan.line(text, waiver.line, Some(text), (false, false));
            scan.introducer = introducer;
        }
        if !line.contains("eess-exclude") {
            continue;
        }
        let body = if anchored {
            line.trim_start_matches([' ', '\t'])
                .strip_prefix(introducer)
        } else {
            line.find(introducer)
                .map(|at| &line[at + introducer.len()..])
        };
        scan.line(line, line_num, body, (html, anchored));
    }
    scan.unclosed()
}

/// One file's directives as they are read, line by line (`parseExclusionComments`' loop).
struct Scan<'f> {
    file: &'f str,
    /// What opens a comment in the file, as what is said of a directive writes one.
    introducer: &'static str,
    result: ParseResult,
    /// The blocks open, innermost last: each the comments of one `eess-exclude-start`.
    open: Vec<Vec<ExclusionComment>>,
}

impl Scan<'_> {
    /// One line that names a directive, `body` what follows its introducer.
    fn line(
        &mut self,
        line: &str,
        line_num: u32,
        body: Option<&str>,
        (html, anchored): (bool, bool),
    ) {
        let p = patterns();
        if body.is_some_and(|b| p.block_end.find(b).is_some())
            || (html && p.html_end.find(line).is_some())
        {
            self.block_end(line_num);
            return;
        }
        let start = body
            .and_then(|b| group(&p.block_start, b))
            .or_else(|| html.then(|| group(&p.html_start, line)).flatten());
        if let Some(content) = start {
            self.block_start(&content.unwrap_or_default(), line_num);
            return;
        }
        let single = body
            .and_then(|b| group(&p.single, b))
            .or_else(|| html.then(|| group(&p.html_single, line)).flatten());
        if let Some(Some(content)) = single {
            self.single_line(&content, line_num);
        } else if anchored {
            self.not_read(body.unwrap_or_default(), line_num);
        }
    }

    fn malformed(&mut self, message: String, line: u32) {
        self.result.warnings.push(ExclusionWarning {
            message,
            file: self.file.to_string(),
            line,
            kind: WarningKind::Malformed,
            introducer: self.introducer,
            rule_id: None,
        });
    }

    fn comments(
        &self,
        ids: Vec<String>,
        reason: &str,
        line: u32,
        is_block: bool,
    ) -> Vec<ExclusionComment> {
        ids.into_iter()
            .map(|rule_id| ExclusionComment {
                rule_id,
                reason: reason.to_string(),
                file: self.file.to_string(),
                line,
                is_block,
                end_line: None,
            })
            .collect()
    }

    /// A lent comment that names a directive and is none, said to the rule of each id it names: one dropped in
    /// silence leaves its author with a finding they waived and no reason why (ADR-009 rule 1).
    fn not_read(&mut self, comment: &str, line: u32) {
        let Some((before, named)) = comment.split_once("eess-exclude") else {
            return;
        };
        if before.trim().is_empty() && (named.trim().is_empty() || named.starts_with(':')) {
            self.names_no_rule(line);
            return;
        }
        let named = named.strip_prefix("-start").unwrap_or(named);
        if !named.starts_with([' ', '\t']) {
            return;
        }
        let (file, introducer) = (self.file, self.introducer);
        for id in ids_and_reason(named).0 {
            self.result.warnings.push(ExclusionWarning {
                message: format!(
                    "The comment at {file}:{line} names eess-exclude for '{id}' and waives nothing: a waiver is a comment that begins with it. Fix: write {introducer} eess-exclude {id}: <why> as a comment of its own, on the line above the one it is to waive."
                ),
                file: file.to_string(),
                line,
                kind: WarningKind::Unread,
                introducer,
                rule_id: Some(id),
            });
        }
    }

    /// A lent directive that names no rule, which waives nothing.
    fn names_no_rule(&mut self, line: u32) {
        let (file, introducer) = (self.file, self.introducer);
        let message = format!(
            "The waiver at {file}:{line} names no rule, so it waives nothing. Fix: write {introducer} eess-exclude <rule-id>: <why>, with the id of the rule it is to waive."
        );
        self.malformed(message, line);
    }

    /// Whether the file's comments were lent by a dialect's lexer: what is said of them alone, stock never said.
    fn lent(&self) -> bool {
        self.introducer != SLASHES && self.introducer != BRACES
    }

    /// The ids and the reason of a directive. In a lent comment `<why>` is none: it is what eess prints where the reason goes.
    fn read(&self, content: &str) -> (Vec<String>, String) {
        let (ids, reason) = ids_and_reason(content);
        let unwritten = self.lent() && reason == "<why>";
        (ids, if unwritten { String::new() } else { reason })
    }

    /// `handleBlockEnd`: the innermost open block ends here.
    fn block_end(&mut self, line: u32) {
        match self.open.pop() {
            None => self.malformed("eess-exclude-end without matching start".to_string(), line),
            Some(frame) => {
                for mut comment in frame {
                    comment.end_line = Some(line);
                    self.result.exclusions.push(comment);
                }
            }
        }
    }

    /// `handleBlockStart`: a block opens, whatever is wrong with it.
    fn block_start(&mut self, content: &str, line: u32) {
        let (ids, reason) = self.read(content);
        if ids.is_empty() {
            let fix = written(self.introducer, "eess-exclude-start <rule-id>: <why>");
            self.malformed(format!("eess-exclude-start names no rule id. Fix: write {fix}, or delete the directive and its matching -end."), line);
        } else if reason.is_empty() {
            warn_undocumented(
                &mut self.result.warnings,
                &ids,
                "eess-exclude-start",
                (self.file, self.introducer),
                line,
            );
        } else {
            for id in &ids {
                if self.open.iter().flatten().any(|c| &c.rule_id == id) {
                    self.malformed(format!("eess-exclude-start for '{id}' is already open — the enclosing block covers this region. Fix: remove this directive, or close the enclosing block first if the nesting was unintended."), line);
                }
            }
        }
        let frame = self.comments(ids, &reason, line, true);
        self.open.push(frame);
    }

    /// `handleSingleLine`: a directive for the next line.
    fn single_line(&mut self, content: &str, line: u32) {
        if content.is_empty() || content.starts_with("-start") || content.starts_with("-end") {
            return;
        }
        let (ids, reason) = self.read(content);
        if ids.is_empty() && self.lent() {
            self.names_no_rule(line);
            return;
        }
        if reason.is_empty() {
            warn_undocumented(
                &mut self.result.warnings,
                &ids,
                "eess-exclude",
                (self.file, self.introducer),
                line,
            );
        }
        let comments = self.comments(ids, &reason, line, false);
        self.result.exclusions.extend(comments);
    }

    /// The file read: a block still open is malformed, each of its comments named.
    fn unclosed(mut self) -> ParseResult {
        for frame in std::mem::take(&mut self.open) {
            for comment in frame {
                self.malformed(
                    format!(
                        "eess-exclude-start without matching end for rule '{}'",
                        comment.rule_id
                    ),
                    comment.line,
                );
            }
        }
        self.result
    }
}

/// [`comment_covers`] a finding at `line` about what ends at `to`: a comment above any line of that covers it too, for its
/// author may write it above the `def` and not above the first decorator (bug 0859).
pub fn comment_covers_to(comment: &ExclusionComment, (line, to): (u32, u32)) -> bool {
    comment_covers(comment, line) || (!comment.is_block && (line..to).contains(&comment.line))
}

/// Whether a comment reaches a line: a block its whole region, a single directive the next line.
pub fn comment_covers(comment: &ExclusionComment, line: u32) -> bool {
    if comment.is_block {
        comment
            .end_line
            .is_some_and(|end| line >= comment.line && line <= end)
    } else {
        line == comment.line + 1
    }
}

/// `isExcludedByComment` for one comment.
pub fn excludes(comment: &ExclusionComment, violation: &Violation) -> bool {
    violation
        .rule_id
        .as_deref()
        .is_some_and(|id| !id.is_empty() && comment.rule_id == id)
        && comment.file == violation.file
        && comment_covers(comment, violation.line)
}

/// `isExcludedByComment(violation, comments)`
pub fn is_excluded_by_comment(violation: &Violation, comments: &[ExclusionComment]) -> bool {
    comments.iter().any(|c| excludes(c, violation))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a dialect's lexer hands over of a Python file: its comments, each with its line.
    fn lexed(comments: &[(u32, &str)]) -> ParseResult {
        parse_lexed_comments(comments.iter().copied(), "/p/app.py", "#")
    }

    fn waived(parsed: &ParseResult) -> Vec<(&str, &str, u32, bool, Option<u32>)> {
        parsed
            .exclusions
            .iter()
            .map(|c| {
                (
                    c.rule_id.as_str(),
                    c.reason.as_str(),
                    c.line,
                    c.is_block,
                    c.end_line,
                )
            })
            .collect()
    }

    #[test]
    fn a_lexed_comment_holds_the_three_directives_after_its_introducer() {
        let parsed = lexed(&[
            (2, "# eess-exclude py/silent: the cache is best effort"),
            (5, "#eess-exclude a, b: two rules, one reason"),
            (8, "# eess-exclude-start py/hints: generated"),
            (12, "# eess-exclude-end"),
        ]);
        assert_eq!(
            waived(&parsed),
            [
                ("py/silent", "the cache is best effort", 2, false, None),
                ("a", "two rules, one reason", 5, false, None),
                ("b", "two rules, one reason", 5, false, None),
                ("py/hints", "generated", 8, true, Some(12)),
            ]
        );
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
        // A single directive covers the next line, as `//`'s does; a region its lines.
        let single = &parsed.exclusions[0];
        assert!(comment_covers(single, 3) && !comment_covers(single, 2));
        assert!(comment_covers(&parsed.exclusions[3], 10));
    }

    #[test]
    fn what_follows_another_word_or_another_form_is_no_directive() {
        let parsed = lexed(&[
            // What the comment begins with is the comment: a waiver after a type ignore is not read,
            // as `// x // eess-exclude` is not.
            (
                1,
                "# type: ignore  # eess-exclude a: after another instruction",
            ),
            (2, "# see eess-exclude a: prose that names it"),
            // Neither `//` nor the HTML form opens a directive in a comment of `#`.
            (3, "# // eess-exclude a: a slash form"),
            (4, "# <!-- eess-exclude a: an HTML form -->"),
            (5, "# <!-- eess-exclude-start a: an HTML region -->"),
            (6, "#! eess-exclude a: a shebang's mark"),
        ]);
        assert_eq!(waived(&parsed), []);
        // Each is said, to the rule of the id it names, never dropped in silence (plan 0686, task 43).
        let said = |w: &ExclusionWarning| (w.kind, w.line, w.rule_id.clone());
        let said: Vec<_> = parsed.warnings.iter().map(said).collect();
        let unread = |line| (WarningKind::Unread, line, Some("a".to_owned()));
        assert_eq!(said, [1, 2, 3, 4, 5, 6].map(unread));
        assert_eq!(
            parsed.warnings[0].message,
            "The comment at /p/app.py:1 names eess-exclude for 'a' and waives nothing: a waiver is a comment that begins with it. Fix: write # eess-exclude a: <why> as a comment of its own, on the line above the one it is to waive."
        );
        // Another word is no directive, and an end that is not read leaves its region open, which is said of its start.
        let parsed = lexed(&[
            (1, "# see eess-exclude"),
            (2, "# eess-excluded a: another word"),
            (3, "# fmt: on  # eess-exclude-end"),
        ]);
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
        // Each rule of a list is told.
        let parsed = lexed(&[(1, "# noqa  # eess-exclude-start a, b: why")]);
        let ids: Vec<_> = parsed
            .warnings
            .iter()
            .filter_map(|w| w.rule_id.as_deref())
            .collect();
        assert_eq!(ids, ["a", "b"]);
    }

    #[test]
    fn what_is_wrong_with_a_lexed_directive_is_said_as_its_file_writes_one() {
        let parsed = lexed(&[
            (1, "# eess-exclude py/silent"),
            (3, "# eess-exclude-start"),
            (4, "# eess-exclude-end"),
            (6, "# eess-exclude-start py/hints: never closed"),
        ]);
        // A directive with no reason is read, and reported (the kernel's rule for every dialect).
        assert_eq!(waived(&parsed), [("py/silent", "", 1, false, None)]);
        let said: Vec<(WarningKind, u32, &str, &str)> = parsed
            .warnings
            .iter()
            .map(|w| (w.kind, w.line, w.message.as_str(), w.introducer))
            .collect();
        assert_eq!(
            said,
            [
                (
                    WarningKind::Undocumented,
                    1,
                    "Undocumented exclusion at /p/app.py:1 — # eess-exclude py/silent\n  Fix: Add a reason — # eess-exclude py/silent: <why>",
                    "#"
                ),
                (
                    WarningKind::Malformed,
                    3,
                    "eess-exclude-start names no rule id. Fix: write # eess-exclude-start <rule-id>: <why>, or delete the directive and its matching -end.",
                    "#"
                ),
                (
                    WarningKind::Malformed,
                    6,
                    "eess-exclude-start without matching end for rule 'py/hints'",
                    "#"
                ),
            ]
        );
    }

    /// A lent text is a comment only where it begins with the introducer: a whole line lent by mistake,
    /// a `#` in a string on it, waives nothing (the architecture review of #398, its F1), and blanks
    /// before the introducer are no text.
    #[test]
    fn a_lent_text_that_does_not_begin_with_the_introducer_is_no_comment() {
        let parsed = lexed(&[
            (1, "s = '# eess-exclude a: inside a string'"),
            (2, "x = 1  # eess-exclude a: a whole line, not its comment"),
            (4, "  \t# eess-exclude b: blanks before it"),
        ]);
        assert_eq!(waived(&parsed), [("b", "blanks before it", 4, false, None)]);
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
    }

    /// The class is the dialect's to ask for: by its path alone a `.py` file is one the kernel cannot
    /// lex, and yields no directive whatever its text (ADR-012, property 2, bug 0419), and a file the
    /// kernel lexes says its warnings with `//` as before.
    #[test]
    fn a_path_alone_never_asks_for_the_lexed_class() {
        let text = "# eess-exclude py/silent: a real comment\ntry: pass\n";
        assert_eq!(
            parse_exclusion_comments(text, "/p/app.py", None),
            ParseResult::default()
        );
        let ts = parse_exclusion_comments("// eess-exclude r\nx\n", "/p/a.ts", None);
        assert_eq!(ts.warnings.len(), 1);
        assert_eq!(ts.warnings[0].introducer, "//");
        assert!(ts.warnings[0].message.contains("— // eess-exclude r\n"));
    }

    fn page(text: &str) -> ParseResult {
        parse_exclusion_comments(text, "/p/page.tsx", None)
    }

    /// Bug 1171: the one comment JSX has between two tags is a block comment alone in its braces.
    #[test]
    fn a_waiver_in_jsx_braces_is_read_and_covers_the_line_after_its_comment() {
        for (text, line) in [
            ("<p>\n{/* eess-exclude r: why */}\n<b/></p>", 2),
            ("<p>\n{ /* eess-exclude r: why */ }\n<b/></p>", 2),
            ("<p><i>x</i> {/* eess-exclude r: why */}\n<b/></p>", 1),
            ("<p><i a={1} /> {/* eess-exclude r: why */}\n<b/></p>", 1),
            ("<p>\n{/*\n  eess-exclude r: why\n*/}\n<b/></p>", 4),
            ("<p>\n{\n/* eess-exclude r: why */\n}\n<b/></p>", 4),
        ] {
            assert_eq!(
                waived(&page(text)),
                [("r", "why", line, false, None)],
                "{text}"
            );
        }
        let long = page("<p>\n{/* eess-exclude a, b: why,\n     and more */}\n<b/></p>");
        assert_eq!(
            waived(&long),
            [
                ("a", "why, and more", 3, false, None),
                ("b", "why, and more", 3, false, None)
            ]
        );
        // Behind a tag a `//` comment is read as behind anything else (bug 1174).
        for before in [
            "<i>x</i>",
            "<i a={1} />",
            "<i a={() => { b({ c: 1 }) }}\n/>",
            "<i { ...a } />",
            "<i a=\"1\" />",
            "<></>",
        ] {
            let text = format!("const a = {before} // eess-exclude r: why\nbad(a)\n");
            let read = page(&text);
            let line = u32::try_from(before.lines().count()).unwrap();
            assert_eq!(waived(&read), [("r", "why", line, false, None)], "{before}");
        }
        // Its own words may hold a `//`, and a `//` comment behind it is no part of it.
        let link = page("{/* eess-exclude r: see https://a.b // eess-exclude q: c */}\n<b/>");
        assert_eq!(
            waived(&link),
            [("r", "see https://a.b // eess-exclude q: c", 1, false, None)]
        );
    }

    /// The other side of bug 1174: an expression is one still where no tag's slash can stand. Taken for a tag's, a quote in
    /// it would open a string and hide the waivers behind it, and a `//` in it would be a comment nobody wrote.
    #[test]
    fn an_expression_that_begins_like_a_tags_end_is_no_tag() {
        let after = ".test(b) // eess-exclude r: why\nbad(a)\n// eess-exclude q: why\n";
        let read = |before: &str, expression: &str| {
            let text = format!("{before}{expression}{after}");
            let at = before.matches('\n').count();
            let line = |n: usize| u32::try_from(at + n).unwrap();
            let expected = [
                ("r", "why", line(1), false, None),
                ("q", "why", line(3), false, None),
            ];
            assert_eq!(waived(&page(&text)), expected, "{text}");
        };
        for before in [
            "if (a) {}\n",
            "f = <i a={1} />\nfor (;;) {}\n",
            "const b = ",
            "if (n < ",
        ] {
            for expression in ["/>['\"`]/", "/>[//eess-exclude p: r]/", "/['`]x/"] {
                read(before, expression);
            }
        }
        read("type A = { b: 1 }\n", "/['`]x/");
    }

    #[test]
    fn a_region_may_open_and_close_in_either_form() {
        let region = "{/* eess-exclude-start r: why */}\n<b/>\n{/* eess-exclude-end */}\n";
        assert_eq!(waived(&page(region)), [("r", "why", 1, true, Some(3))]);
        let mixed = "// eess-exclude-start r: why\n<b/>\n{/* eess-exclude-end */}\n";
        assert_eq!(waived(&page(mixed)), [("r", "why", 1, true, Some(3))]);
        assert!(page(region).warnings.is_empty() && page(mixed).warnings.is_empty());
    }

    /// Bug 0154 stands: a block comment is no directive but where it is all its braces hold, in a file that may hold
    /// JSX, and it must begin with the directive.
    #[test]
    fn no_other_block_comment_is_a_waiver() {
        for text in [
            "/* eess-exclude r: why */\nx\n",
            "<b /* eess-exclude r: why */\n c={1} />\n",
            "{/* eess-exclude r: why */ x}\n",
            "{x /* eess-exclude r: why */}\n",
            "{/* see eess-exclude r: why */}\nx\n",
            "{/** eess-exclude r: why */}\nx\n",
            "// {/* eess-exclude r: why */}\nx\n",
            "const s = '{/* eess-exclude r: why */}'\nx\n",
            "const s = `{/* eess-exclude r: why */}`\nx\n",
        ] {
            assert_eq!(page(text), ParseResult::default(), "{text}");
        }
        let braces = "{/* eess-exclude r: why */}\nx\n";
        for (file, read) in [
            ("a.tsx", 1),
            ("a.jsx", 1),
            ("a.js", 1),
            ("a.mjs", 1),
            ("a.cjs", 1),
            ("a.ts", 0),
            ("a.mts", 0),
            ("a.cts", 0),
            ("a.vue", 0),
            ("a.svelte", 0),
            ("a.md", 0),
            ("a.yml", 0),
        ] {
            assert_eq!(
                parse_exclusion_comments(braces, file, None)
                    .exclusions
                    .len(),
                read,
                "{file}"
            );
        }
    }

    /// What is said of one is written as one: `// …` between two tags is text on the page.
    #[test]
    fn what_is_said_of_a_waiver_in_braces_is_written_in_braces() {
        let bare = page(
            "{/* eess-exclude r */}\n<b/>\n{/* eess-exclude-start */}\n{/* eess-exclude-end */}\n// eess-exclude q\n",
        );
        let said: Vec<_> = bare
            .warnings
            .iter()
            .map(|w| (w.line, w.message.as_str()))
            .collect();
        assert_eq!(
            said,
            [
                (
                    1,
                    "Undocumented exclusion at /p/page.tsx:1 — {/* eess-exclude r */}\n  Fix: Add a reason — {/* eess-exclude r: <why> */}"
                ),
                (
                    3,
                    "eess-exclude-start names no rule id. Fix: write {/* eess-exclude-start <rule-id>: <why> */}, or delete the directive and its matching -end."
                ),
                (
                    5,
                    "Undocumented exclusion at /p/page.tsx:5 — // eess-exclude q\n  Fix: Add a reason — // eess-exclude q: <why>"
                ),
            ]
        );
    }
}
