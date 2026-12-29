//! A rule file's hand-written builder: an object whose `violations` is a function the rule file
//! wrote (`export default [{ violations: () => [] }]`). The CLIs call `violations()` and gate what
//! it returns (`finishPreset(builder.violations(), { report: 'return' })`). A native program cannot
//! run the function, so it stands in for the two texts whose result is known without running
//! anything, and declines every other text:
//!
//!   `() => []`                                     a bare array: no receipt
//!   `() => collectResult([], { <evidence> })`      a receipt, when the rule file imports
//!                                                  `collectResult` from `@nielspeter/eess` and
//!                                                  binds no other `collectResult`
//!
//! `<evidence>` is `key: value` pairs of `examined` (a whole number), `sourceEmpty`,
//! `declaredEmpty`, `notRun` (`true`/`false`), `undecided` (a whole number) and `deadGlob` (a
//! quoted string with no comma), as `collectResult` keeps them.
use crate::collect_result::{CollectResult, Evidence};

fn strip<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    text.strip_prefix(prefix).map(str::trim_start)
}

/// `() =>` then the body, or `None`.
fn arrow_body(source: &str) -> Option<&str> {
    let rest = strip(source.trim(), "(")?;
    let rest = strip(rest, ")")?;
    strip(rest, "=>").map(str::trim_end)
}

fn evidence(object: &str) -> Result<Evidence, String> {
    let inner = object
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .ok_or("the evidence is not an object literal")?;
    let mut evidence = Evidence::default();
    let mut examined = None;
    for pair in inner.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (key, value) = pair
            .split_once(':')
            .ok_or_else(|| format!("`{pair}` is not `key: value`"))?;
        let (key, value) = (key.trim(), value.trim());
        let whole = || {
            value
                .parse::<i64>()
                .map_err(|_| format!("{key}: `{value}` is not a whole number"))
        };
        let flag = || match value {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(format!("{key}: `{value}` is not true or false")),
        };
        match key {
            "examined" => examined = Some(whole()?),
            "undecided" => evidence.undecided = whole()?,
            "sourceEmpty" => evidence.source_empty = flag()?,
            "declaredEmpty" => evidence.declared_empty = flag()?,
            "notRun" => evidence.not_run = flag()?,
            "deadGlob" => {
                // Between the quotes, when both ends are the same quote (a lone `'` is not).
                let text = ['\'', '"'].iter().find_map(|q| {
                    value
                        .strip_prefix(*q)
                        .and_then(|rest| rest.strip_suffix(*q))
                });
                match text {
                    Some(text) if !text.contains(['\\', '\'', '"']) => {
                        evidence.dead_glob = Some(text.to_string());
                    }
                    _ => {
                        return Err(format!("deadGlob: `{value}` is not a plain quoted string"));
                    }
                }
            }
            _ => {
                return Err(format!(
                    "the evidence key `{key}` is not one collectResult reads"
                ));
            }
        }
    }
    evidence.examined = examined.ok_or("the evidence has no `examined`")?;
    Ok(evidence)
}

/// Whether the rule file's text imports `collectResult` from `@nielspeter/eess` and binds the name
/// nowhere else (read line by line: an `import { … collectResult … } from '@nielspeter/eess'`, and
/// no `function`/`const`/`let`/`var`/`class` of that name, nor another import of it).
fn imports_collect_result(rule_file: &str) -> bool {
    let word = |line: &str| {
        let bytes = line.as_bytes();
        line.match_indices("collectResult").any(|(i, _)| {
            let before = i.checked_sub(1).map(|k| bytes[k]);
            let after = bytes.get(i + "collectResult".len()).copied();
            let ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'$';
            !before.is_some_and(ident) && !after.is_some_and(ident)
        })
    };
    let (mut from_kernel, mut other) = (0, 0);
    for line in rule_file.lines() {
        let t = line.trim_start();
        if !word(t) {
            continue;
        }
        if t.starts_with("import ") {
            let kernel = t.ends_with("from '@nielspeter/eess'")
                || t.ends_with("from \"@nielspeter/eess\"")
                || t.ends_with("from '@nielspeter/eess';")
                || t.ends_with("from \"@nielspeter/eess\";");
            let aliased = t.contains(" as collectResult") || t.contains("collectResult as ");
            if kernel && !aliased && t.contains('{') {
                from_kernel += 1;
            } else {
                other += 1;
            }
        } else if [
            "function ",
            "const ",
            "let ",
            "var ",
            "class ",
            "export function ",
            "export const ",
            "export let ",
            "export var ",
        ]
        .iter()
        .any(|k| t.starts_with(&format!("{k}collectResult")) || t.starts_with(&format!("{k}{{")))
        {
            other += 1;
        }
    }
    from_kernel == 1 && other == 0
}

/// What `violations()` returns, for a text this module knows; `Err` names why it is not judged.
/// `rule_file` is the rule file's own text, which says what `collectResult` is.
pub fn receipt(source: &str, rule_file: Option<&str>) -> Result<CollectResult, String> {
    let Some(body) = arrow_body(source) else {
        return Err("a violations() function that is not `() => …`".into());
    };
    if let Some(rest) = body.strip_prefix('[') {
        if rest.trim() == "]" {
            return Ok(CollectResult::bare(Vec::new()));
        }
        return Err(
            "a violations() function returning an array with findings written in it".into(),
        );
    }
    if let Some(args) = strip(body, "collectResult")
        .and_then(|r| strip(r, "("))
        .and_then(|r| r.strip_suffix(')'))
        .map(str::trim)
    {
        let Some(rest) = strip(args, "[")
            .and_then(|r| strip(r, "]"))
            .and_then(|r| strip(r, ","))
        else {
            return Err("a collectResult() call with findings written in it".into());
        };
        let evidence = evidence(rest.trim_end_matches(',').trim_end())?;
        return match rule_file {
            Some(text) if imports_collect_result(text) => Ok(CollectResult::new(Vec::new(), evidence)),
            Some(_) => Err("collectResult is not, or not only, the import from @nielspeter/eess in this rule file".into()),
            None => Err("the rule file's text, which says what collectResult is, could not be read".into()),
        };
    }
    Err("a violations() function whose text this engine does not know".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    const IMPORTS: &str = "import { collectResult } from '@nielspeter/eess'\nexport default [{ violations: () => collectResult([], { examined: 7 }) }]\n";
    #[test]
    fn known_texts() {
        assert_eq!(
            receipt("() => []", None).unwrap(),
            CollectResult::bare(Vec::new())
        );
        assert_eq!(
            receipt("() => collectResult([], { examined: 7 })", Some(IMPORTS)).unwrap(),
            CollectResult::new(Vec::new(), Evidence::examined(7))
        );
        let e = receipt(
            "() => collectResult([], { examined: 0, declaredEmpty: true })",
            Some(IMPORTS),
        )
        .unwrap();
        assert!(e.evidence.unwrap().declared_empty);
        // Findings written in the call: declined by name, never read as some receipt.
        assert_eq!(
            receipt(
                "() => collectResult([{ rule: 'r' }], { examined: 1 })",
                Some(IMPORTS)
            ),
            Err("a collectResult() call with findings written in it".to_string())
        );
    }
    /// The evidence `collectResult` keeps: each key it reads, `true` and `false` alike.
    #[test]
    fn every_evidence_key_is_read() {
        let read = |object: &str| evidence(object).unwrap();
        assert_eq!(read("{ examined: 3 }"), Evidence::examined(3));
        let all = read(
            "{ examined: 2, sourceEmpty: true, declaredEmpty: true, notRun: true, undecided: 4, deadGlob: 'src/**' }",
        );
        assert_eq!(
            all,
            Evidence {
                examined: 2,
                source_empty: true,
                declared_empty: true,
                not_run: true,
                dead_glob: Some("src/**".into()),
                undecided: 4,
                why_nothing: None,
                files: None,
            }
        );
        let none = read(
            "{ examined: 2, sourceEmpty: false, declaredEmpty: false, notRun: false, undecided: 0 }",
        );
        assert_eq!(none, Evidence::examined(2));
        assert_eq!(
            read("{ examined: 1, deadGlob: \"a b\" }")
                .dead_glob
                .as_deref(),
            Some("a b")
        );
        assert_eq!(
            read("{ examined: 1, deadGlob: '' }").dead_glob.as_deref(),
            Some("")
        );
        for bad in [
            "{ examined: 1, sourceEmpty: yes }",
            "{ examined: x }",
            "{ undecided: 1 }",
            "{ examined: 1, notRun }",
            "examined: 1",
        ] {
            assert!(evidence(bad).is_err(), "{bad}");
        }
    }

    /// A `deadGlob` that is not one plain quoted string is declined by name: unquoted, quoted with
    /// two different quotes, a lone quote, nothing, a character of two bytes, or a quote or
    /// backslash inside (finding 5090: the last four aborted).
    #[test]
    fn a_dead_glob_not_plainly_quoted_is_declined() {
        for value in [
            "a", "'a\"", "\"a'", "'", "\"", "", "é", "'a'b'", "'a\\b'", "\"a\"b\"", "'a",
        ] {
            let object = format!("{{ examined: 1, deadGlob: {value} }}");
            let error = evidence(&object).unwrap_err();
            assert!(error.starts_with("deadGlob: "), "{object}: {error}");
        }
    }

    /// `collectResult` is the import from `@nielspeter/eess` only when one line imports it from
    /// there, by name and in braces, in either quote with or without `;`, and nothing else binds the
    /// name; a longer name that holds it is another name.
    #[test]
    fn collect_result_is_the_kernel_s_only_when_nothing_else_binds_it() {
        let call = "() => collectResult([], { examined: 7 })";
        let known = |rule_file: &str| receipt(call, Some(rule_file)).is_ok();
        for import in [
            "import { collectResult } from '@nielspeter/eess'",
            "import { collectResult } from \"@nielspeter/eess\"",
            "import { collectResult } from '@nielspeter/eess';",
            "import { collectResult } from \"@nielspeter/eess\";",
            "  import { x, collectResult } from '@nielspeter/eess'",
        ] {
            assert!(known(import), "{import}");
            for other in [
                "const collectResultHelper = 1",
                "const collectResult_old = 1",
                "const collectResult$ = 1",
                "const mycollectResult = 1",
                "import { xcollectResult } from '@nielspeter/eess'",
                "// collectResult is imported above",
            ] {
                assert!(known(&format!("{import}\n{other}\n")), "{import} + {other}");
            }
        }
        let import = "import { collectResult } from '@nielspeter/eess'";
        for not in [
            "import { collectResult as cr } from '@nielspeter/eess'",
            "import { cr as collectResult } from '@nielspeter/eess'",
            "import { collectResult } from './mine'",
            "import collectResult from '@nielspeter/eess'",
            "import { collectResult } from '@nielspeter/eess-ts'",
        ] {
            assert!(!known(not), "{not}");
        }
        for also in [
            "import { collectResult } from './mine'",
            "import { collectResult } from '@nielspeter/eess'",
            "function collectResult() {}",
            "export const collectResult = 1",
            "let { collectResult } = helpers",
        ] {
            assert!(!known(&format!("{import}\n{also}\n")), "{also}");
        }
        // Two other bindings are two, whichever kind each is.
        assert!(!known(&format!(
            "{import}\nimport {{ collectResult }} from './mine'\nconst collectResult = 1\n"
        )));
    }

    #[test]
    fn other_texts_decline() {
        assert!(receipt("() => [{ rule: 'x' }]", None).is_err());
        assert!(receipt("() => { return [] }", None).is_err());
        assert!(receipt("function () { return [] }", None).is_err());
        assert!(receipt("() => collectResult([], { examined: 7 })", None).is_err());
        assert!(
            receipt(
                "() => collectResult([], { examined: 7 })",
                Some("const collectResult = () => []\n")
            )
            .is_err()
        );
        assert!(
            receipt(
                "() => collectResult([], { examined: 7 })",
                Some(&format!("{IMPORTS}function collectResult() {{}}\n"))
            )
            .is_err()
        );
        assert!(receipt("() => collectResult([], { examined: x })", Some(IMPORTS)).is_err());
        assert!(receipt("() => collectResult([], { seen: 7 })", Some(IMPORTS)).is_err());
        assert!(receipt("() => helper()", None).is_err());
    }
}
