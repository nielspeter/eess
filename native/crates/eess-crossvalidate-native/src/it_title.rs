//! `it-title.ts`: the title a test declares, read from an enriched call name, and the titles a
//! fragment of prose cites. Titles are raw source text, escapes included.
use std::sync::OnceLock;

use crate::re::{Re, string, units};

const IT_OPEN: &str = r#"it(?:\.\w+)?\(\s*['"`]"#;

fn quoted(body: &str) -> String {
    format!(r#"(?<q>['"`])(?<title>(?:\\.|{body})+)\k<q>"#)
}
const SOURCE_BODY: &str = r"(?!\k<q>)[^\\]";
fn prose_body() -> String {
    format!(r"(?!\k<q>)(?!{IT_OPEN})[^\\\n]")
}
fn call(callee: &str) -> String {
    format!(r"(?<![\w$.])(?:{callee})(?:\.\w+)?\(\s*")
}

struct Grammar {
    it_title: Re,
    it_or_test_title: Re,
    it_citation: Re,
}
fn grammar() -> &'static Grammar {
    static G: OnceLock<Grammar> = OnceLock::new();
    G.get_or_init(|| Grammar {
        it_title: Re::built(&format!("^{}{}", call("it"), quoted(SOURCE_BODY)), ""),
        it_or_test_title: Re::built(&format!("^{}{}", call("it|test"), quoted(SOURCE_BODY)), ""),
        it_citation: Re::built(&format!("{}{}", call("it"), quoted(&prose_body())), "g"),
    })
}

fn title_of(re: &Re, enriched: &str) -> Option<String> {
    let text = units(enriched);
    let found = re.exec(&text, 0)?;
    let (start, end) = found.groups.get(1).copied().flatten()?;
    Some(string(&text[start..end]))
}

/// `itTitleOf`
pub fn it_title_of(enriched: &str) -> Option<String> {
    // The pattern is anchored on `it`: nothing else can match.
    if !enriched.starts_with("it") {
        return None;
    }
    title_of(&grammar().it_title, enriched)
}
/// `itOrTestTitleOf`
pub fn it_or_test_title_of(enriched: &str) -> Option<String> {
    if !enriched.starts_with("it") && !enriched.starts_with("test") {
        return None;
    }
    title_of(&grammar().it_or_test_title, enriched)
}
/// `citedItTitles`
pub fn cited_it_titles(prose: &str) -> Vec<String> {
    let mut out = Vec::new();
    if !prose.contains("it") {
        return out;
    }
    let text = units(prose);
    let re = &grammar().it_citation;
    let mut at = 0;
    while at <= text.len() {
        let Some(found) = re.exec(&text, at) else {
            break;
        };
        if let Some((start, end)) = found.groups.get(1).copied().flatten() {
            out.push(string(&text[start..end]));
        }
        at = if found.end == found.start {
            found.end + 1
        } else {
            found.end
        };
    }
    out
}
