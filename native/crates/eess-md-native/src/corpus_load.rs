//! eess-md's `corpus.ts`: `corpus()` (a walk of the disk) and `corpusFromText()` (a map of texts),
//! both ending in `assembleCorpus` — the root checks, the documents and their frozen flags, the file
//! index — with every refusal they make, worded as eess-md words it (`ArchConfigError`'s message).
//! The source-text registry `corpusFromText` registers with (ADR-024) is not here: a caller reads a
//! violating document's waivers from the corpus's own texts.
use std::path::Path;

use sha2::{Digest, Sha256};

use eess_kernel::glob::Glob;
use eess_kernel::words::Words;

/// The folders `corpus()`'s walk does not enter (eess-md's `BUILTIN_IGNORE`).
pub const BUILTIN_IGNORE: [&str; 7] = [
    "node_modules",
    ".git",
    "dist",
    "coverage",
    ".output",
    ".nuxt",
    ".vercel",
];
/// Where a text corpus's default roots live.
pub const TEXT_ROOT: &str = "/__eess_text_corpus__";

/// `CorpusOptions` / `TextCorpusOptions`, less `cwd` and `root`.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// `roots`; for a text corpus `None` is every `.md` key.
    pub roots: Option<Vec<String>>,
    /// The caller's `frozen`; `None` freezes nothing (eess bug 0497, ADR-022 clause 1: frozen
    /// folders are the caller's, so the native release has no default; stock 8595143 froze
    /// `**/completed/**` and `**/archived/**`, finding 6089).
    pub frozen: Option<Vec<String>>,
    pub ignore: Vec<String>,
    pub expect_empty_roots: Vec<String>,
    pub expect_empty_frozen: Vec<String>,
    /// The words its refusals are said in: the host's that wrote the options.
    pub words: Words,
}

#[derive(Clone, Debug)]
pub struct Document {
    pub rel: String,
    pub frozen: bool,
    pub text: String,
}

/// A loaded corpus: its root, its documents in load order, every path of its index.
#[derive(Clone, Debug)]
pub struct Corpus {
    pub root: String,
    pub documents: Vec<Document>,
    /// Shared by every copy: a corpus handed over, and each held corpus made of it, name the same
    /// index (finding 4312).
    pub file_index: std::sync::Arc<[String]>,
    /// The `roots` and `ignore` globs it was loaded with (`registerCorpusInternals`' matchers).
    pub roots: Vec<String>,
    pub ignore: Vec<String>,
}

impl Corpus {
    /// `matchesRoot`
    pub fn in_roots(&self) -> Result<Box<crate::PathTest>, String> {
        let m = Matcher::new(&self.roots)?;
        Ok(Box::new(move |rel: &str| m.is_match(rel)))
    }
    /// `matchesIgnore`
    pub fn ignored(&self) -> Result<Box<crate::PathTest>, String> {
        let m = Matcher::new(&self.ignore)?;
        let any = !self.ignore.is_empty();
        Ok(Box::new(move |rel: &str| any && m.is_match(rel)))
    }
}

/// picomatch over one or several globs, without dot files, each negated by a leading `!` as
/// picomatch negates it (finding 5627). A glob the kernel's reader cannot compile (one picomatch
/// itself never returns on, finding 5595) is an error, not a match.
struct Matcher(Vec<Glob>);
impl Matcher {
    fn new(globs: &[String]) -> Result<Self, String> {
        globs
            .iter()
            .map(|g| {
                Glob::negatable(g, false)
                    .map_err(|_| format!("the glob '{g}' is not one this reader compiles"))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Matcher)
    }
    fn is_match(&self, rel: &str) -> bool {
        self.0.iter().any(|g| {
            GLOB_TRIES.with(|n| n.set(n.get() + 1));
            g.is_match(rel)
        })
    }
}

thread_local! {
    /// How many times this thread tried one of a corpus's globs against a path: the measure of a
    /// load that asks a root of the documents first, and of every path only where it must (bug 1107).
    static GLOB_TRIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many times this thread has tried one of a corpus's globs against a path.
pub fn glob_tries() -> usize {
    GLOB_TRIES.with(std::cell::Cell::get)
}

/// What a corpus constructor refuses: eess-md's `ArchConfigError` message, or a glob this reader
/// cannot compile.
#[derive(Clone, Debug, PartialEq)]
pub enum Refused {
    Config(String),
    Unreadable(String),
}

/// `corpus({ cwd, ...options })`: every file under `cwd` (`walkFiles`, the built-in folders left
/// out), read from the disk.
pub fn corpus(cwd: &str, options: &Options) -> Result<Corpus, Refused> {
    let mut paths = Vec::new();
    crate::mention::walk(Path::new(cwd), "", &mut paths);
    let read = |rel: &str| crate::mention::read_text(Path::new(cwd), rel).unwrap_or_default();
    let roots = options.roots.clone().unwrap_or_default();
    assemble(cwd, paths, &read, &roots, options)
}

/// `corpus()` over a file list already known, in `walkFiles` order (a recorded index): the walk's
/// order rebuilt from the paths, each folder's entries sorted by name, files and folders together.
pub fn walk_order(paths: &[String]) -> Vec<String> {
    let mut sorted: Vec<&String> = paths.iter().collect();
    // Comparing segment by segment by bytes is walkFiles' order: a folder's entries sorted by name.
    sorted.sort_by(|a, b| {
        a.split('/')
            .map(str::as_bytes)
            .cmp(b.split('/').map(str::as_bytes))
    });
    sorted.into_iter().cloned().collect()
}

/// `assembleCorpus`
pub fn assemble(
    root: &str,
    paths: Vec<String>,
    read: &dyn Fn(&str) -> String,
    roots: &[String],
    options: &Options,
) -> Result<Corpus, Refused> {
    let selected = select(&paths, roots, options)?;
    let documents: Vec<Document> = selected
        .into_iter()
        .map(|(rel, frozen)| {
            let text = read(&rel);
            Document { rel, frozen, text }
        })
        .collect();
    let loaded: Vec<&str> = documents.iter().map(|d| d.rel.as_str()).collect();
    if let Some(refusal) = frozen_refusal(
        options.frozen.as_deref(),
        &options.expect_empty_frozen,
        &loaded,
        &options.words,
    )? {
        return Err(Refused::Config(refusal));
    }
    Ok(Corpus {
        root: root.to_string(),
        documents,
        file_index: paths.into(),
        roots: roots.to_vec(),
        ignore: options.ignore.clone(),
    })
}

/// What `assembleCorpus` decides before it reads a document: its refusals of the roots
/// (`declaredEmptyFaults`, bug 0475; a dead root beside a live one, bug 0465), then the documents it
/// loads, each `[relPath, frozen]`, in the order of `paths`: a `.md` path a root matches and no
/// `ignore` glob does, frozen when one of the caller's `frozen` globs matches it (none by default,
/// eess bug 0497). The refusal of the
/// caller's `frozen` globs comes after the documents are read ([`frozen_refusal`]), as eess-md's.
pub fn select(
    paths: &[String],
    roots: &[String],
    options: &Options,
) -> Result<Vec<(String, bool)>, Refused> {
    let matches_root = Matcher::new(roots).map_err(Refused::Unreadable)?;
    let frozen_globs: &[String] = options.frozen.as_deref().unwrap_or(&[]);
    let matches_frozen = Matcher::new(frozen_globs).map_err(Refused::Unreadable)?;
    let matches_ignore = Matcher::new(&options.ignore).map_err(Refused::Unreadable)?;
    let ignored = |rel: &str| !options.ignore.is_empty() && matches_ignore.is_match(rel);

    // `declaredEmptyFaults` (bug 0475)
    let declared = declared_empty(&options.expect_empty_roots);
    let faults = declared_empty_faults(roots, &declared, paths, &ignored, &options.words)?;
    if !faults.is_empty() {
        return Err(Refused::Config(faults.join(" ")));
    }

    // Dead roots (bug 0465): refused only when another root loads. A root that matches files but
    // no Markdown document loads nothing either, and is refused the same way (eess bug 0478, the
    // owner's decision in finding 6076; stock 8595143 let it pass silently): a root that holds no
    // Markdown on purpose (a code glob) is named in `expectEmptyRoots`.
    let mut dead = Vec::new();
    for glob in roots {
        if declared.contains(&glob) {
            continue;
        }
        let m = Matcher::new(std::slice::from_ref(glob)).map_err(Refused::Unreadable)?;
        // A root that loads a document is not dead, and that is asked first, of the paths that
        // end as a document does: the glob is then tried on those alone, and on every path of the
        // index only for a root that loads nothing (bug 1107: a pass of each root over a million
        // paths was the load's largest part after the walk).
        if paths
            .iter()
            .any(|rel| rel.ends_with(".md") && m.is_match(rel) && !ignored(rel))
        {
            continue;
        }
        let hits: Vec<&String> = paths.iter().filter(|rel| m.is_match(rel)).collect();
        if hits.is_empty() {
            dead.push(format!("'{glob}' matches no file"));
        } else if hits.iter().all(|rel| ignored(rel)) {
            dead.push(format!("'{glob}' matches only ignored files"));
        } else {
            dead.push(format!("'{glob}' matches files but no Markdown document"));
        }
    }
    if !dead.is_empty() && dead.len() < roots.len() {
        return Err(Refused::Config(format!(
            "corpus root{} {} — so every rule over this corpus would judge less than you named. Correct the glob, remove the root, or name it in {} if it is empty on purpose.",
            if dead.len() > 1 { "s" } else { "" },
            dead.join("; "),
            options.words.step("expectEmptyRoots")
        )));
    }

    Ok(paths
        .iter()
        .filter(|rel| rel.ends_with(".md") && matches_root.is_match(rel) && !ignored(rel))
        .map(|rel| (rel.clone(), matches_frozen.is_match(rel)))
        .collect())
}

/// `new Set(expectEmptyRoots)`: each name once, in order.
pub fn declared_empty(expect_empty_roots: &[String]) -> Vec<&String> {
    let mut declared: Vec<&String> = Vec::new();
    for g in expect_empty_roots {
        if !declared.contains(&g) {
            declared.push(g);
        }
    }
    declared
}

/// `declaredEmptyFaults` (bug 0475): a declared-empty root that is not a root, or that loads
/// documents now.
pub fn declared_empty_faults(
    roots: &[String],
    declared: &[&String],
    paths: &[String],
    ignored: &dyn Fn(&str) -> bool,
    words: &Words,
) -> Result<Vec<String>, Refused> {
    let option = words.step("expectEmptyRoots");
    let mut faults = Vec::new();
    for glob in declared {
        if !roots.contains(glob) {
            faults.push(format!("{option} names '{glob}', which is not one of this corpus's roots — remove it, or add the root."));
        } else {
            let m = Matcher::new(std::slice::from_ref(*glob)).map_err(Refused::Unreadable)?;
            if paths
                .iter()
                .any(|rel| rel.ends_with(".md") && m.is_match(rel) && !ignored(rel))
            {
                faults.push(format!("corpus root '{glob}' is declared empty in {option}, but it loads documents now — remove it from {option} so they are read."));
            }
        }
    }
    Ok(faults)
}

/// The `ArchConfigError` message `frozenGlobFaults` (bug 0499) makes of the caller's `frozen` and
/// `expectEmptyFrozen` over the documents `loaded`, or `None` when it has no fault.
pub fn frozen_refusal(
    frozen: Option<&[String]>,
    expect_empty_frozen: &[String],
    loaded: &[&str],
    words: &Words,
) -> Result<Option<String>, Refused> {
    let option = words.step("expectEmptyFrozen");
    let faults = frozen_glob_faults(frozen, (option, expect_empty_frozen), loaded)?;
    Ok((!faults.is_empty()).then(|| format!(
        "{} A frozen glob that marks nothing leaves a rule over the frozen documents judging fewer than you named, and an absence rule over them passing on none.",
        faults.join(" ")
    )))
}

/// `repoRelativeTextProblem`: why a glob can never match a path under the corpus's `cwd`, from its
/// text alone, and how to write it: the kernel's, in eess-md's words.
pub(crate) fn repo_relative_text_problem(glob: &str) -> Option<(String, String)> {
    let problem = eess_kernel::glob_syntax::repo_relative_text_problem(glob, "the corpus's `cwd`")?;
    let remedy = match &problem.correction {
        Some(corrected) => format!("Write the glob as `{corrected}`."),
        None => "md globs are matched against paths under the corpus's `cwd`; name the folder relative to it, or change `cwd`.".to_string(),
    };
    Some((problem.cause, remedy))
}

fn frozen_glob_faults(
    globs: Option<&[String]>,
    (option, declared): (&str, &[String]),
    loaded: &[&str],
) -> Result<Vec<String>, Refused> {
    let mut faults = Vec::new();
    let frozen = globs.unwrap_or(&[]);
    for glob in declared {
        if !frozen.contains(glob) {
            faults.push(format!("{option} names '{glob}', which is not one of the frozen globs — remove it, or add the glob to frozen."));
        }
    }
    for glob in frozen {
        if let Some((cause, remedy)) = repo_relative_text_problem(glob) {
            faults.push(format!("corpus frozen glob '{glob}': {cause}. {remedy}"));
            continue;
        }
        let m = Matcher::new(std::slice::from_ref(glob)).map_err(Refused::Unreadable)?;
        let marked = loaded.iter().filter(|rel| m.is_match(rel)).count();
        if declared.contains(glob) {
            if marked > 0 {
                faults.push(format!(
                    "corpus frozen glob '{glob}' is declared in {option}, but it marks {marked} document{} now — drop it from {option}.",
                    if marked == 1 { "" } else { "s" }
                ));
            }
        } else if !loaded.is_empty() && marked == 0 {
            faults.push(format!(
                "corpus frozen glob '{glob}' marks none of the corpus's {} documents — correct the glob, or name it in {option} if its folder holds no record yet. Removing it is not the same: a record that lands there later is read as live.",
                loaded.len()
            ));
        }
    }
    Ok(faults)
}

/// JavaScript's string order: by UTF-16 code units.
fn js_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `contentName`: 64 bits of a sha256 of the sorted entries as JSON (`[[path, text], …]`).
pub fn content_name(files: &[(String, String)]) -> String {
    let mut entries: Vec<&(String, String)> = files.iter().collect();
    entries.sort_by(|a, b| js_cmp(&a.0, &b.0));
    let json = serde_json::to_string(&entries).unwrap_or_default();
    let digest = Sha256::digest(json.as_bytes());
    digest.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// `notCanonical`: why a key is not one canonical repo-relative POSIX path.
fn not_canonical(p: &str) -> Option<&'static str> {
    if p.is_empty() {
        return Some("is empty");
    }
    if p.contains('\\') {
        return Some("contains a backslash");
    }
    let b = p.as_bytes();
    if p.starts_with('/') || (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':') {
        return Some("is absolute");
    }
    if p.split('/').any(|s| s == "..") {
        return Some("contains '..'");
    }
    if p.starts_with("./") {
        return Some("starts with './'");
    }
    // `posix.normalize(p) !== p`: an empty or `.` segment (no `..` is left by now), or a trailing `/`.
    if p.ends_with('/') || (p != "." && p.split('/').any(|s| s.is_empty() || s == ".")) {
        return Some("is not normalised");
    }
    None
}

/// `refuseUnlessCanonical`
fn refuse_unless_canonical(paths: &[String], words: &Words) -> Result<(), Refused> {
    let from_text = words.step("corpusFromText");
    let config = |m: String| Err(Refused::Config(m));
    let mut directories: Vec<(String, String)> = Vec::new();
    let mut spellings: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for p in paths {
        if let Some(why) = not_canonical(p) {
            return config(format!(
                "{from_text}: '{p}' {why} — key every file by its repo-relative POSIX path, as corpus() indexes it (e.g. {}).",
                words.text("docs/guide.md")
            ));
        }
        let segments: Vec<&str> = p.split('/').collect();
        if let Some(dir) = segments[..segments.len() - 1]
            .iter()
            .find(|s| BUILTIN_IGNORE.contains(s))
        {
            return config(format!(
                "{from_text}: '{p}' lies under '{dir}/', a directory corpus() never walks — a test over it would pass on a file CI cannot see. Move it, or leave it out."
            ));
        }
        for i in 1..=segments.len() {
            let prefix = segments[..i].join("/");
            if i < segments.len() && !directories.iter().any(|(d, _)| *d == prefix) {
                directories.push((prefix.clone(), p.clone()));
            }
            let folded = prefix.to_lowercase();
            match spellings.get(&folded) {
                None => {
                    spellings.insert(folded, prefix);
                }
                Some(seen) if *seen != prefix => {
                    return config(format!(
                        "{from_text}: '{prefix}' and '{seen}' differ only in letter case — a case-insensitive disk (the macOS and Windows default) cannot hold both, so the map would index a tree corpus() could not. Spell them one way."
                    ));
                }
                Some(_) => {}
            }
        }
    }
    for p in paths {
        if let Some((_, under)) = directories.iter().find(|(d, _)| d == p) {
            return config(format!(
                "{from_text}: '{p}' is a file and also the directory of '{under}' — on disk one path cannot be both. Rename one of them."
            ));
        }
    }
    Ok(())
}

/// `posix.normalize(p.replace(/\\/g, '/')).replace(/\/$/, '')`: Node's normalisation, then one
/// trailing `/` dropped (`/` itself becomes the empty text).
fn js_normal(p: &str) -> String {
    let normalised = eess_kernel::paths::normalize(&p.replace('\\', "/"));
    normalised
        .strip_suffix('/')
        .map_or_else(|| normalised.clone(), str::to_string)
}

/// `refuseReservedRoot`
fn refuse_reserved_root(root: &str, words: &Words) -> Result<(), Refused> {
    let normal = js_normal;
    let (mine, reserved) = (normal(root), normal(TEXT_ROOT));
    let under = |p: &str, q: &str| p == q || p.starts_with(&format!("{q}/"));
    if under(&mine, &reserved) || under(&reserved, &mine) {
        return Err(Refused::Config(format!(
            "{}: root '{root}' lies under or above '{TEXT_ROOT}', where default roots are named by their content. Leave `root` unset, or name a root outside it.",
            words.step("corpusFromText")
        )));
    }
    Ok(())
}

/// What `corpusFromText` decides before `assembleCorpus`: its root (the caller's, refused when it
/// lies under or above the default roots' home; else named by the map's content), the index (the
/// map's keys in JavaScript's order, each refused unless canonical), and the roots (by default every
/// `.md` key).
#[derive(Clone, Debug, PartialEq)]
pub struct TextPlan {
    pub root: String,
    pub paths: Vec<String>,
    pub roots: Vec<String>,
}

/// [`TextPlan`] of `corpusFromText(files, { root, ...options })`, `files` in the map's order.
pub fn text_plan(
    files: &[(String, String)],
    root: Option<&str>,
    options: &Options,
) -> Result<TextPlan, Refused> {
    if let Some(r) = root {
        refuse_reserved_root(r, &options.words)?;
    }
    let root = root.map_or_else(
        || format!("{TEXT_ROOT}/{}", content_name(files)),
        str::to_string,
    );
    let mut paths: Vec<String> = files.iter().map(|(k, _)| k.clone()).collect();
    paths.sort_by(|a, b| js_cmp(a, b));
    refuse_unless_canonical(&paths, &options.words)?;
    let roots = options.roots.clone().unwrap_or_else(|| {
        paths
            .iter()
            .filter(|p| p.ends_with(".md"))
            .cloned()
            .collect()
    });
    Ok(TextPlan { root, paths, roots })
}

/// `corpusFromText(files, { root, ...options })`. `files` in the map's order; the root defaults to
/// `/__eess_text_corpus__/<contentName>`.
pub fn corpus_from_text(
    files: &[(String, String)],
    root: Option<&str>,
    options: &Options,
) -> Result<Corpus, Refused> {
    let TextPlan { root, paths, roots } = text_plan(files, root, options)?;
    let read = |rel: &str| {
        files
            .iter()
            .find(|(k, _)| k == rel)
            .map(|(_, t)| t.clone())
            .unwrap_or_default()
    };
    assemble(&root, paths, &read, &roots, options)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    /// Bug 1107: a root that loads a document is tried against the paths that end as a document
    /// does, not against every path of the index; a root that loads nothing is still tried against
    /// every path, and is refused by what it matched.
    #[test]
    fn a_root_that_loads_a_document_is_not_tried_against_every_path() {
        let mut paths: Vec<String> = (0..500).map(|i| format!("data/r{i:03}.json")).collect();
        paths.extend(s(&["docs/a.md", "docs/b.md", "docs/c.txt", "src/x.ts"]));
        let tried = |roots: &[&str]| {
            let o = Options {
                roots: Some(s(roots)),
                ..Options::default()
            };
            let before = glob_tries();
            let selected = select(&paths, &s(roots), &o);
            (selected, glob_tries() - before)
        };
        // Two documents: the root is asked of each until one loads, then of each to select them.
        let (selected, tries) = tried(&["docs/**"]);
        assert_eq!(
            selected.unwrap(),
            vec![
                ("docs/a.md".to_string(), false),
                ("docs/b.md".to_string(), false)
            ]
        );
        assert!(
            tries <= 6,
            "{tries} tries of a glob for 2 documents among 504 paths"
        );
        // A root that loads nothing is tried against every path, and says what it matched.
        let (selected, tries) = tried(&["docs/**", "src/**", "gone/**"]);
        let Err(Refused::Config(m)) = selected else {
            panic!("not refused")
        };
        assert!(
            m.starts_with("corpus roots 'src/**' matches files but no Markdown document; 'gone/**' matches no file — so every rule"),
            "{m}"
        );
        assert!(
            tries >= 2 * 504,
            "{tries} tries for two roots that load nothing"
        );
    }

    #[test]
    fn a_dead_root_beside_a_live_one_is_refused() {
        let files = vec![("docs/a.md".to_string(), "# A".to_string())];
        let o = Options {
            roots: Some(s(&["docs/**", "dcos/**"])),
            ..Options::default()
        };
        let Err(Refused::Config(m)) = corpus_from_text(&files, None, &o) else {
            panic!("not refused")
        };
        assert!(
            m.starts_with("corpus root 'dcos/**' matches no file — so every rule"),
            "{m}"
        );
    }

    /// eess bug 0478 (finding 6089): a root that matches files but no Markdown, beside a root that
    /// loads, is refused as a dead root is, and `expectEmptyRoots` is the one way to keep it. Stock
    /// 8595143 loaded the corpus and said nothing.
    #[test]
    fn a_root_with_files_but_no_markdown_beside_a_live_one_is_refused_unless_declared() {
        let files: Vec<(String, String)> = [
            ("docs/a.md", "# A"),
            ("adr/one.txt", "one"),
            ("src/x.ts", "export {}"),
        ]
        .iter()
        .map(|(p, t)| (p.to_string(), t.to_string()))
        .collect();
        let o = |empty: &[&str]| Options {
            roots: Some(s(&["docs/**", "adr/*.txt", "src/**/*.ts"])),
            expect_empty_roots: s(empty),
            ..Options::default()
        };
        let Err(Refused::Config(m)) = corpus_from_text(&files, None, &o(&[])) else {
            panic!("not refused")
        };
        assert!(
            m.starts_with("corpus roots 'adr/*.txt' matches files but no Markdown document; 'src/**/*.ts' matches files but no Markdown document — so every rule"),
            "{m}"
        );
        // Declared, the code glob is kept; the undeclared one is still named.
        let Err(Refused::Config(m)) = corpus_from_text(&files, None, &o(&["src/**/*.ts"])) else {
            panic!("not refused")
        };
        assert!(
            m.starts_with(
                "corpus root 'adr/*.txt' matches files but no Markdown document — so every rule"
            ),
            "{m}"
        );
        let c = corpus_from_text(&files, None, &o(&["src/**/*.ts", "adr/*.txt"])).unwrap();
        assert_eq!(c.documents.len(), 1);
        // An ignored Markdown file is not a document either.
        let o = Options {
            roots: Some(s(&["docs/a.md", "adr/**"])),
            ignore: s(&["adr/**/*.md"]),
            ..Options::default()
        };
        let mut files = files;
        files.push(("adr/b.md".to_string(), "# B".to_string()));
        let Err(Refused::Config(m)) = corpus_from_text(&files, None, &o) else {
            panic!("not refused")
        };
        assert!(
            m.starts_with("corpus root 'adr/**' matches files but no Markdown document"),
            "{m}"
        );
        // Every root without Markdown is not refused here: the corpus is empty (plan 0456).
        let o = Options {
            roots: Some(s(&["src/**/*.ts"])),
            ..Options::default()
        };
        assert!(
            corpus_from_text(&files, None, &o)
                .unwrap()
                .documents
                .is_empty()
        );
    }

    /// eess bug 0497 (finding 6089): with no `frozen` option no document is frozen, whatever its
    /// folder; the caller's globs still freeze. Stock 8595143 froze `**/completed/**` and
    /// `**/archived/**` by default.
    #[test]
    fn a_corpus_freezes_nothing_unless_its_caller_names_the_folders() {
        let files: Vec<(String, String)> =
            ["plans/a.md", "plans/completed/b.md", "x/archived/c.md"]
                .iter()
                .map(|p| (p.to_string(), "# T".to_string()))
                .collect();
        let frozen = |o: &Options| -> Vec<(String, bool)> {
            corpus_from_text(&files, None, o)
                .unwrap()
                .documents
                .into_iter()
                .map(|d| (d.rel, d.frozen))
                .collect()
        };
        let none = frozen(&Options::default());
        assert!(none.iter().all(|(_, f)| !f), "{none:?}");
        let named = frozen(&Options {
            frozen: Some(s(&["**/completed/**", "**/archived/**"])),
            ..Options::default()
        });
        assert_eq!(
            named,
            vec![
                ("plans/a.md".to_string(), false),
                ("plans/completed/b.md".to_string(), true),
                ("x/archived/c.md".to_string(), true),
            ]
        );
    }

    #[test]
    fn a_frozen_glob_that_marks_nothing_is_refused() {
        let files = vec![("docs/a.md".to_string(), "# A".to_string())];
        let o = Options {
            frozen: Some(s(&["docs/old/**", "/docs/**"])),
            ..Options::default()
        };
        let Err(Refused::Config(m)) = corpus_from_text(&files, None, &o) else {
            panic!("not refused")
        };
        assert!(
            m.starts_with(
                "corpus frozen glob 'docs/old/**' marks none of the corpus's 1 documents"
            ),
            "{m}"
        );
        assert!(m.contains("corpus frozen glob '/docs/**': a leading `/` can never match a path relative to the corpus's `cwd`. Write the glob as `docs/**`."), "{m}");
    }

    /// Node's `posix.normalize`, then one trailing `/` dropped: `/` is the empty text, so it lies
    /// above every root (the recorded host case `corpusFromText-root-above-reserved`).
    #[test]
    fn a_root_is_normalised_as_node_normalises_it() {
        for (p, n) in [
            ("/", ""),
            ("/a/b/", "/a/b"),
            ("a\\b/./c", "a/b/c"),
            ("../x/..", ".."),
            ("/../x", "/x"),
            ("x/..", "."),
            ("", "."),
            ("__eess_text_corpus__/x", "__eess_text_corpus__/x"),
        ] {
            assert_eq!(js_normal(p), n, "{p}");
        }
        assert!(refuse_reserved_root("/", &Words::default()).is_err());
        assert!(refuse_reserved_root("__eess_text_corpus__/x", &Words::default()).is_ok());
        assert!(refuse_reserved_root("/__eess_text_corpus__/x/", &Words::default()).is_err());
    }

    /// The recorded loader cases of a glob led by `!` (finding 5627): `cases/host/eess-md.json`,
    /// recorded from stock eess by `record/md-host-scenarios.mjs`, loaded here from the same texts
    /// and options. Each answers the root and the documents with their frozen flags, or the
    /// message eess-md throws, as stock's picomatch negates the glob.
    #[test]
    fn a_glob_led_by_a_bang_loads_as_picomatch_negates_it() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../conformance/cases/host/eess-md.json"
        );
        let recorded: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let answer = |key: &str| {
            recorded["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["key"] == key)
                .unwrap_or_else(|| panic!("no recorded case {key}"))["answer"]
                .clone()
        };
        // `SPANS` of the scenarios, texts and all: a text corpus's root names its texts.
        let spans: Vec<(String, String)> = [
            (
                "a/b/x.md",
                "# X\n\n[y](../../c/y.md), [z](../../z.md) and [gone](../gone.md)\n",
            ),
            ("a/y.md", "# AY\n"),
            ("c/y.md", "# Y\n"),
            ("c/.h.md", "# H\n"),
            ("docs/a.md", "# A\n"),
            ("docs/sub/b.md", "# B\n"),
            ("docs/.h.md", "# H\n"),
            ("z.md", "# Z\n"),
        ]
        .iter()
        .map(|(p, t)| (p.to_string(), t.to_string()))
        .collect();
        let o = |roots: &[&str], ignore: &[&str], frozen: Option<&[&str]>, empty: [&[&str]; 2]| {
            Options {
                roots: (!roots.is_empty()).then(|| s(roots)),
                frozen: frozen.map(s),
                ignore: s(ignore),
                expect_empty_roots: s(empty[0]),
                expect_empty_frozen: s(empty[1]),
                words: Words::default(),
            }
        };
        let none: [&[&str]; 2] = [&[], &[]];
        let cases = [
            ("negated-root", o(&["!docs/**"], &[], None, none)),
            (
                "negated-root-beside-another",
                o(&["z.md", "!a/**"], &[], None, none),
            ),
            (
                "doubly-negated-root",
                o(&["!!docs/**", "!!!c/**"], &[], None, none),
            ),
            ("negated-ignore", o(&["**/*.md"], &["!docs/**"], None, none)),
            ("negated-frozen", o(&[], &[], Some(&["!docs/**"]), none)),
            (
                "negated-frozen-marks-none",
                o(&["docs/**"], &[], Some(&["!docs/**"]), none),
            ),
            (
                "negated-root-only-ignored",
                o(&["docs/**", "!docs/**"], &["!docs/**"], None, none),
            ),
            (
                "negated-root-declared-empty",
                o(&["docs/**", "!**"], &[], None, [&["!**"], &[]]),
            ),
            (
                "negated-frozen-declared-empty",
                o(&["docs/**"], &[], Some(&["!**"]), [&[], &["!**"]]),
            ),
        ];
        for (name, o) in cases {
            let key = format!("corpusFromText-{name}");
            let stock = answer(&key);
            match corpus_from_text(&spans, None, &o) {
                Ok(c) => {
                    let documents: Vec<serde_json::Value> = c
                        .documents
                        .iter()
                        .map(|d| {
                            serde_json::json!([d.rel, d.frozen, format!("{}/{}", c.root, d.rel)])
                        })
                        .collect();
                    assert_eq!(stock["value"]["root"], c.root, "{key}");
                    assert_eq!(
                        stock["value"]["documents"],
                        serde_json::Value::from(documents),
                        "{key}"
                    );
                }
                Err(Refused::Config(m)) => assert_eq!(stock["threw"]["message"], m, "{key}"),
                Err(e) => panic!("{key}: {e:?}"),
            }
        }
    }

    #[test]
    fn walk_order_sorts_each_folder_by_name() {
        assert_eq!(
            walk_order(&s(&["a-c.md", "a/b.md"])),
            s(&["a/b.md", "a-c.md"])
        );
    }
}
