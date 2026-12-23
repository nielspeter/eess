//! The Markdown side of a binding: eess-md's `corpus()`, as far as the bindings read a document
//! (its tables, its code blocks, its prose lines).
use eess_kernel::glob::Glob;
use eess_kernel::source_roots::SourceText;
use eess_kernel::words::Words;
use eess_kernel::{js, paths};
use serde_json::Value;
use std::cell::OnceCell;
use std::collections::HashMap;

use crate::model;
use crate::prose;
use crate::re::units;

pub struct Doc {
    pub rel: String,
    pub file: String,
    pub text: String,
    /// The syntax tree and the model, parsed when a binding first reads either. eess parses every
    /// document of a corpus as it loads; a binding that reads few of them (md-gherkin reads only
    /// the documents that cite a feature file) need not pay for the rest (finding 1306).
    parsed: OnceCell<(Value, model::Document)>,
}

impl Doc {
    fn parsed(&self) -> &(Value, model::Document) {
        self.parsed.get_or_init(|| {
            let tree = crate::parse::parse(&self.text);
            let m = model::build_of(&tree, &self.text);
            (tree, m)
        })
    }

    /// The document's syntax tree.
    pub fn tree(&self) -> &Value {
        &self.parsed().0
    }

    /// The document's model: its tables, code blocks and headings.
    pub fn m(&self) -> &model::Document {
        &self.parsed().1
    }

    /// `proseText(doc.text, 'closed-fences', doc.root).split('\n')`
    pub fn prose_lines(&self) -> Vec<Vec<u16>> {
        let lines: Vec<Vec<u16>> = self.text.split('\n').map(units).collect();
        let facts = prose::facts(self.tree(), &lines);
        prose::prose_lines(&lines, &facts, false)
    }
}

pub struct Corpus {
    pub root: String,
    pub docs: Vec<Doc>,
    /// Every file of the tree, as the walk found it.
    pub paths: Vec<String>,
}

const BUILTIN_IGNORE: [&str; 7] = [
    "node_modules",
    ".git",
    "dist",
    "coverage",
    ".output",
    ".nuxt",
    ".vercel",
];

/// The kernel's `walkFiles` from a root, as paths below it, in the working directory `cwd`; an empty
/// root is the working directory.
pub fn walk_files(cwd: &str, root: &str, ignore: &[&str]) -> Vec<String> {
    let root = if root.is_empty() { "." } else { root };
    eess_kernel::file_walk::walk_files(cwd, root, root, &|name| ignore.contains(&name))
}

/// What a `corpus()` call declares beside its `roots`, `cwd` and `ignore`: its `frozen` globs (`None`
/// is the default, which is not judged), `expectEmptyRoots` and `expectEmptyFrozen`. No binding reads
/// a document's frozen flag; each is read for the refusals eess-md makes of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Declared {
    pub frozen: Option<Vec<String>>,
    pub expect_empty_roots: Vec<String>,
    pub expect_empty_frozen: Vec<String>,
    /// The words of the host that wrote the call, which it is refused in.
    pub words: Words,
}

/// `corpus({ roots, cwd, ignore })`, run in the working directory `from` (finding 4153): `Err` is the
/// `ArchConfigError`'s message. `cwd` absent is `from`, absolute; one given is kept as written, so a
/// relative one gives relative files, read from `from`.
pub fn corpus(
    roots: &[String],
    cwd: Option<&str>,
    ignore: &[String],
    from: &str,
) -> Result<Corpus, String> {
    corpus_declared(roots, cwd, ignore, from, &Declared::default())
}

/// [`corpus`] with what the call declares besides: eess-md's refusals of an `expectEmptyRoots` name
/// that is not a root or whose root loads (bug 0475), a declared-empty root left out of the dead
/// roots, and the frozen globs' faults (bug 0499), worded as eess-md words them.
pub fn corpus_declared(
    roots: &[String],
    cwd: Option<&str>,
    ignore: &[String],
    from: &str,
    declared: &Declared,
) -> Result<Corpus, String> {
    use eess_md_native::corpus_load::{self, Refused};
    let refused = |r: Refused| match r {
        Refused::Config(m) | Refused::Unreadable(m) => m,
    };
    let root = cwd.map_or_else(|| from.to_string(), str::to_string);
    // An empty `cwd` names no folder (finding 5993): refused by name, never walked.
    if let Some(why) = eess_kernel::file_walk::empty_folder_refusal("corpus()'s cwd", &root) {
        return Err(why);
    }
    let paths = walk_files(from, &root, &BUILTIN_IGNORE);
    let globs: Vec<Glob> = roots
        .iter()
        .map(|r| Glob::negatable(r, false))
        .collect::<Result<_, _>>()?;
    let ignores: Vec<Glob> = ignore
        .iter()
        .map(|r| Glob::negatable(r, false))
        .collect::<Result<_, _>>()?;
    let ignored = |rel: &str| ignores.iter().any(|g| g.is_match(rel));
    let empty = corpus_load::declared_empty(&declared.expect_empty_roots);
    let faults =
        corpus_load::declared_empty_faults(roots, &empty, &paths, &ignored, &declared.words)
            .map_err(refused)?;
    if !faults.is_empty() {
        return Err(faults.join(" "));
    }
    let dead: Vec<String> = roots
        .iter()
        .zip(&globs)
        .filter(|(written, _)| !empty.contains(written))
        .filter_map(|(written, glob)| {
            let hits: Vec<&String> = paths.iter().filter(|p| glob.is_match(p)).collect();
            if hits.is_empty() {
                Some(format!("'{written}' matches no file"))
            } else if hits.iter().all(|p| ignored(p)) {
                Some(format!("'{written}' matches only ignored files"))
            } else {
                None
            }
        })
        .collect();
    if !dead.is_empty() && dead.len() < roots.len() {
        return Err(format!(
            "corpus root{} {} — so every rule over this corpus would judge less than you named. Correct the glob, remove the root, or name it in {} if it is empty on purpose.",
            if dead.len() > 1 { "s" } else { "" },
            dead.join("; "),
            declared.words.step("expectEmptyRoots")
        ));
    }
    let docs = paths
        .iter()
        .filter(|rel| {
            rel.ends_with(".md") && globs.iter().any(|g| g.is_match(rel)) && !ignored(rel)
        })
        .map(|rel| {
            let file = paths::join(&[&root, rel]);
            // `readFileSync` throws on a document it cannot read; the binding throws that, and the
            // gate fails the check (finding 5011). Node's own wording of the error is not kept.
            let text = js::read_utf8(&std::path::Path::new(from).join(&file).to_string_lossy())
                .map_err(|e| format!("{file} cannot be read: {e}"))?;
            Ok(Doc {
                rel: rel.clone(),
                file,
                text,
                parsed: OnceCell::new(),
            })
        })
        .collect::<Result<Vec<Doc>, String>>()?;
    let loaded: Vec<&str> = docs.iter().map(|d| d.rel.as_str()).collect();
    if let Some(refusal) = corpus_load::frozen_refusal(
        declared.frozen.as_deref(),
        &declared.expect_empty_frozen,
        &loaded,
        &declared.words,
    )
    .map_err(refused)?
    {
        return Err(refusal);
    }
    Ok(Corpus { root, docs, paths })
}

/// `corpusFromText(files, { root, roots, ignore })`: eess-md-native's loader (`corpus_load`), its
/// documents as a binding reads them. `files` in the map's order. `Err` is the `ArchConfigError`'s
/// message, or why a glob is not read.
///
/// Then, as eess-md's `register` does, the texts are claimed at the corpus's root on `realm` (the
/// kernel's `registerSourceText`, ADR-024): a rule run on a session holding that registry reads a
/// violating document's `eess-exclude` comments from its text, never from the disk (finding 2503).
/// A refusal is the kernel's, worded as eess-md words it.
pub fn corpus_from_text(
    files: &[(String, String)],
    root: Option<&str>,
    roots: Option<Vec<String>>,
    ignore: &[String],
    realm: &mut SourceText,
) -> Result<Corpus, String> {
    use eess_md_native::corpus_load::{self, Refused};
    let options = corpus_load::Options {
        roots,
        ignore: ignore.to_vec(),
        ..corpus_load::Options::default()
    };
    let loaded = corpus_load::corpus_from_text(files, root, &options).map_err(|r| match r {
        Refused::Config(m) | Refused::Unreadable(m) => m,
    })?;
    // `registerSourceText` keeps the texts (eess's registry holds the caller's map), so they are copied.
    let texts: Vec<(String, Option<String>)> = files
        .iter()
        .map(|(rel, text)| (rel.clone(), Some(text.clone())))
        .collect();
    realm.register(&loaded.root, &texts).map_err(|e| {
        if root.is_some() {
            format!(
                "corpusFromText: {} If the cause is the root you set: leave `root` unset, so the texts name their own root, or name a root that does not exist and is used for one map only.",
                e.message
            )
        } else {
            format!("corpusFromText: {}", e.message)
        }
    })?;
    let docs = loaded
        .documents
        .into_iter()
        .map(|d| Doc {
            file: paths::join(&[&loaded.root, &d.rel]),
            rel: d.rel,
            text: d.text,
            parsed: OnceCell::new(),
        })
        .collect();
    Ok(Corpus {
        root: loaded.root,
        docs,
        paths: loaded.file_index.to_vec(),
    })
}

/// The corpora one process has loaded, by the arguments of [`corpus`]. The harness's `bindings` runs
/// every case under five reporting variants and many cases name the same corpus; the files do not
/// change during the run, so the same arguments give the corpus already loaded, with the documents
/// it has parsed (finding 1306). Arguments that fail are not kept: they fail again the same way.
#[derive(Default)]
pub struct Corpora(HashMap<CorpusArgs, Corpus>);

/// `(roots, cwd, ignore, from)`
type CorpusArgs = (Vec<String>, Option<String>, Vec<String>, String);

impl Corpora {
    /// `corpus(roots, cwd, ignore)` in the working directory `from`, loaded once per distinct
    /// arguments.
    pub fn corpus(
        &mut self,
        roots: &[String],
        cwd: Option<&str>,
        ignore: &[String],
        from: &str,
    ) -> Result<&Corpus, String> {
        let key = (
            roots.to_vec(),
            cwd.map(str::to_string),
            ignore.to_vec(),
            from.to_string(),
        );
        match self.0.entry(key) {
            std::collections::hash_map::Entry::Occupied(e) => Ok(e.into_mut()),
            std::collections::hash_map::Entry::Vacant(e) => {
                Ok(e.insert(corpus(roots, cwd, ignore, from)?))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corr::{self, Direction, Item, Side};

    /// A correspondence finding on a registered document, run on a session holding `realm`.
    fn findings_on(doc: &Doc, realm: SourceText) -> Vec<String> {
        let mut io = crate::preset::session(&eess_kernel::Invocation::of_process().cwd);
        io.source_text = realm;
        let left = Side {
            label: "diagram class".to_string(),
            items: vec![Item {
                key: "Ghost".to_string(),
                name: "Ghost".to_string(),
                file: Some(doc.file.clone()),
                line: Some(4),
            }],
            source_empty: false,
        };
        let right = Side {
            label: "TS class".to_string(),
            items: Vec::new(),
            source_empty: false,
        };
        let found = corr::violations(
            &left,
            &right,
            Direction::LeftToRight,
            "crossval/embedded-diagram",
            None,
            None,
            None,
            &mut io,
        );
        assert_eq!(io.stderr, "", "nothing said on stderr");
        found.violations.into_iter().map(|v| v.element).collect()
    }

    /// A document the corpus cannot read stops the load, as `readFileSync` throws in eess-md's
    /// `corpus()`; it used to be read as an empty document, so a rule over it could pass (finding
    /// 5011).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_document_that_cannot_be_read_stops_the_corpus() {
        use std::os::unix::fs::PermissionsExt;
        let dir =
            std::env::temp_dir().join(format!("eess-crossval-unreadable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let made = std::fs::create_dir_all(dir.join("docs"))
            .and_then(|()| std::fs::write(dir.join("docs/a.md"), "# A\n"))
            .and_then(|()| std::fs::write(dir.join("docs/locked.md"), "# Locked\n"))
            .and_then(|()| {
                std::fs::set_permissions(
                    dir.join("docs/locked.md"),
                    std::fs::Permissions::from_mode(0o000),
                )
            });
        assert!(made.is_ok(), "{made:?}");
        // root reads anything: the case has nothing to say there
        let readable = std::fs::read(dir.join("docs/locked.md")).is_ok();
        let loaded = corpus(&["docs/**".to_string()], None, &[], &dir.to_string_lossy());
        let _ = std::fs::remove_dir_all(&dir);
        if readable {
            return;
        }
        let Err(message) = loaded else {
            panic!("the corpus loaded with an unreadable document");
        };
        assert!(message.contains("locked.md cannot be read"), "{message}");
    }

    // Finding 2503: eess reads a `corpusFromText` document's waivers from its registered text.
    #[test]
    fn a_waiver_in_a_registered_text_waives_a_correspondence_finding() {
        let text = "# A\n\n<!-- eess-exclude crossval/embedded-diagram: lands later -->\nGhost\n";
        let files = vec![("docs/a.md".to_string(), text.to_string())];
        let mut realm = SourceText::default();
        let corpus = corpus_from_text(&files, None, None, &[], &mut realm).unwrap();
        let doc = &corpus.docs[0];
        assert!(
            doc.file.starts_with("/__eess_text_corpus__/"),
            "{}",
            doc.file
        );
        assert_eq!(findings_on(doc, realm), Vec::<String>::new());
        // The same document on a session no corpus registered on: the disk has no such file.
        assert_eq!(findings_on(doc, SourceText::default()), vec!["Ghost"]);
    }

    /// A root that matches no file beside one that loads is refused by `corpusFromText`, and the
    /// binding throws eess-md's message unchanged (eess-md bug 0465; the text is what stock 8595143's
    /// `corpusFromText({ 'docs/a.md': '# A\n' }, { roots: ['docs/**', 'dcos/**'] })` throws).
    #[test]
    fn a_dead_root_is_refused_with_eess_mds_message() {
        let files = vec![("docs/a.md".to_string(), "# A\n".to_string())];
        let roots = Some(vec!["docs/**".to_string(), "dcos/**".to_string()]);
        let refused = corpus_from_text(&files, None, roots, &[], &mut SourceText::default()).err();
        assert_eq!(
            refused.as_deref(),
            Some(
                "corpus root 'dcos/**' matches no file — so every rule over this corpus would judge less than you named. Correct the glob, remove the root, or name it in expectEmptyRoots if it is empty on purpose."
            )
        );
    }

    #[test]
    fn a_registration_refusal_is_worded_as_eess_md_words_it() {
        let mut realm = SourceText::default();
        let one = vec![("docs/a.md".to_string(), "# A\n".to_string())];
        let other = vec![("docs/a.md".to_string(), "# B\n".to_string())];
        let root = Some("/eess-native-unit/never/on/disk");
        assert!(corpus_from_text(&one, root, None, &[], &mut realm).is_ok());
        // The same texts again are accepted; other texts at the same root are refused.
        assert!(corpus_from_text(&one, root, None, &[], &mut realm).is_ok());
        let refused = corpus_from_text(&other, root, None, &[], &mut realm)
            .err()
            .unwrap_or_default();
        assert!(
            refused.starts_with("corpusFromText: registerSourceText: root '/eess-native-unit/never/on/disk' is already claimed with other texts")
                && refused.ends_with("If the cause is the root you set: leave `root` unset, so the texts name their own root, or name a root that does not exist and is used for one map only."),
            "{refused}"
        );
    }
}
