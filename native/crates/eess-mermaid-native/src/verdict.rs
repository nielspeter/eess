//! eess-mermaid's outcome table (plan 0413, `create-mermaid-parser.ts`' `verdictFor`, `mermaidLine`,
//! `blockLine`, `yamlError` and `syntaxError`): what eess makes of what Mermaid threw on a block.
//! Mermaid's own parser runs on the host (finding 4592), in a worker that posts one fact per block
//! and decides nothing; the verdict, its line, its message and its remedy are eess's, and decided
//! here (finding 5956, E25). Pinned by `native/conformance/cases/mermaid-verdicts/verdicts.json`.
use serde_json::{Value, json};

use crate::kind;

/// What the worker posts of one block: `{shape, locFirstLine, hashLine, langiumLines, yamlLine,
/// yamlText, message}`, the host having checked its shape (`readFact`).
pub struct Fact<'a> {
    pub shape: &'a str,
    pub loc_first_line: Option<f64>,
    pub hash_line: Option<f64>,
    pub langium_lines: Vec<f64>,
    pub yaml_line: Option<f64>,
    pub yaml_text: Option<&'a str>,
    pub message: &'a str,
}

impl<'a> Fact<'a> {
    /// The fact as the host hands it; `None` when it is not one (`readFact` refused it first).
    pub fn of(v: &'a Value) -> Option<Fact<'a>> {
        let line = |k: &str| match &v[k] {
            Value::Null => Some(None),
            Value::Number(n) => n.as_f64().map(Some),
            _ => None,
        };
        let yaml_text = match &v["yamlText"] {
            Value::Null => None,
            Value::String(s) => Some(s.as_str()),
            _ => return None,
        };
        Some(Fact {
            shape: v["shape"].as_str()?,
            loc_first_line: line("locFirstLine")?,
            hash_line: line("hashLine")?,
            langium_lines: v["langiumLines"]
                .as_array()?
                .iter()
                .map(Value::as_f64)
                .collect::<Option<Vec<f64>>>()?,
            yaml_line: line("yamlLine")?,
            yaml_text,
            message: v["message"].as_str()?,
        })
    }
}

/// What the parser throws for the batch (`MermaidParserFailure`), the block's index the host's.
#[derive(Debug, PartialEq)]
pub struct Failure {
    pub message: String,
    pub remedy: String,
}

/// `mermaidLine(fact)`: Mermaid's own line for an error, by shape; never read from the message.
fn mermaid_line(fact: &Fact<'_>) -> Option<f64> {
    match fact.shape {
        "jison" => fact
            .loc_first_line
            // A lexical error carries no `hash.loc`, and its `hash.line` counts from 0 (spike 0425).
            .or(fact
                .hash_line
                .map(|l| if mutant!(LexicalPlusOne) { l } else { l + 1.0 })),
        "langium" if !fact.langium_lines.is_empty() => Some(
            fact.langium_lines
                .iter()
                .copied()
                .fold(f64::INFINITY, f64::min),
        ),
        _ => None,
    }
}

/// `blockLine(text, fact)`: the block line of a syntax error (`mermaidLineMap(text)` of Mermaid's
/// own, `starts[line - 1] ?? null`), and Mermaid's own.
pub fn block_line(text: &str, fact: &Fact<'_>) -> (Option<u32>, Option<f64>) {
    let reported = mermaid_line(fact);
    let line = reported.and_then(|r| {
        let at = r - 1.0;
        if at < 0.0 || at.fract() != 0.0 {
            return None;
        }
        let starts = kind::line_starts(&kind::preprocessed(text));
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a whole number at or above 0; past the table it is no line"
        )]
        starts.get(at as usize).copied()
    });
    (line, reported)
}

/// A number as JSON writes JavaScript's: a whole one without a fraction.
fn number(n: f64) -> Value {
    if n.fract() != 0.0 || n.abs() >= 9.0e15 {
        return json!(n);
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a whole number well inside i64"
    )]
    let whole = n as i64;
    json!(whole)
}

fn reason(text: &str) -> String {
    kind::diagram_preamble(text)["reason"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

fn invalid(message: &str, line: Option<u32>, remedy: &str) -> Value {
    json!({ "outcome": "invalid", "message": message, "line": line, "remedy": remedy })
}

fn unrecognised(message: &str, remedy: &str) -> Value {
    json!({ "outcome": "unrecognised", "message": message, "remedy": remedy })
}

/// `SUPPRESSED`: a parse that resolved without a result.
pub fn suppressed() -> Failure {
    Failure {
        message: "`mermaid.parse` resolved without a result; is `suppressErrors` set?".into(),
        remedy: "Check that nothing sets Mermaid's `suppressErrors`: eess-mermaid needs \
                 `mermaid.parse` to throw on a broken block."
            .into(),
    }
}

/// `verdictFor(text, fact)`: Mermaid's acceptance always wins, and so does a syntax error it can
/// place, since Mermaid found a diagram to parse. Any other failure is read with the block's
/// preamble. A throw eess-mermaid cannot place is the instrument, never the author's error.
pub fn verdict_for(text: &str, fact: &Fact<'_>) -> Result<Value, Failure> {
    let message = fact.message;
    match fact.shape {
        // Under its mutant, Mermaid's acceptance is read only where the preamble declares a kind.
        "ok" if !mutant!(OkWins) || reason(text) == "declared" => {
            return Ok(json!({ "outcome": "valid" }));
        }
        "non-result" => return Err(suppressed()),
        "jison" | "langium" => return Ok(syntax_error(text, fact)),
        "yaml" => return Ok(yaml_error(text, fact)),
        _ => {}
    }
    match reason(text).as_str() {
        "unclosed-frontmatter" => {
            return Ok(invalid(
                message,
                Some(1),
                "Close the frontmatter with an un-indented `---` line, followed by a newline and \
                 the diagram.",
            ));
        }
        "unclosed-directive" => {
            return Ok(unrecognised(
                message,
                "A `%%{` directive is never closed with `}%%`: close it.",
            ));
        }
        "empty" => {
            return Ok(unrecognised(
                message,
                "The block is empty: write the diagram, or remove the block.",
            ));
        }
        "no-kind-after-preamble" => {
            return Ok(unrecognised(
                message,
                "The block declares no diagram after its directives, comments or frontmatter: \
                 add the diagram.",
            ));
        }
        _ => {}
    }
    if fact.shape == "unknown-diagram" {
        return Ok(unrecognised(
            message,
            "Check the spelling of the diagram kind, or this kind needs a newer `mermaid` or a \
             plugin.",
        ));
    }
    Err(Failure {
        message: format!(
            "Mermaid threw something eess-mermaid does not recognise as a syntax error: {message}"
        ),
        remedy: "If this block is wrong, fix it; otherwise report it to eess.".into(),
    })
}

/// `yamlError`: a YAML error claims a line only when the YAML js-yaml was given is the block's
/// frontmatter as the line map reads it, which starts on the block's second line. Mermaid also reads
/// a node's `@{ … }` data as YAML, counted on a snippet of its own; that error claims no line.
fn yaml_error(text: &str, fact: &Fact<'_>) -> Value {
    // `yamlText?.replace(/\n$/, '')`: one line break at the very end taken off.
    let given = fact.yaml_text.map(|t| t.strip_suffix('\n').unwrap_or(t));
    if let (Some(frontmatter), Some(given), Some(line)) =
        (kind::frontmatter_yaml(text), given, fact.yaml_line)
        && given == frontmatter
    {
        return json!({ "outcome": "invalid", "message": fact.message, "line": number(line + 2.0),
            "remedy": "Fix the frontmatter's YAML at this line; Mermaid's message is above." });
    }
    invalid(
        fact.message,
        None,
        "Mermaid could not read a YAML part of this block, its frontmatter or a node's `@{ … }` \
         data; its message is above.",
    )
}

/// `syntaxError`: the error on its block line, unless the line map cannot be trusted for the block.
fn syntax_error(text: &str, fact: &Fact<'_>) -> Value {
    let (line, reported) = block_line(text, fact);
    let remedy = "Fix the syntax at this line; Mermaid's message is above.";
    let said = reported.map_or_else(
        || "no line".to_string(),
        |r| format!("line {}", eess_kernel::js::number(r)),
    );
    // Mermaid reads frontmatter after a blank line or a comment, which the line map does not mirror
    // (bug 0435): the walk then calls it unclosed, and the mapped line would be wrong.
    if reason(text) == "unclosed-frontmatter" {
        let message = format!(
            "{}\nMermaid read frontmatter here that eess-mermaid's line map does not (after a blank \
             line or a comment); it reported {said}.",
            fact.message
        );
        return invalid(&message, None, remedy);
    }
    if kind::has_trailing_comment(text) {
        let message = format!(
            "{}\nMermaid's line count is unreliable in a block with a trailing `%%` comment; it \
             reported {said}.",
            fact.message
        );
        return invalid(&message, None, remedy);
    }
    invalid(fact.message, line, remedy)
}

/// The seam's answer to `{"op":"function","name":"mermaidVerdicts","texts","facts"}`: for each block
/// and its fact, `{"verdict"}` or `{"fails": {"message", "remedy"}}` (what the parser throws, the
/// host naming the block), and `"line"`, the block line of its syntax error (`blockLine(…).line`,
/// what the line canary reads).
pub fn verdicts_answer(texts: &[Value], facts: &[Value]) -> Value {
    if texts.len() != facts.len() {
        return json!({ "refused": "mermaidVerdicts() was given a fact per block that does not match its blocks" });
    }
    let mut answers = Vec::with_capacity(texts.len());
    for (text, fact) in texts.iter().zip(facts) {
        let (Some(text), Some(fact)) = (text.as_str(), Fact::of(fact)) else {
            return json!({ "refused": "mermaidVerdicts() was given a block that is not text or a fact that is not one" });
        };
        let (line, _) = block_line(text, &fact);
        answers.push(match verdict_for(text, &fact) {
            Ok(verdict) => json!({ "verdict": verdict, "line": line }),
            Err(f) => {
                json!({ "fails": { "message": f.message, "remedy": f.remedy }, "line": line })
            }
        });
    }
    json!({ "value": answers })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact(v: &Value) -> Fact<'_> {
        Fact::of(v).unwrap()
    }

    #[test]
    fn a_lexical_error_counts_its_line_from_zero() {
        let v = json!({ "shape": "jison", "locFirstLine": null, "hashLine": 1, "langiumLines": [],
            "yamlLine": null, "yamlText": null, "message": "m" });
        assert_eq!(
            block_line("flowchart TD\n  A --> B", &fact(&v)),
            (Some(2), Some(2.0))
        );
    }

    #[test]
    fn a_line_past_the_block_or_not_whole_is_no_line() {
        for n in [0.0, 2.5, 9.0, -1.0] {
            let v = json!({ "shape": "jison", "locFirstLine": n, "hashLine": null, "langiumLines": [],
                "yamlLine": null, "yamlText": null, "message": "m" });
            assert_eq!(block_line("flowchart TD", &fact(&v)).0, None, "{n}");
        }
    }

    #[test]
    fn a_fact_of_another_shape_is_refused() {
        let a = verdicts_answer(&[json!("x")], &[json!({ "shape": "ok" })]);
        assert!(a["refused"].is_string());
        let b = verdicts_answer(&[json!("x")], &[]);
        assert!(b["refused"].is_string());
    }
}
