use super::recovered_literals;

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
        ["`a${b}c`", "/x\\/y/g", "'q'", "\"r\"", "`k`"]
    );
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
