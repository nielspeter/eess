//! `exclusion-comments.ts`: the `eess-exclude` waiver directives of one file.
//!
//! `// eess-exclude <id>[, <id>]: <why>` waives the next line; `// eess-exclude-start <ids>: <why>`
//! to `// eess-exclude-end` waives a region; the same three as `<!-- … -->` in a file that is not
//! code. A directive with no reason is read, and reported.
use std::sync::OnceLock;

use serde::Serialize;

use crate::js;
use crate::mask::{mask_everything, mask_markdown_code_spans, mask_non_comment_spans};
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
}

/// `ExclusionWarning`
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ExclusionWarning {
    pub message: String,
    pub file: String,
    pub line: u32,
    pub kind: WarningKind,
    /// The id an undocumented waiver names (`None` for a malformed directive): its finding belongs
    /// to the rule of that id, and to no other (bug 0815). Not a field of stock's warning, so not
    /// written.
    #[serde(skip)]
    pub rule_id: Option<String>,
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
    file: &str,
    line: u32,
) {
    for id in ids {
        warnings.push(ExclusionWarning {
            message: format!("Undocumented exclusion at {file}:{line} — // {directive} {id}\n  Fix: Add a reason — // {directive} {id}: <why>"),
            file: file.to_string(),
            line,
            kind: WarningKind::Undocumented,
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
    let default_mask: fn(&str) -> String = if class.code {
        mask_non_comment_spans
    } else if class.markdown {
        mask_markdown_code_spans
    } else {
        mask_everything
    };
    let masked = match mask {
        Some(injected) => default_mask(&injected(source, file_path)),
        None => default_mask(source),
    };
    let html = class.html;
    let p = patterns();
    let mut scan = Scan {
        file: file_path,
        result: ParseResult::default(),
        open: Vec::new(),
    };
    for (i, line) in masked.split('\n').enumerate() {
        if !line.contains("eess-exclude") {
            continue;
        }
        let line_num = u32::try_from(i + 1).unwrap_or(u32::MAX);
        let body = line.find("//").map(|at| &line[at + 2..]);
        if body.is_some_and(|b| p.block_end.find(b).is_some())
            || (html && p.html_end.find(line).is_some())
        {
            scan.block_end(line_num);
            continue;
        }
        let start = body
            .and_then(|b| group(&p.block_start, b))
            .or_else(|| html.then(|| group(&p.html_start, line)).flatten());
        if let Some(content) = start {
            scan.block_start(&content.unwrap_or_default(), line_num);
            continue;
        }
        let single = body
            .and_then(|b| group(&p.single, b))
            .or_else(|| html.then(|| group(&p.html_single, line)).flatten());
        if let Some(Some(content)) = single {
            scan.single_line(&content, line_num);
        }
    }
    scan.unclosed()
}

/// One file's directives as they are read, line by line (`parseExclusionComments`' loop).
struct Scan<'f> {
    file: &'f str,
    result: ParseResult,
    /// The blocks open, innermost last: each the comments of one `eess-exclude-start`.
    open: Vec<Vec<ExclusionComment>>,
}

impl Scan<'_> {
    fn malformed(&mut self, message: String, line: u32) {
        self.result.warnings.push(ExclusionWarning {
            message,
            file: self.file.to_string(),
            line,
            kind: WarningKind::Malformed,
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
        let (ids, reason) = ids_and_reason(content);
        if ids.is_empty() {
            self.malformed("eess-exclude-start names no rule id. Fix: write // eess-exclude-start <rule-id>: <why>, or delete the directive and its matching -end.".to_string(), line);
        } else if reason.is_empty() {
            warn_undocumented(
                &mut self.result.warnings,
                &ids,
                "eess-exclude-start",
                self.file,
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
        let (ids, reason) = ids_and_reason(content);
        if reason.is_empty() {
            warn_undocumented(
                &mut self.result.warnings,
                &ids,
                "eess-exclude",
                self.file,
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
