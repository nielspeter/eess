//! The ADR enforcement preset (`adrEnforcement` of eess-md's `rules/adr`), copied from the md-adr
//! crate: the rule, its three ids, and the kernel's findings for a rule that examined nothing.
//! Here it reads the documents the gate already parsed, and its findings pass `applyFilters`.
use crate::pointers::join_normal;
use std::collections::HashSet;

use markdown::mdast::Node;
use serde_json::{Value, json};

use crate::World;
use crate::findings::Ctx;

struct Js(regress::Regex);

impl Js {
    fn new(source: &'static str, flags: &'static str) -> Self {
        Js(crate::fixed_regex(source, flags))
    }
    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }
    /// `text.match(re)?.[0]` for a pattern without `g`.
    fn first(&self, text: &str) -> Option<String> {
        let units = Self::units(text);
        self.0
            .find_from_ucs2(&units, 0)
            .next()
            .map(|m| String::from_utf16_lossy(&units[m.range()]))
    }
    /// Group 1 of every match, as `text.matchAll(re)` gives them for a `g` pattern.
    fn all_group1(&self, text: &str) -> Vec<String> {
        let units = Self::units(text);
        self.0
            .find_from_ucs2(&units, 0)
            .filter_map(|m| m.group(1).map(|r| String::from_utf16_lossy(&units[r])))
            .collect()
    }
}

/// `String.prototype.trim`: WhiteSpace and LineTerminator of ECMAScript, which is not Rust's
/// `char::is_whitespace` (that has U+0085 and lacks U+FEFF).
fn js_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}' | '\u{a}' | '\u{b}' | '\u{c}' | '\u{d}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}
fn js_trim(s: &str) -> &str {
    s.trim_matches(js_space)
}

// ---------- parsing (`parseFresh`) ----------

fn node_text(node: &Node, out: &mut String) {
    match node {
        Node::InlineCode(n) => {
            out.push('`');
            out.push_str(&n.value);
            out.push('`');
        }
        Node::Text(n) => out.push_str(&n.value),
        Node::Html(n) => out.push_str(&n.value),
        Node::Code(n) => out.push_str(&n.value),
        Node::Yaml(n) => out.push_str(&n.value),
        Node::Toml(n) => out.push_str(&n.value),
        Node::Math(n) => out.push_str(&n.value),
        Node::InlineMath(n) => out.push_str(&n.value),
        other => {
            for child in other.children().into_iter().flatten() {
                node_text(child, out);
            }
        }
    }
}

fn trimmed_text(node: &Node) -> String {
    let mut s = String::new();
    node_text(node, &mut s);
    js_trim(&s).to_string()
}

/// A heading's text as a reader sees it (`model::seen_name`'s reading: text and inline code by
/// their values, raw HTML, images, breaks and footnote references left out), trimmed; `None` where
/// it is the name as written (eess bug 0681, finding 6118).
fn seen_name(node: &Node, written: &str) -> Option<String> {
    fn seen_text(node: &Node, out: &mut String) {
        match node {
            Node::Text(n) => out.push_str(&n.value),
            Node::InlineCode(n) => out.push_str(&n.value),
            Node::Html(_)
            | Node::Image(_)
            | Node::ImageReference(_)
            | Node::Break(_)
            | Node::FootnoteReference(_) => {}
            other => {
                for child in other.children().into_iter().flatten() {
                    seen_text(child, out);
                }
            }
        }
    }
    let mut s = String::new();
    seen_text(node, &mut s);
    let seen = js_trim(&s);
    (seen != written).then(|| seen.to_string())
}

fn line_of(node: &Node) -> usize {
    node.position().map_or(0, |p| p.start.line)
}

struct Section {
    name: String,
    depth: u8,
    line: usize,
}

struct Table {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
    row_lines: Vec<usize>,
    line: usize,
    section_path: Vec<String>,
    /// The names a reader sees of the headings in `section_path` that are written with markup.
    section_seen: Vec<String>,
}

/// The top level of the tree: a heading in a list item or a blockquote is not a section. A table
/// there is one of the document's tables, under the headings open where its container is, after
/// every top-level table (eess bug 0292, finding 6089; stock 8595143 read the top level only).
fn build(root: &Node) -> (Vec<Section>, Vec<Table>) {
    let mut sections = Vec::new();
    let mut tables = Vec::new();
    let mut nested = Vec::new();
    // Index i holds the current heading at depth i+1; a depth never entered is a hole.
    let mut stack: Vec<Option<String>> = Vec::new();
    // Beside it, the name a reader sees of each heading written with markup.
    let mut seen: Vec<Option<String>> = Vec::new();
    for node in root.children().into_iter().flatten() {
        match node {
            Node::Heading(h) => {
                let name = trimmed_text(node);
                sections.push(Section {
                    name: name.clone(),
                    depth: h.depth,
                    line: line_of(node),
                });
                let depth = usize::from(h.depth);
                stack.resize(depth - 1, None);
                seen.resize(depth - 1, None);
                seen.push(seen_name(node, &name));
                stack.push(Some(name));
            }
            Node::Table(_) => {
                let seen_path: Vec<String> = seen.iter().flatten().cloned().collect();
                tables.push(table_of(
                    node,
                    stack.iter().flatten().cloned().collect(),
                    seen_path,
                ));
            }
            Node::List(_) | Node::Blockquote(_) | Node::FootnoteDefinition(_) => {
                let mut found = Vec::new();
                nested_tables(node, &mut found);
                let path: Vec<String> = stack.iter().flatten().cloned().collect();
                let seen_path: Vec<String> = seen.iter().flatten().cloned().collect();
                nested.extend(
                    found
                        .into_iter()
                        .map(|t| table_of(t, path.clone(), seen_path.clone())),
                );
            }
            _ => {}
        }
    }
    tables.extend(nested);
    (sections, tables)
}

/// The tables inside a list, a list item, a blockquote or a footnote definition, at any depth.
fn nested_tables<'n>(node: &'n Node, out: &mut Vec<&'n Node>) {
    for child in node.children().into_iter().flatten() {
        match child {
            Node::Table(_) => out.push(child),
            Node::List(_)
            | Node::ListItem(_)
            | Node::Blockquote(_)
            | Node::FootnoteDefinition(_) => {
                nested_tables(child, out);
            }
            _ => {}
        }
    }
}

/// A table node as the preset reads it.
fn table_of(node: &Node, section_path: Vec<String>, section_seen: Vec<String>) -> Table {
    let Node::Table(t) = node else {
        return Table {
            header: Vec::new(),
            rows: Vec::new(),
            row_lines: Vec::new(),
            line: line_of(node),
            section_path,
            section_seen,
        };
    };
    let mut all: Vec<Vec<String>> = t
        .children
        .iter()
        .map(|row| {
            row.children()
                .into_iter()
                .flatten()
                .map(trimmed_text)
                .collect()
        })
        .collect();
    let row_lines: Vec<usize> = t.children.iter().skip(1).map(line_of).collect();
    let header = if all.is_empty() {
        Vec::new()
    } else {
        all.remove(0)
    };
    Table {
        header,
        rows: all,
        row_lines,
        line: line_of(node),
        section_path,
        section_seen,
    }
}

// ---------- the rule ----------

/// `/^enforcement$/i`, as a finding writes it; matched by `Patterns::section`.
const SECTION: (&str, &str) = ("^enforcement$", "i");
/// role → header pattern, in the order `Object.entries` gives them.
const COLUMNS: [(&str, &str); 3] = [
    ("tier", "tier"),
    ("mechanism", "mechanism"),
    ("status", "status"),
];
const IDS: [&str; 3] = [
    "adr/enforcement-declared",
    "adr/valid-tiers",
    "adr/citations-resolve",
];

struct Doc {
    rel: String,
    file: String,
    /// The document's text, where a finding is to carry the lines around it (the standalone program).
    text: Option<String>,
    sections: Vec<Section>,
    tables: Vec<Table>,
    front_matter_decided: bool,
}

struct Row<'a> {
    cells: &'a [String],
    tier: &'a str,
    mechanism: &'a str,
    status: &'a str,
    row_index: usize,
    line: usize,
    table_line: usize,
    cited: Vec<String>,
    tier_digit: Option<String>,
}

/// A pattern of ASCII letters under JavaScript's `i` flag with no `u` flag. ECMAScript's
/// Canonicalize never maps a non-ASCII unit onto an ASCII one, so `/status/i` does not match
/// `ſtatus` and `/tier/i` does not match a Kelvin sign for `k`: the match is ASCII letter case
/// only. `regress` folds those (it matched `ſtatus`), so these are matched by hand.
struct AsciiCi {
    literal: &'static str,
    whole: bool,
}

impl AsciiCi {
    fn test(&self, text: &str) -> bool {
        let (t, l) = (text.as_bytes(), self.literal.as_bytes());
        if self.whole {
            return t.eq_ignore_ascii_case(l);
        }
        t.len() >= l.len() && t.windows(l.len()).any(|w| w.eq_ignore_ascii_case(l))
    }
}

struct Patterns {
    section: AsciiCi,
    columns: [AsciiCi; 3],
    tier_digit: Js,
    path: Js,
}

impl Patterns {
    fn new() -> Self {
        Patterns {
            section: AsciiCi {
                literal: "enforcement",
                whole: true,
            },
            columns: [COLUMNS[0].1, COLUMNS[1].1, COLUMNS[2].1].map(|literal| AsciiCi {
                literal,
                whole: false,
            }),
            tier_digit: Js::new("[1-5]", ""),
            path: Js::new(r"`([A-Za-z0-9_./-]+\.[A-Za-z0-9]+)`", "g"),
        }
    }
    /// `/^(README|index)\.md$/i` on the file name.
    fn index_doc(&self, name: &str) -> bool {
        name.eq_ignore_ascii_case("readme.md") || name.eq_ignore_ascii_case("index.md")
    }
    /// `tableInSection`: some enclosing heading matches the section pattern.
    fn in_section(&self, t: &Table) -> bool {
        t.section_path
            .iter()
            .chain(&t.section_seen)
            .any(|h| self.section.test(h))
    }
    /// `hasColumns` / `tableHasColumns`: every pattern matches some header cell.
    fn has_columns(&self, t: &Table) -> bool {
        self.columns
            .iter()
            .all(|re| t.header.iter().any(|h| re.test(h)))
    }
    /// `matchTableRows(doc, { section, columns }, 'first')`.
    fn rows<'a>(&self, doc: &'a Doc) -> Vec<Row<'a>> {
        let Some(table) = doc
            .tables
            .iter()
            .find(|t| self.in_section(t) && self.has_columns(t))
        else {
            return Vec::new();
        };
        // `findIndex`: the first header cell each role's pattern matches.
        let index: Vec<Option<usize>> = self
            .columns
            .iter()
            .map(|re| table.header.iter().position(|h| re.test(h)))
            .collect();
        table
            .rows
            .iter()
            .enumerate()
            .map(|(row_index, cells)| {
                let get = |role: usize| {
                    index[role]
                        .and_then(|i| cells.get(i))
                        .map_or("", String::as_str)
                };
                let (tier, mechanism, status) = (get(0), get(1), get(2));
                Row {
                    cells,
                    tier,
                    mechanism,
                    status,
                    row_index,
                    line: table
                        .row_lines
                        .get(row_index)
                        .copied()
                        .unwrap_or(table.line),
                    table_line: table.line,
                    cited: self.path.all_group1(mechanism),
                    tier_digit: self.tier_digit.first(tier),
                }
            })
            .collect()
    }
}

/// The extensions a cited name without a `/` must end in to be read as a file (eess bug 0447).
const FILE_EXTENSIONS: [&str; 73] = [
    "adoc",
    "astro",
    "bash",
    "c",
    "cc",
    "cfg",
    "cjs",
    "cpp",
    "cs",
    "css",
    "csv",
    "cts",
    "feature",
    "gif",
    "go",
    "gql",
    "gradle",
    "graphql",
    "h",
    "hcl",
    "hpp",
    "htm",
    "html",
    "ico",
    "ini",
    "java",
    "jpeg",
    "jpg",
    "js",
    "json",
    "json5",
    "jsonc",
    "jsx",
    "kt",
    "kts",
    "less",
    "lock",
    "markdown",
    "md",
    "mdx",
    "mjs",
    "mmd",
    "mts",
    "pdf",
    "php",
    "png",
    "prisma",
    "properties",
    "proto",
    "ps1",
    "py",
    "rb",
    "rs",
    "rst",
    "sass",
    "scss",
    "sh",
    "sql",
    "svelte",
    "svg",
    "swift",
    "tf",
    "toml",
    "ts",
    "tsv",
    "tsx",
    "txt",
    "vue",
    "webp",
    "xml",
    "yaml",
    "yml",
    "zsh",
];

/// Whether a backticked name in a Mechanism cell (one `PATH_RE` matched) names a file, so
/// `adr/citations-resolve` reports it when the repository has no such file. A name with a `/` is a
/// path, and one that starts with a dot is a file (`.env.local`); any other is a file only when its
/// extension is a file's ([`FILE_EXTENSIONS`], any letter case), so a dotted identifier (`it.skip`,
/// `describe.each`, `process.env`, `eess.finishPreset`) or a version (`1.2`) is not read as a
/// missing file and `vitest.config.ts` or `package.json` still is (eess bug 0447, finding 6089;
/// stock 8595143 read every dotted name as a file).
pub fn names_a_file(p: &str) -> bool {
    p.contains('/')
        || p.starts_with('.')
        || p.rsplit_once('.').is_some_and(|(_, ext)| {
            FILE_EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(ext))
        })
}

fn regex_text(source: &str, flags: &str) -> String {
    format!("/{source}/{flags}")
}

fn finding(
    rule: &str,
    id: &str,
    element: String,
    doc: &Doc,
    line: usize,
    message: String,
) -> Value {
    let mut found = json!({
        "rule": rule, "ruleId": id, "element": element, "file": doc.file, "line": line,
        "message": message,
    });
    if let Some(text) = &doc.text {
        found["codeFrame"] = json!(crate::mention::code_frame(text, line));
    }
    found
}

// The kernel's configuration finding for a rule that examined nothing.

/// `adrEnforcement(c, { dir: 'adr/**', report: 'return' })`, and the gate's own count of ADRs.
/// What the three rules of `adrEnforcement` find, each rule's findings apart, and the emitter's
/// own finding when the corpus loaded no document at all.
struct Judged<'a> {
    rules: [String; 3],
    by_rule: [Vec<Value>; 3],
    emitter: Option<Value>,
    rows: Vec<Vec<Row<'a>>>,
}

fn judge<'a>(
    dir: &str,
    loaded_nothing: bool,
    docs: &'a [Doc],
    file_index: &HashSet<&str>,
    patterns: &Patterns,
) -> Judged<'a> {
    let selector = format!(
        "that reside in folder {dir} and not (have name matching {})",
        regex_text(r"^(README|index)\.md$", "i")
    );
    let section_text = regex_text(SECTION.0, SECTION.1);
    let columns_text = COLUMNS
        .iter()
        .map(|(_, s)| regex_text(s, "i"))
        .collect::<Vec<_>>()
        .join(", ");
    let rule_declared = format!(
        "{selector} should have a table with columns {columns_text} in section \"{section_text}\""
    );
    let rule_rows = format!("{selector} should have table rows satisfying the row validator");
    let rules = [
        rule_declared.as_str(),
        rule_rows.as_str(),
        rule_rows.as_str(),
    ];
    let rows: Vec<Vec<Row>> = docs.iter().map(|d| patterns.rows(d)).collect();
    let mut by_rule: [Vec<Value>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut emitter: Option<Value> = None;
    if loaded_nothing {
        for k in 0..3 {
            by_rule[k].push(crate::findings::zero_loaded_source(&Ctx {
                rule: rules[k].to_string(),
                id: IDS[k].to_string(),
                because: None,
                suggestion: None,
            }));
        }
        emitter = Some(crate::findings::value_of(
            &eess_kernel::emitter::source_empty_violation(),
        ));
    } else if docs.is_empty() {
        for k in 0..3 {
            by_rule[k].push(crate::findings::zero_examined(&Ctx {
                rule: rules[k].to_string(),
                id: IDS[k].to_string(),
                because: None,
                suggestion: None,
            }));
        }
    } else {
        for doc in docs {
            let mut candidates = doc.tables.iter().filter(|t| patterns.in_section(t));
            let first_line = candidates.clone().next().map_or(1, |t| t.line);
            if !candidates.any(|t| patterns.has_columns(t)) {
                by_rule[0].push(finding(
                    rules[0],
                    IDS[0],
                    doc.rel.clone(),
                    doc,
                    first_line,
                    format!("no table with the required columns ({columns_text}) in section \"{section_text}\""),
                ));
            }
        }
        for (doc, rows) in docs.iter().zip(&rows) {
            for row in rows {
                if row.tier_digit.is_none() {
                    let clause = row.cells.first().map_or("", String::as_str);
                    by_rule[1].push(finding(
                        rules[1],
                        IDS[1],
                        format!("{} ({section_text} row {})", doc.rel, row.row_index + 1),
                        doc,
                        row.table_line,
                        format!(
                            "clause \"{clause}\" has no valid tier (1–5): got \"{}\"",
                            row.tier
                        ),
                    ));
                }
            }
        }
        for (doc, rows) in docs.iter().zip(&rows) {
            for row in rows {
                let clause = row.cells.first().map_or("", String::as_str);
                for p in row.cited.iter().filter(|p| names_a_file(p)) {
                    if !file_index.contains(p.as_str()) {
                        by_rule[2].push(finding(
                            rules[2],
                            IDS[2],
                            format!("{} ({section_text} row {})", doc.rel, row.row_index + 1),
                            doc,
                            row.table_line,
                            format!("clause \"{clause}\" cites missing file `{p}`"),
                        ));
                    }
                }
            }
        }
    }
    Judged {
        rules: [rule_declared.clone(), rule_rows.clone(), rule_rows.clone()],
        by_rule,
        emitter,
        rows,
    }
}

pub fn run(w: &World) -> (Vec<Value>, usize) {
    let dir = "adr/**";
    let dir_glob = crate::glob::Glob::fixed(dir);
    let patterns = Patterns::new();
    let file_index: HashSet<&str> = w.files.iter().map(String::as_str).collect();
    let selected: Vec<usize> = (0..w.docs.len())
        .filter(|&i| {
            dir_glob.is_match(&w.docs[i].rel)
                && !patterns.index_doc(w.docs[i].rel.rsplit('/').next().unwrap_or(""))
        })
        .collect();
    let gate_count =
        w.ds.iter()
            .filter(|d| {
                !d.frozen
                    && d.rel.starts_with("adr/")
                    && !d.rel.to_ascii_lowercase().ends_with("readme.md")
            })
            .count();
    let docs: Vec<Doc> = selected
        .iter()
        .map(|&i| {
            let d = &w.docs[i];
            let (sections, tables) = build(&d.root());
            Doc {
                rel: d.rel.clone(),
                file: join_normal(w.root, &d.rel),
                text: Some(d.text.to_string()),
                sections,
                tables,
                front_matter_decided: false,
            }
        })
        .collect();
    let Judged {
        rules,
        by_rule,
        emitter,
        ..
    } = judge(dir, w.docs.is_empty(), &docs, &file_index, &patterns);
    let mut findings = Vec::new();
    for (k, base) in by_rule.into_iter().enumerate() {
        let ctx = Ctx {
            rule: rules[k].clone(),
            id: IDS[k].to_string(),
            because: None,
            suggestion: None,
        };
        findings.extend(w.filters(base, &ctx));
    }
    findings.extend(emitter);
    (findings, gate_count)
}

/// The standalone program over this rule: every item it reads and judges, for the comparison.
pub mod cli;
