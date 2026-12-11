//! eess-md's choice between the two readings of a document that opens with a `---` block, in one
//! place: `parseFresh`, `notFrontMatterBecause` and `yamlRefusal` (`packages/md/src/model/prose.ts`).
//!
//! A line-1 `---` block is front matter only if it is a YAML mapping holding nothing a Markdown
//! reader checks (a task box, a link into the repository); otherwise the whole document is read as
//! Markdown. Every path in this crate that parses a document asks here.
use crate::num::i64_of;
use markdown::mdast::{Node, Yaml};
use markdown::{Constructs, ParseOptions};

/// The parser options for one reading. eess-md reads YAML front matter only; this parser's
/// `frontmatter` construct also reads TOML (`+++`), so a text that opens with `+++` is read with the
/// construct off and its block stays Markdown, as in eess-md.
pub fn options(text: &str, front_matter: bool) -> ParseOptions {
    let toml = text.starts_with("+++") || text.starts_with("\u{feff}+++");
    ParseOptions {
        constructs: Constructs {
            frontmatter: front_matter && !toml,
            ..Constructs::gfm()
        },
        ..ParseOptions::gfm()
    }
}

/// The line-1 `---` block of the front-matter reading, if it has one.
pub fn block(front_matter_reading: &Node) -> Option<&Yaml> {
    match front_matter_reading.children().and_then(|c| c.first()) {
        Some(Node::Yaml(block)) => Some(block),
        _ => None,
    }
}

/// The block's first and last line (eess-md: `position?.start.line ?? 1`, `position?.end.line ?? 1`).
pub fn lines(block: &Yaml) -> (usize, usize) {
    block
        .position
        .as_ref()
        .map_or((1, 1), |p| (p.start.line, p.end.line))
}

/// `yamlRefusal`: why the block is not a YAML mapping front matter can be, from its YAML alone.
///
/// eess-md reads the block with the `yaml` package's `parseDocument`; [`crate::yaml`] is a port of
/// that reading, so the message is eess-md's: the package's first error with its code and line, or
/// that the block is not a mapping or holds no key. Measured against the package: 353 distinct
/// blocks of eess, the adopter, the adversarial fixtures and the recorded cases, 418 hand-written
/// blocks reaching every error code, and 180,000 generated ones, every message equal (finding
/// 4693). A block nested deeper than the port follows (100 levels) is refused as not front
/// matter, naming no code (finding 4764).
pub fn yaml_refusal(value: &str) -> Option<String> {
    yaml_refusal_at(value, None)
}

/// [`yaml_refusal`] for the block starting at line `start` (its `---` line): an error's line is
/// counted in the document, as eess-md counts it (the package's line plus `start`, which is 1 when
/// unknown).
pub fn yaml_refusal_at(value: &str, start: Option<usize>) -> Option<String> {
    let start = i64_of(start.unwrap_or(1));
    match crate::yaml::judge(value) {
        Ok(crate::yaml::Verdict::Error { code, line }) => Some(format!(
            "its YAML does not parse ({code} at line {})",
            line + start
        )),
        Ok(crate::yaml::Verdict::NotMap) => Some("it is not a YAML mapping".to_string()),
        Ok(crate::yaml::Verdict::NoKey) => Some("it holds no key".to_string()),
        Ok(crate::yaml::Verdict::Map) => None,
        Err(crate::yaml::Declined::TooDeep) => {
            Some("its YAML nests deeper than eess-md-native reads".to_string())
        }
        Err(crate::yaml::Declined::Internal) => {
            Some("its YAML reaches a state eess-md-native does not read".to_string())
        }
    }
}

/// Whether the choice needs the plain reading. A block with no `[` holds neither a task box nor a
/// link into the repository (an autolink is always external), so valid YAML is front matter
/// without a second parse.
pub fn plain_reading_needed(block: &Yaml) -> bool {
    block.value.contains('[') || yaml_refusal(&block.value).is_some()
}

/// `notFrontMatterBecause`, asked only when [`plain_reading_needed`]: why the block is read as
/// Markdown, or `None` when it is front matter. `whole` is the plain reading.
pub fn not_front_matter_because(block: &Yaml, whole: &Node) -> Option<String> {
    let (from, to) = lines(block);
    yaml_refusal_at(&block.value, Some(from))
        .or_else(|| crate::docs::checked_markdown_message(whole, from, to))
}

#[cfg(test)]
mod tests {
    use super::yaml_refusal_at;

    /// A duplicated key is named as eess-md's YAML reader names it, at the key's line in the
    /// document (finding 4693), and so is any other error.
    #[test]
    fn a_duplicated_key_is_named_at_its_line() {
        assert_eq!(
            yaml_refusal_at("title: a\ntitle: b", Some(1)).as_deref(),
            Some("its YAML does not parse (DUPLICATE_KEY at line 3)")
        );
        assert_eq!(
            yaml_refusal_at("a: 1\nb:\n  c: 2\nb:\n  c: 3", Some(1)).as_deref(),
            Some("its YAML does not parse (DUPLICATE_KEY at line 5)")
        );
        assert_eq!(
            yaml_refusal_at("a: [1", Some(1)).as_deref(),
            Some("its YAML does not parse (BAD_INDENT at line 2)")
        );
    }

    /// One block per error code of the `yaml` package, and one per other verdict. Every expected
    /// string is the real package's: stock eess-md's `yamlRefusal` (yaml 2.9.0) run on the block
    /// with its `---` at line 1.
    #[test]
    fn every_error_code_is_named_as_the_yaml_package_names_it() {
        let long_key = format!("a: 1\n{}: 2", "k".repeat(1025));
        let cases: &[(&str, Option<&str>)] = &[
            (
                "a: 1\nb: &x *y",
                Some("its YAML does not parse (ALIAS_PROPS at line 3)"),
            ),
            (
                "a: 1\nb: *",
                Some("its YAML does not parse (BAD_ALIAS at line 3)"),
            ),
            (
                "%YAML\n--- a: 1",
                Some("its YAML does not parse (BAD_DIRECTIVE at line 2)"),
            ),
            (
                "a: 1\nb: \"\\q\"",
                Some("its YAML does not parse (BAD_DQ_ESCAPE at line 3)"),
            ),
            (
                "a:\n  b: 1\n c: 2",
                Some("its YAML does not parse (BAD_INDENT at line 4)"),
            ),
            (
                "a: 1\n&x ? b\n: c",
                Some("its YAML does not parse (BAD_PROP_ORDER at line 3)"),
            ),
            (
                "a: 1\nb: @c",
                Some("its YAML does not parse (BAD_SCALAR_START at line 3)"),
            ),
            (
                "a: 1\nb: c: d",
                Some("its YAML does not parse (BLOCK_AS_IMPLICIT_KEY at line 3)"),
            ),
            (
                "a: 1\nb: {c: - d}",
                Some("its YAML does not parse (BLOCK_IN_FLOW at line 3)"),
            ),
            (
                "a: 1\nb: 2\na: 3",
                Some("its YAML does not parse (DUPLICATE_KEY at line 4)"),
            ),
            (
                "1: a\n1.0: b",
                Some("its YAML does not parse (DUPLICATE_KEY at line 3)"),
            ),
            (
                "[a]: c\n\n[a, b]: d",
                Some("its YAML does not parse (IMPOSSIBLE at line 4)"),
            ),
            (
                &long_key,
                Some("its YAML does not parse (KEY_OVER_1024_CHARS at line 3)"),
            ),
            (
                "a: 1\nb",
                Some("its YAML does not parse (MISSING_CHAR at line 3)"),
            ),
            (
                "a: 1\n\"b\nc\": 2",
                Some("its YAML does not parse (MULTILINE_IMPLICIT_KEY at line 3)"),
            ),
            (
                "a: 1\nb: &x &y c",
                Some("its YAML does not parse (MULTIPLE_ANCHORS at line 3)"),
            ),
            (
                "a: 1\n---\nb: 2",
                Some("its YAML does not parse (MULTIPLE_DOCS at line 3)"),
            ),
            (
                "a: 1\nb: !x !y c",
                Some("its YAML does not parse (MULTIPLE_TAGS at line 3)"),
            ),
            (
                "a:\n\tb: 1",
                Some("its YAML does not parse (TAB_AS_INDENT at line 3)"),
            ),
            (
                "a: 1\nb: !e!c d",
                Some("its YAML does not parse (TAG_RESOLVE_FAILED at line 3)"),
            ),
            (
                "a: 1\n]",
                Some("its YAML does not parse (UNEXPECTED_TOKEN at line 3)"),
            ),
            (
                "a: 1\r\nb: 2\r\na: 3",
                Some("its YAML does not parse (DUPLICATE_KEY at line 4)"),
            ),
            (
                "a: \"😀😀\"\nb: 1\nb: 2",
                Some("its YAML does not parse (DUPLICATE_KEY at line 4)"),
            ),
            ("- a\n- b", Some("it is not a YAML mapping")),
            ("{}", Some("it holds no key")),
            ("title: a\ntags: [b, c]", None),
        ];
        for (block, want) in cases {
            assert_eq!(
                yaml_refusal_at(block, Some(1)).as_deref(),
                *want,
                "{block:?}"
            );
        }
    }

    /// Finding 4764: a block nested 450 levels deep gets the `yaml` package's own verdict, in each
    /// shape (composed on a thread with a stack sized for it); a block past the port's bound (500
    /// stack entries, below the 606 levels where the package itself stopped earliest) is refused,
    /// naming no code. Every expected string is stock eess-md's `yamlRefusal` (yaml 2.9.0) on the
    /// same block (`.harness-data/mdgates/probes/yaml-refusal.cjs`). Before, every block past 100
    /// levels was refused.
    #[test]
    fn a_deep_block_gets_the_yaml_package_s_verdict() {
        let n = 450;
        let flow_seq =
            |n: usize, close: usize| format!("a: {}1{}", "[".repeat(n), "]".repeat(close));
        let block_map = |n: usize| {
            (0..n)
                .map(|i| format!("{}k{i}:", " ".repeat(i)))
                .collect::<Vec<_>>()
                .join("\n")
                + " 1"
        };
        let block_seq = "a:\n".to_string()
            + &(0..n)
                .map(|i| format!("{}-", " ".repeat(i + 1)))
                .collect::<Vec<_>>()
                .join("\n")
            + " 1";
        let cases: Vec<(String, Option<&str>)> = vec![
            (flow_seq(n, n), None),
            (format!("a: {}1{}", "{b: ".repeat(n), "}".repeat(n)), None),
            (block_map(n), None),
            (block_seq, None),
            (
                flow_seq(n, n - 1),
                Some("its YAML does not parse (BAD_INDENT at line 2)"),
            ),
            (
                format!("{}\n{}k{}: 2", block_map(n), " ".repeat(n - 1), n - 1),
                Some("its YAML does not parse (DUPLICATE_KEY at line 452)"),
            ),
            (
                format!("{}1{}", "[".repeat(n), "]".repeat(n)),
                Some("it is not a YAML mapping"),
            ),
            (
                flow_seq(600, 600),
                Some("its YAML nests deeper than eess-md-native reads"),
            ),
        ];
        for (block, expected) in cases {
            assert_eq!(
                yaml_refusal_at(&block, Some(1)).as_deref(),
                expected,
                "{}",
                &block[..40.min(block.len())]
            );
        }
    }
}
