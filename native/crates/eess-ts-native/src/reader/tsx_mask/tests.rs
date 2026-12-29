use super::super::{Literals, json, mask_ts_literals};
use super::recovered_literals;
use std::collections::BTreeSet;
use std::path::Path;

/// The texts of the literals the mirror finds in `source`, parsed with JSX.
fn literals(source: &str) -> Vec<&str> {
    literals_as(source, true)
}

/// The texts of the literals the mirror finds in `source`, parsed with JSX or without.
fn literals_as(source: &str, jsx: bool) -> Vec<&str> {
    let mut spans = recovered_literals(source, jsx).unwrap_or_default();
    spans.sort_unstable();
    spans
        .into_iter()
        .map(|(from, to)| &source[from as usize..to as usize])
        .collect()
}

#[test]
fn a_generic_arrow_opens_jsx_whose_text_runs_to_the_end() {
    let source = "export const g = <T>(x: T) => x\n// eess-exclude a/b: why\nconst s = 'x'\n";
    assert_eq!(
        literals(source),
        ["(x: T) => x\n// eess-exclude a/b: why\nconst s = 'x'\n"]
    );
}

#[test]
fn a_syntax_error_of_the_file_s_own_leaves_the_literals_after_it() {
    let source =
        "export const a = (\n// eess-exclude probe/a: after a syntax error\nexport const y = 'z'\n";
    assert_eq!(literals(source), ["'z'"]);
}

#[test]
fn templates_regexes_and_strings_are_literals_where_the_parser_reads_them() {
    let source = "f(`a${b}c`, /x\\/y/g, a / b / c, 'q', \"r\"\nconst t = x`k`\n";
    assert_eq!(
        literals(source),
        ["`a${", "}c`", "/x\\/y/g", "'q'", "\"r\"", "`k`"]
    );
}

/// Bug 1176: of a template its own text is a literal, and in its holes what is one there; a template type is read the same.
#[test]
fn a_template_is_a_literal_but_for_its_holes() {
    let source = "f(`a${b('q')}m${`n${1}`}`\ntype T = `/${string}/*${'s'}`\n";
    let pieces = ["`a${", "'q'", "}m${", "`n${", "}`", "}`"];
    let of_the_type = ["`/${", "}/*${", "'s'", "}`"];
    assert_eq!(literals(source), [&pieces[..], &of_the_type].concat());
}

#[test]
fn texts_nested_deeper_than_stock_masks_are_read() {
    let parens = format!("const a = {}'s'{}", "(".repeat(800), ")".repeat(800));
    assert_eq!(literals(&parens), ["'s'"]);
    let blocks = format!("{}'t'{}", "{".repeat(2100), "}".repeat(2100));
    assert_eq!(literals(&blocks), ["'t'"]);
    let arrays = format!("const b = {}'u'{}", "[".repeat(1200), "]".repeat(1200));
    assert_eq!(literals(&arrays), ["'u'"]);
}

/// Without JSX (a `.ts` file, finding 6096): `<T>(x) =>` is a generic arrow and `<T>x` a type
/// assertion, so the text after them is read as code, where a parse with JSX reads JSX text.
#[test]
fn without_jsx_a_generic_arrow_and_a_type_assertion_open_no_jsx_text() {
    let source = "export const g = <T>(x: T) => x\nexport const s = <string>'x'\nconst a = (\n";
    assert_eq!(literals_as(source, false), ["'x'"]);
    assert_eq!(
        literals_as(source, true),
        ["(x: T) => x\nexport const s = ", "'x'\nconst a = (\n"]
    );
}

/// The TypeScript and JavaScript files below `folder`, but for what is installed, built or not in git, as `(path, text)`.
fn files_below(folder: &Path, into: &mut BTreeSet<(String, String)>) {
    let passed_over = ["node_modules", "dist", "target", "eess-stock", ".git"];
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let named = |names: &[&str]| {
            path.file_name()
                .is_some_and(|n| names.iter().any(|x| n == *x))
        };
        if path.is_dir() {
            if !path.is_symlink() && !named(&passed_over) {
                files_below(&path, into);
            }
        } else if let Some(path) = path.to_str().filter(|p| json::is_code(p)) {
            into.extend(std::fs::read_to_string(path).map(|text| (path.to_owned(), text)));
        }
    }
}

/// The sources the recorded cases below `folder` hold: a text under a key that is a file's path, or beside a `path` or a `file`.
fn sources_below(folder: &Path, into: &mut BTreeSet<(String, String)>) {
    fn of(value: &serde_json::Value, into: &mut BTreeSet<(String, String)>) {
        let mut take = |path: &str, text: &serde_json::Value| {
            if let Some(text) = text.as_str().filter(|_| json::is_code(path)) {
                into.insert((path.to_owned(), text.to_owned()));
            }
        };
        match value {
            serde_json::Value::Object(fields) => {
                fields.iter().for_each(|(key, value)| take(key, value));
                for (path, text) in [("path", "text"), ("file", "text"), ("path", "source")] {
                    if let (Some(path), Some(text)) = (value[path].as_str(), value.get(text)) {
                        take(path, text);
                    }
                }
                fields.values().for_each(|value| of(value, into));
            }
            serde_json::Value::Array(values) => values.iter().for_each(|value| of(value, into)),
            _ => {}
        }
    }
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources_below(&path, into);
        } else if path.extension().is_some_and(|e| e == "json") {
            // Half of a surrogate pair, which a recorded text may hold and Rust's texts do not, is read as U+FFFD.
            let text = std::fs::read_to_string(&path).unwrap();
            let mut pieces = text.split("\\ud");
            let whole = pieces.next().unwrap().to_owned();
            let text = pieces.fold(whole, |text, rest| text + "\\ufffd" + &rest[3..]);
            of(&serde_json::from_str(&text).unwrap(), into);
        }
    }
}

/// Bug 1176, the law that bugs 1174, 1175 and 1176 each broke. Of a text TypeScript reads without a fault, the mask leaves
/// each `//` comment of the parser's as it is written, and beside the parser's comments no quote, no backtick and no slash:
/// nothing the kernel could take for a comment or a literal. It holds for the literals of the parse, and for those of
/// TypeScript's recovery, which are asked of the same texts. Held over every source of the recorded cases and of this
/// repository.
#[test]
fn the_mask_leaves_the_line_comments_and_nothing_to_guess_at() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut sources = BTreeSet::new();
    sources_below(&crates.join("../../conformance/cases"), &mut sources);
    let recorded = sources.len();
    // The snapshot a mutation run is made in holds `native` alone (`code-quality/run.sh`).
    let repository = crates.join("../../..");
    let whole = repository.join("packages").is_dir();
    for folder in ["packages", "scripts", "examples", "docs", "native"] {
        if whole {
            files_below(&repository.join(folder), &mut sources);
        }
    }
    let (mut read, mut comments, mut broken) = (0, 0, Vec::new());
    for (path, source) in &sources {
        let allocator = oxc_allocator::Allocator::default();
        let Ok(parsed) = json::parse(&allocator, source, path) else {
            continue;
        };
        if !parsed.diagnostics.is_empty() {
            continue;
        }
        read += 1;
        let own = json::source_type(path);
        let recovery = recovered_literals(source, !own.is_typescript() || own.is_jsx());
        for (of, literals) in [
            ("the parse", Literals::of(&parsed.program)),
            ("the recovery", recovery.unwrap()),
        ] {
            let mut left = mask_ts_literals(source, &literals).into_bytes();
            for comment in &parsed.program.comments {
                let at = comment.span.start as usize..comment.span.end as usize;
                comments += 1;
                if comment.is_line() && left[at.clone()] != source.as_bytes()[at.clone()] {
                    broken.push(format!("{path}: {of} hides `{}`", &source[at.clone()]));
                }
                left[at].fill(b' ');
            }
            if let Some(at) = left.iter().position(|b| b"'\"`/".contains(b)) {
                let line = source[..at].matches('\n').count() + 1;
                broken.push(format!(
                    "{path}:{line}: {of} leaves a `{}`",
                    left[at] as char
                ));
            }
        }
    }
    assert_eq!(broken, [""; 0]);
    let (least_read, least_comments) = if whole {
        (4_500, 40_000)
    } else {
        (3_000, 3_000)
    };
    assert!(
        read > least_read && comments > least_comments,
        "{recorded} recorded, {read} read, {comments} comments"
    );
}
