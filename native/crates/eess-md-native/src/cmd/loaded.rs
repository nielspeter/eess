//! Corpora a host loaded (`load`), held for as long as the host holds the corpus object: the host
//! keeps a ticket, not the corpus (finding 4313). The texts and parses live here once; the host reads
//! a document's text, model or tree by ticket and index when its code asks (`read`), and gives the
//! ticket back when its corpus object and every document of it are gone (`release`).
//!
//!   {"op":"load","root":"/abs","walk":{"ignoreDirs":[…]}|true,"options":{roots, frozen, ignore,
//!    expectEmptyRoots, expectEmptyFrozen},"texts":null}                       (`corpus()`)
//!   {"op":"load","root":"/abs","fileIndex":[…],"options":{…},"texts":null}   (a host's own walk)
//!   {"op":"load","root":"/abs"|null,"options":{…},"texts":{relPath: text}}  (`corpusFromText()`)
//!       → {"ok":true,"ticket":7,"key":"…","hashes":[…],"chars":…,"held":{…},"root":"/abs",
//!          "documents":[[relPath, frozen], …],"fileIndex":[…] (a text corpus's, or the walk's),
//!          "ms":…}, or
//!         {"ok":false,"refused":"…","subject":"corpus"|"corpusFromText","chars"?:…}, or
//!         {"ok":false,"unreadable":relPath}, or {"ok":false,"reason":"…"}
//!     The engine decides what the corpus is, as eess-md's `corpus.ts` decides it (finding 5302):
//!     a text corpus's root (the caller's, or named by the texts' content), its index (the keys in
//!     JavaScript's order) and its default roots; which files load, in the index's order (a `.md`
//!     path a root matches and no `ignore` glob does), each frozen or not; and every refusal, worded
//!     as eess-md's `ArchConfigError` of `subject`, which the host throws (`chars` with a refusal of
//!     the frozen globs, which eess-md makes after it reserved the parse memo). The engine walks the
//!     disk (`walk`: `walkFiles`' order, the folders named never entered, finding 5956) and answers
//!     the walk as the index; a host that walked sends its own (`fileIndex`). A document's text is read from
//!     `root` (as Node reads a file as UTF-8: bytes that are not UTF-8
//!     become U+FFFD), or from `texts` for a text corpus. `key` names the content (root, documents,
//!     frozen flags, texts, index, globs): corpora of one content are one held corpus on a link.
//!     `hashes` names each document's text (`documents`' hash): what a host keys what it read of a
//!     text by, across corpora. `chars` is the documents' length in UTF-16 units, as JavaScript counts a string; `held`, what
//!     the store holds now (tickets, corpora, documents, distinct texts and their bytes), and what
//!     every parse the process holds weighs (`weight`, finding 4391).
//!   {"op":"read","ticket":7,"doc":0,"part":"text"|"model"|"fm"|"plain"} → {"ok":true,"value":…}
//!   {"op":"read","ticket":7,"docs":[0,1,…],"part":…} → {"ok":true,"value":[…]}, in that order
//!     With `"ahead":[2,3,…]` (`fm` and `plain` only), those documents' trees are made next on the
//!     pool's threads while the host reads this answer, and a later read takes them (finding 4697).
//!     `text`; `model`, `{sections, tables, codeBlocks}` as `documents` sends it, of the reading
//!     eess-md picks; `fm` and `plain`, the two readings as `documents` sends them; `root`, the
//!     reading eess-md's `parseMarkdown` picks of them (finding 5209).
//!     A `text` read in a request the seam frames (`"framed": true`, finding 4546) is answered
//!     framed too (finding 4710): `{"ok":true,"lengths":[…]}`, one line break, then the texts as
//!     they are, one after another, each as long as its length in UTF-16 units (as JavaScript
//!     slices a string), so the host takes each by a slice, with nothing escaped or parsed.
//!   {"op":"read","text":"…","part":"fm"|"plain"} → {"ok":true,"value":tree}
//!     A text that is no corpus document (eess-md's `parseMarkdown` of any other text): one of its
//!     two readings, as `fm` and `plain` read a document's.
//!   {"op":"release","ticket":7} → {"ok":true}
//!
//! The store is the process's, not a link's: a host's function the engine calls back runs while the
//! link that judges is held, and reads its documents through another link.
use std::collections::HashMap;
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, PoisonError};

use eess_kernel::bounded::BoundedMap;
use eess_kernel::words::Words;
use rayon::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::corpus_load::{self, Corpus, Document};
use crate::judge::{Given, Held};
use crate::link_rule::Parsed;

/// A corpus a host loaded: what a held corpus is made from, and each document's parse.
pub struct Loaded {
    /// The documents' texts are empty here: each is held once, by its parse.
    corpus: Corpus,
    /// A text corpus's files; each document's text is its parse's.
    texts: Option<crate::judge::FileTexts>,
    parsed: Vec<Parsed>,
    hashes: Vec<String>,
    key: String,
    /// The boxes `taskItems()` read, shared by every corpus held of this one.
    boxes: crate::judge::Boxes,
    /// Trees a read asked to be made ahead, by document and reading, until a read takes them.
    ahead: Mutex<HashMap<(usize, Reading), Arc<Slot>>>,
    /// The store's [`forget`] count when it was loaded: its parses are shared only with a load
    /// made since the same one.
    generation: u64,
    /// Each document's running text as `collectMentions` scans it, read from its tree the first
    /// time a call asks and kept while the corpus is held (bug 0707: read again, each call parsed
    /// the whole document).
    phrasings: Vec<
        std::sync::OnceLock<(
            Arc<crate::handoff::mentions::Phrasing>,
            Arc<crate::weight::Weight>,
        )>,
    >,
}

/// Which of a document's two readings a tree is: front matter read (`fm`) or not (`plain`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Reading {
    FrontMatter,
    Plain,
}

impl Reading {
    /// The reading eess-md's `parseMarkdown` picks of a document: front matter, unless its line-1
    /// block was read as Markdown.
    fn picked(parsed: &Parsed) -> Reading {
        if parsed.not_read.is_some() {
            Reading::Plain
        } else {
            Reading::FrontMatter
        }
    }

    fn of(part: &str) -> Option<Reading> {
        match part {
            "fm" => Some(Reading::FrontMatter),
            "plain" => Some(Reading::Plain),
            _ => None,
        }
    }
}

/// One tree asked for ahead: not begun, being made by a thread, or made.
enum Ahead {
    Asked,
    Making,
    Made(String),
    /// Begun and given up (the making panicked): the read that takes it makes it itself.
    Failed,
}

/// A tree made ahead, and the signal that it was.
struct Slot {
    state: Mutex<Ahead>,
    done: Condvar,
}

impl Slot {
    fn lock(&self) -> MutexGuard<'_, Ahead> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Made by the job that asked for it ahead, unless a read took it first.
    fn make(&self, parsed: &Parsed, reading: Reading) {
        {
            let mut state = self.lock();
            if !matches!(*state, Ahead::Asked) {
                return;
            }
            *state = Ahead::Making;
        }
        let made =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tree_of(parsed, reading)));
        *self.lock() = made.map_or(Ahead::Failed, Ahead::Made);
        self.done.notify_all();
    }

    /// The tree, taken by a read: made here if no thread began it, else waited for (the thread that
    /// is making it is making it now, so the wait ends); `None` when its making failed.
    fn take(&self, parsed: &Parsed, reading: Reading) -> Option<String> {
        let mut state = self.lock();
        loop {
            match std::mem::replace(&mut *state, Ahead::Failed) {
                Ahead::Asked => {
                    drop(state);
                    return Some(tree_of(parsed, reading));
                }
                Ahead::Making => {
                    *state = Ahead::Making;
                    state = self
                        .done
                        .wait(state)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                Ahead::Made(text) => return Some(text),
                Ahead::Failed => return None,
            }
        }
    }
}

/// One reading of a document, as JSON text (`part_text`'s `fm` and `plain`).
fn tree_of(parsed: &Parsed, reading: Reading) -> String {
    crate::handoff::tree::tree_text(&parsed.doc.text, reading == Reading::FrontMatter)
}

impl Loaded {
    fn ahead(&self) -> MutexGuard<'_, HashMap<(usize, Reading), Arc<Slot>>> {
        self.ahead.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Document `i`'s tree (`parsed`): taken from what was made ahead, or made now.
    fn tree(&self, i: usize, parsed: &Parsed, reading: Reading) -> String {
        let slot = self.ahead().remove(&(i, reading));
        slot.and_then(|s| s.take(parsed, reading))
            .unwrap_or_else(|| tree_of(parsed, reading))
    }
}

/// The trees of `docs` made on the pool's threads after this request answers, for the read that
/// asks for them next: the host parses and freezes this answer meanwhile (finding 4697). A document
/// already asked for ahead is not asked again.
fn make_ahead(loaded: &Arc<Loaded>, docs: &[usize], reading: Reading) {
    let mut asked = Vec::new();
    {
        let mut ahead = loaded.ahead();
        for &i in docs {
            if i < loaded.parsed.len() && !ahead.contains_key(&(i, reading)) {
                let slot = Arc::new(Slot {
                    state: Mutex::new(Ahead::Asked),
                    done: Condvar::new(),
                });
                ahead.insert((i, reading), Arc::clone(&slot));
                asked.push((i, slot));
            }
        }
    }
    if asked.is_empty() {
        return;
    }
    // Handed on by their number (`eess_kernel::pool::spawn`): too few for two threads are not
    // made ahead, and the read that asks for each makes it then (`Slot::take`).
    let loaded = Arc::clone(loaded);
    eess_kernel::pool::spawn(asked.len(), move || {
        asked.par_iter().for_each(|(i, slot)| {
            if let Some(parsed) = loaded.parsed.get(*i) {
                slot.make(parsed, reading);
            }
        });
    });
}

/// One document of a loaded corpus, as a call outside a rule names it (`crate::calls`).
pub struct LoadedDocument<'l> {
    pub root: &'l str,
    pub rel: &'l str,
    pub frozen: bool,
    pub text: std::sync::Arc<str>,
    pub model: std::sync::Arc<crate::model::Document>,
    /// Its code and HTML blocks by line, and why its line-1 block was not read as front matter:
    /// what the field readers read of its tree (finding 5949).
    pub facts: std::sync::Arc<crate::prose::Facts>,
    pub not_read: Option<(String, usize)>,
}

impl Loaded {
    /// Document `i`: its root, path, frozen flag and text.
    /// Document `i`'s running text as a call outside a rule scans it (`findMentions(root, pattern,
    /// undefined)`: its tree, no source text), read once.
    pub fn phrasing(&self, i: usize) -> Option<Arc<crate::handoff::mentions::Phrasing>> {
        let slot = self.phrasings.get(i)?;
        let text = &self.parsed.get(i)?.doc.text;
        let (phrasing, _) = slot.get_or_init(|| {
            let read = crate::parse::with_root!(&crate::cmd::corpus::tree_once(text), |root| {
                crate::handoff::mentions::phrasing(root, "")
            });
            let weight = crate::weight::Weight::of(read.weight());
            (Arc::new(read), weight)
        });
        Some(Arc::clone(phrasing))
    }

    /// How many of its documents' running texts are read (bug 0707).
    #[cfg(test)]
    pub fn phrasings_read(&self) -> usize {
        self.phrasings.iter().filter(|p| p.get().is_some()).count()
    }

    pub fn document(&self, i: usize) -> Option<LoadedDocument<'_>> {
        let d = self.corpus.documents.get(i)?;
        let parsed = self.parsed.get(i)?;
        Some(LoadedDocument {
            root: &self.corpus.root,
            rel: &d.rel,
            frozen: d.frozen,
            text: std::sync::Arc::clone(&parsed.doc.text),
            model: std::sync::Arc::clone(&parsed.model),
            facts: std::sync::Arc::clone(&parsed.facts),
            not_read: parsed.not_read.clone(),
        })
    }

    /// The key of its content, which its `load` answered.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Whether `held` was made of this corpus: they name one index (finding 4312).
    pub fn holds(&self, held: &Held) -> bool {
        Arc::ptr_eq(&self.corpus.file_index, &held.given.corpus.file_index)
    }

    /// The corpus as the rules read it, sharing these parses and the boxes read of them.
    pub fn held(&self) -> Result<Held, String> {
        let given = Given {
            corpus: self.corpus.clone(),
            texts: self.texts.clone(),
        };
        Ok(Held::from_parsed(given, Some(self.parsed.clone()))?.sharing_boxes(&self.boxes))
    }
}

#[derive(Default)]
struct Store {
    next: u64,
    tickets: HashMap<u64, Arc<Loaded>>,
    /// How many times the host's caches were cleared ([`forget`]).
    generation: u64,
}

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(Mutex::default);

impl Store {
    /// What the store holds: its tickets, the corpora they name, their documents, and the texts
    /// those hold (each text once, however many corpora share it), for a host's measurement.
    fn held(&self) -> Value {
        let mut corpora: Vec<&Arc<Loaded>> = Vec::new();
        for l in self.tickets.values() {
            if !corpora.iter().any(|c| Arc::ptr_eq(c, l)) {
                corpora.push(l);
            }
        }
        let mut texts = std::collections::HashSet::new();
        let mut bytes = 0;
        for p in corpora.iter().flat_map(|l| &l.parsed) {
            if texts.insert(Arc::as_ptr(&p.doc.text).cast::<u8>()) {
                bytes += p.doc.text.len();
            }
        }
        json!({
            "tickets": self.tickets.len(),
            "corpora": corpora.len(),
            "documents": corpora.iter().map(|l| l.parsed.len()).sum::<usize>(),
            "texts": texts.len(),
            "textBytes": bytes,
            "weight": crate::weight::held(),
        })
    }
}

/// The store. A panic is caught inside a request, never while the store is held; were it poisoned,
/// what it holds is still whole (each change is one insert or remove).
fn store() -> MutexGuard<'static, Store> {
    STORE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The corpus a ticket names, while its host holds it.
pub fn loaded(ticket: u64) -> Option<Arc<Loaded>> {
    store().tickets.get(&ticket).cloned()
}

fn strings(v: &Value) -> Result<Vec<String>, String> {
    match v {
        Value::Null => Ok(Vec::new()),
        Value::Array(a) => a
            .iter()
            .map(|x| {
                x.as_str()
                    .map(str::to_string)
                    .ok_or("a list holds a value that is not text".to_string())
            })
            .collect(),
        _ => Err("a list that is not an array".into()),
    }
}

/// `load`: the documents read and parsed (a parse the link keeps, or a corpus loaded before holds,
/// is shared, not made again; one made now is kept by the link too), held under a new ticket.
pub fn load(request: &Value, run: &eess_kernel::Invocation, kept: &mut KeptParses) -> Value {
    match load_or_why(request, run, kept) {
        Ok(answer) | Err(answer) => answer,
    }
}

/// The caller's corpus options (`options`): `roots`, `frozen`, `ignore`, `expectEmptyRoots` and
/// `expectEmptyFrozen`, each a list of text or absent.
fn request_options(v: &Value, words: Words) -> Result<corpus_load::Options, String> {
    let list = |k: &str| -> Result<Option<Vec<String>>, String> {
        match &v[k] {
            Value::Null => Ok(None),
            Value::Array(_) => strings(&v[k])
                .map(Some)
                .map_err(|_| format!("the option `{k}` holds a value that is not text")),
            _ => Err(format!("the option `{k}` is not a list")),
        }
    };
    if !matches!(v, Value::Object(_)) {
        return Err("a corpus with no options".into());
    }
    Ok(corpus_load::Options {
        roots: list("roots")?,
        frozen: list("frozen")?,
        ignore: list("ignore")?.unwrap_or_default(),
        expect_empty_roots: list("expectEmptyRoots")?.unwrap_or_default(),
        expect_empty_frozen: list("expectEmptyFrozen")?.unwrap_or_default(),
        words,
    })
}

/// eess-md's refusal of a corpus, answered for the host to throw as its `ArchConfigError` of
/// `subject` (`corpus` for what `assembleCorpus` refuses, `corpusFromText` for a text corpus's
/// root and keys); a glob this reader cannot compile, declined by its reason.
fn refusal(why: corpus_load::Refused, subject: &str) -> Value {
    match why {
        corpus_load::Refused::Config(message) => {
            json!({ "ok": false, "refused": message, "subject": subject })
        }
        corpus_load::Refused::Unreadable(reason) => json!({ "ok": false, "reason": reason }),
    }
}

/// A `corpusFromText` request's texts by path; `None` for a corpus on disk.
fn request_texts(request: &Value) -> Result<Option<HashMap<String, String>>, String> {
    match &request["texts"] {
        Value::Null => Ok(None),
        Value::Object(m) => m
            .iter()
            .map(|(k, v)| {
                v.as_str()
                    .map(|t| (k.clone(), t.to_string()))
                    .ok_or("a text corpus file whose text is not text".to_string())
            })
            .collect::<Result<HashMap<_, _>, _>>()
            .map(Some),
        _ => Err("texts that are not an object".into()),
    }
}

/// The parses a link keeps of the texts its requests read, by the text's hash (bug 0701): each is
/// read, or kept where none of its text is kept yet; none is replaced, and none removed but by
/// [`KeptParses::trim`]. The kernel's [`BoundedMap`] holds that by its type (bug 0718), and its
/// trim skips the walk that would remove nothing.
pub struct KeptParses(BoundedMap<Parsed>);

impl Default for KeptParses {
    fn default() -> Self {
        KeptParses(BoundedMap::new(|p| p.doc.text.len()))
    }
}

impl KeptParses {
    pub fn new() -> KeptParses {
        KeptParses::default()
    }

    /// The parse kept of the text whose hash is `hash`.
    pub fn get(&self, hash: &str) -> Option<&Parsed> {
        self.0.get(hash)
    }

    /// The parse kept of the text whose hash is `hash`, `parse` kept first where none is: a kept
    /// parse is never replaced.
    pub fn keep(&mut self, hash: String, parse: impl FnOnce() -> Parsed) -> &Parsed {
        self.0.keep(hash, parse)
    }

    /// How many parses are kept.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The kept parses trimmed to `bytes` of text, the earliest-read going first, as
    /// [`BoundedMap::trim`] trims: the one way a kept parse leaves. Answers how many it removed.
    pub fn trim(&mut self, bytes: usize) -> usize {
        self.0.trim(bytes)
    }

    /// How many times [`KeptParses::trim`] has walked the kept parses (bug 0699).
    pub fn walks(&self) -> usize {
        self.0.walks()
    }
}

/// Each document's parse: one the link keeps, or a loaded corpus holds (by the text's hash);
/// else made now, and kept.
fn parses(read: &[(String, String)], kept: &mut KeptParses) -> Vec<Parsed> {
    let found: Vec<Option<Parsed>> = {
        let store = store();
        let mut held: HashMap<&str, &Parsed> = HashMap::new();
        for l in store
            .tickets
            .values()
            .filter(|l| l.generation == store.generation)
        {
            for (h, p) in l.hashes.iter().zip(&l.parsed) {
                held.entry(h.as_str()).or_insert(p);
            }
        }
        read.iter()
            .map(|(_, hash)| {
                kept.get(hash)
                    .or_else(|| held.get(hash.as_str()).copied())
                    .cloned()
            })
            .collect()
    };
    let pairs: Vec<_> = found.into_iter().zip(read).collect();
    let parsed: Vec<Parsed> = eess_kernel::pool::map_owned(pairs, |(p, (text, _))| {
        p.unwrap_or_else(|| Parsed::of(text))
    });
    for ((_, hash), p) in read.iter().zip(&parsed) {
        kept.keep(hash.clone(), || p.clone());
    }
    parsed
}

/// The folders a walk does not enter: the engine's own (`true`), or those a host names. A walk that
/// says neither is refused: what it entered too much would be linked to, and pass.
fn not_entered(walk: &Value) -> Result<Vec<String>, String> {
    if walk.as_bool() == Some(true) {
        return Ok(corpus_load::BUILTIN_IGNORE.map(str::to_string).to_vec());
    }
    match &walk["ignoreDirs"] {
        Value::Array(_) => strings(&walk["ignoreDirs"]),
        _ => Err("a `walk` that is neither true nor names its `ignoreDirs`".into()),
    }
}

/// What a corpus is made of: a text corpus's root, index and roots decided here (its refusals
/// `corpusFromText`'s); a disk corpus's, its walk (made here when the request asks, `walk`, else the
/// host's, `fileIndex`) and the caller's roots.
fn made_of(
    request: &Value,
    run: &eess_kernel::Invocation,
    texts: Option<&HashMap<String, String>>,
    options: &corpus_load::Options,
) -> Result<(String, Vec<String>, Vec<String>), Value> {
    let refuse = |reason: &str| json!({ "ok": false, "reason": reason });
    if let Some(map) = texts {
        let files: Vec<(String, String)> =
            map.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let plan = corpus_load::text_plan(&files, request["root"].as_str(), options)
            .map_err(|why| refusal(why, "corpusFromText"))?;
        return Ok((plan.root, plan.paths, plan.roots));
    }
    let root = request["root"]
        .as_str()
        .ok_or_else(|| refuse("a corpus with no root"))?;
    // An empty `cwd` names no folder: refused by name, never walked (finding 5993).
    if let Some(why) = eess_kernel::file_walk::empty_folder_refusal("corpus()'s cwd", root) {
        return Err(refuse(&why));
    }
    // `corpus()`'s walk (finding 5956, E8): every file under the root, the folders `ignoreDirs`
    // names never entered, as core's `walkFiles(root, root, ignoreDirs)` walked it in the host.
    let index = if let Some(walk) = request.get("walk").filter(|w| !w.is_null()) {
        let ignore_dirs = not_entered(walk).map_err(|why| refuse(&why))?;
        let ignored = |name: &str| ignore_dirs.iter().any(|d| d == name);
        eess_kernel::file_walk::walk_files(&run.cwd, root, root, &ignored)
    } else {
        // An index nobody walked is no index: every link of the corpus would be judged against it.
        let index = request
            .get("fileIndex")
            .filter(|i| i.is_array())
            .ok_or_else(|| {
                refuse("a corpus on disk with neither a `walk` nor the `fileIndex` of a walk made")
            })?;
        strings(index).map_err(|why| refuse(&why))?
    };
    let roots = options
        .roots
        .clone()
        .ok_or_else(|| refuse("a corpus on disk with no roots"))?;
    Ok((root.to_string(), index, roots))
}

/// The caller's frozen globs, judged over the documents read (bug 0499), as `assembleCorpus`
/// judges them; the length read (`chars`) is answered with the refusal, as eess-md reserved it first.
fn frozen_refused(
    options: &corpus_load::Options,
    listed: &[(String, bool)],
    chars: usize,
) -> Result<(), Value> {
    let paths: Vec<&str> = listed.iter().map(|(rel, _)| rel.as_str()).collect();
    match corpus_load::frozen_refusal(
        options.frozen.as_deref(),
        &options.expect_empty_frozen,
        &paths,
        &options.words,
    ) {
        Ok(None) => Ok(()),
        Ok(Some(message)) => {
            Err(json!({ "ok": false, "refused": message, "subject": "corpus", "chars": chars }))
        }
        Err(why) => Err(refusal(why, "corpus")),
    }
}

fn load_or_why(
    request: &Value,
    run: &eess_kernel::Invocation,
    kept: &mut KeptParses,
) -> Result<Value, Value> {
    let refuse = |reason: String| json!({ "ok": false, "reason": reason });
    let texts = request_texts(request).map_err(refuse)?;
    // What is refused of the options is said in the words of the host that wrote them.
    let words = Words::of_host(request.get("host")).map_err(refuse)?;
    let options = request_options(&request["options"], words).map_err(refuse)?;
    let walked = texts.is_none() && request.get("walk").is_some_and(|w| !w.is_null());
    let (root, file_index, roots) = made_of(request, run, texts.as_ref(), &options)?;
    let ignore = options.ignore.clone();
    let listed =
        corpus_load::select(&file_index, &roots, &options).map_err(|why| refusal(why, "corpus"))?;

    // Read and hash every document, on the threads of the pool their number asks for.
    let at = run.path(&root);
    let read: Vec<Option<(String, String)>> = eess_kernel::pool::map(&listed, |(rel, _)| {
        let text = match &texts {
            Some(map) => map.get(rel).cloned(),
            None => crate::read_text(&at, rel),
        }?;
        let hash = crate::cmd::documents::text_hash(&text);
        Some((text, hash))
    });
    if let Some(i) = read.iter().position(Option::is_none) {
        return Err(json!({ "ok": false, "unreadable": listed[i].0 }));
    }
    let read: Vec<(String, String)> = read.into_iter().flatten().collect();

    let chars: usize = read
        .iter()
        .map(|(text, _)| text.chars().map(char::len_utf16).sum::<usize>())
        .sum();
    frozen_refused(&options, &listed, chars)?;
    let parsed = parses(&read, kept);
    let hashes: Vec<String> = read.into_iter().map(|(_, hash)| hash).collect();
    let key = content_key(
        &root,
        &listed,
        &hashes,
        &file_index,
        &roots,
        &ignore,
        &texts,
    );
    let text_corpus = texts.is_some();
    let texts = texts.map(|files| shared_texts(files, &listed, &parsed));
    let index: Arc<[String]> = file_index.into();
    let chosen: Vec<Value> = listed.iter().map(|(rel, f)| json!([rel, f])).collect();
    let documents = listed
        .into_iter()
        .map(|(rel, frozen)| Document {
            rel,
            frozen,
            text: String::new(),
        })
        .collect();
    let phrasings = parsed.iter().map(|_| std::sync::OnceLock::new()).collect();
    let made = Loaded {
        corpus: Corpus {
            root: root.clone(),
            documents,
            file_index: Arc::clone(&index),
            roots,
            ignore,
        },
        texts,
        parsed,
        hashes,
        key: key.clone(),
        boxes: crate::judge::Boxes::default(),
        ahead: Mutex::default(),
        generation: 0,
        phrasings,
    };
    let mut store = store();
    let generation = store.generation;
    // A corpus of the same content is held once, however many tickets name it.
    let one = store
        .tickets
        .values()
        .find(|l| l.key == key && l.generation == generation)
        .cloned()
        .unwrap_or_else(|| Arc::new(Loaded { generation, ..made }));
    let ticket = store.next;
    store.next += 1;
    store.tickets.insert(ticket, Arc::clone(&one));
    let held = store.held();
    drop(store);
    let hashes = &one.hashes;
    let mut answer = json!({ "ok": true, "ticket": ticket, "key": key, "hashes": hashes, "chars": chars,
        "held": held, "root": root, "documents": chosen });
    if (text_corpus || walked)
        && let Value::Object(m) = &mut answer
    {
        m.insert("fileIndex".into(), json!(&*index));
    }
    Ok(answer)
}

/// A text corpus's files, each document's text the one its parse holds: a corpus loaded again with
/// one file changed held a copy of every text (finding 5180).
fn shared_texts(
    mut files: HashMap<String, String>,
    listed: &[(String, bool)],
    parsed: &[Parsed],
) -> crate::judge::FileTexts {
    let mut texts: HashMap<String, Arc<str>> = HashMap::with_capacity(files.len());
    for ((rel, _), p) in listed.iter().zip(parsed) {
        if let Some(text) = files.remove(rel) {
            let held = if *p.doc.text == *text {
                Arc::clone(&p.doc.text)
            } else {
                text.into()
            };
            texts.insert(rel.clone(), held);
        }
    }
    texts.extend(files.into_iter().map(|(rel, text)| (rel, text.into())));
    Arc::new(texts)
}

/// A text corpus's texts as its key holds them: each path with its text's hash, by path; `null` for
/// a corpus on disk.
fn text_hashes(texts: &Option<HashMap<String, String>>) -> Value {
    match texts {
        None => Value::Null,
        Some(map) => {
            let mut all: Vec<(&String, String)> = map
                .iter()
                .map(|(k, v)| (k, crate::cmd::documents::text_hash(v)))
                .collect();
            all.sort();
            json!(all)
        }
    }
}

/// The content a corpus is: its root, its documents with their frozen flags and texts (by hash), its
/// index, its globs, and a text corpus's other texts. A SHA-256, in hex.
fn content_key(
    root: &str,
    listed: &[(String, bool)],
    hashes: &[String],
    file_index: &[String],
    roots: &[String],
    ignore: &[String],
    texts: &Option<HashMap<String, String>>,
) -> String {
    let documents: Vec<Value> = listed
        .iter()
        .zip(hashes)
        .map(|((rel, frozen), hash)| json!([rel, frozen, hash]))
        .collect();
    let texts = text_hashes(texts);
    // Written into the hash as it is serialised: the same bytes as the text of
    // `json!([root, documents, file_index, roots, ignore, texts])`, without a copy of every path of
    // the index and then a text of them all (bug 1107: a quarter of a second and some 100 MB for a
    // million files).
    let content = (root, &documents, file_index, roots, ignore, &texts);
    let mut hash = Sha256::new();
    let digest = match serde_json::to_writer(&mut hash, &content) {
        Ok(()) => hash.finalize(),
        // Nothing here fails to serialise and a hash refuses no bytes; were it ever to, the text.
        Err(_) => Sha256::digest(json!(content).to_string().as_bytes()),
    };
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// `read`: one part of one document of a loaded corpus (`doc`), or of several (`docs`, read on every
/// thread of the pool, answered as a list in their order).
/// `{"op":"prose","text","want"}`: what eess-md reads of the code blocks of a text the host holds
/// no tree of (finding 4815), as `{"ok":true,"value"}`: `proseText(text, want)` for `"code-blocks"`
/// or `"closed-fences"`, `unclosedFences(text)` for `"unclosed-fences"`. Read from the parse this
/// link keeps, or a loaded corpus holds, of the same text, else parsed now and kept, as eess-md's
/// memo keeps it: `check:corpus`'s proposal rulings ask both of its corpora's documents (and of a
/// few texts made from them), which eess-md answers from its memo and the native build parsed a
/// second time, in the host's tree.
pub fn prose(request: &Value, kept: &mut KeptParses) -> Value {
    let Some(text) = request["text"].as_str() else {
        return json!({ "ok": false, "reason": "a prose request with no text" });
    };
    let want = request["want"].as_str().unwrap_or_default();
    if !matches!(want, "code-blocks" | "closed-fences" | "unclosed-fences") {
        return json!({ "ok": false, "reason": format!("a prose request that wants `{want}`") });
    }
    let parsed = match held_parse(text, kept) {
        Some(p) => p,
        None => kept
            .keep(crate::cmd::documents::text_hash(text), || Parsed::of(text))
            .clone(),
    };
    let mut answer = json!({ "ok": true });
    answer["value"] = prose_value(text, &parsed, want);
    answer
}

/// What eess-md reads of the code blocks of `text` (`parsed`, its parse): `unclosedFences` for
/// `"unclosed-fences"`, else `proseText(text, want)` for `"code-blocks"` or `"closed-fences"`.
pub(crate) fn prose_value(text: &str, parsed: &Parsed, want: &str) -> Value {
    if want == "unclosed-fences" {
        let first: Vec<usize> = parsed
            .facts
            .blocks
            .iter()
            .filter(|(_, _, shape)| *shape == crate::prose::Shape::Unclosed)
            .map(|(first, _, _)| *first)
            .collect();
        return json!(first);
    }
    let blank = crate::prose::blanked(
        text.split('\n').count(),
        &parsed.facts,
        want == "code-blocks",
    );
    let lines: Vec<&str> = text
        .split('\n')
        .zip(blank)
        .map(|(line, blank)| if blank { "" } else { line })
        .collect();
    json!(lines.join("\n"))
}

/// The parse of `text` this link keeps, or a loaded corpus holds, if any.
fn held_parse(text: &str, kept: &KeptParses) -> Option<Parsed> {
    let hash = crate::cmd::documents::text_hash(text);
    kept.get(&hash)
        .cloned()
        .or_else(|| {
            let store = store();
            store
                .tickets
                .values()
                .filter(|l| l.generation == store.generation)
                .find_map(|l| {
                    l.hashes
                        .iter()
                        .position(|h| *h == hash)
                        .and_then(|i| l.parsed.get(i).cloned())
                })
        })
        .filter(|p| &*p.doc.text == text)
}

pub fn read(request: &Value) -> Value {
    serde_json::from_str(&read_text_as(request, false)).unwrap_or(Value::Null)
}

/// [`read`]'s answer as the JSON text a link writes. Each part is written as it is read, one at a
/// time on each thread, never held as a list of values (finding 4312: those were the largest of the
/// freed allocations the allocator kept); a tree is written from the parser's own tree, with no
/// JSON value at all (finding 4543).
pub fn read_text(request: &Value) -> String {
    read_text_as(request, request["framed"] == Value::Bool(true))
}

/// The texts of `parsed`, framed (finding 4710): `{"ok":true,"lengths":[…]}`, a line break, then
/// each text as it is, its length counted in UTF-16 units.
fn framed_texts(parsed: &[&Parsed]) -> String {
    let lengths: Vec<String> = parsed
        .iter()
        .map(|p| {
            let text: &str = &p.doc.text;
            let units = if text.is_ascii() {
                text.len()
            } else {
                text.chars().map(char::len_utf16).sum()
            };
            units.to_string()
        })
        .collect();
    let head = format!("{{\"ok\":true,\"lengths\":[{}]}}\n", lengths.join(","));
    let size = parsed.iter().map(|p| p.doc.text.len()).sum::<usize>();
    let mut out = String::with_capacity(head.len() + size + 1);
    out.push_str(&head);
    for p in parsed {
        out.push_str(&p.doc.text);
    }
    out
}

/// [`read_text`], its texts framed or not.
fn read_text_as(request: &Value, framed: bool) -> String {
    if let Some(text) = request["text"].as_str() {
        return match request["part"].as_str() {
            Some(part @ ("fm" | "plain")) => format!(
                "{{\"ok\":true,\"value\":{}}}",
                crate::handoff::tree::tree_text(text, part == "fm")
            ),
            // The reading eess-md's `parseMarkdown` picks (finding 5209): front matter, or the whole
            // text as Markdown where its line-1 block is not front matter.
            Some("root") => format!(
                "{{\"ok\":true,\"value\":{}}}",
                crate::handoff::tree::tree_text(
                    text,
                    crate::cmd::corpus::parse_once(text).2.is_none()
                )
            ),
            _ => refuse("a reading of a text this engine does not make"),
        };
    }
    let Some(ticket) = request["ticket"].as_u64() else {
        return refuse("a read with no ticket");
    };
    let Some(loaded) = loaded(ticket) else {
        return refuse("a corpus the engine no longer holds");
    };
    let Some(part) = request["part"]
        .as_str()
        .filter(|p| matches!(*p, "text" | "model" | "fm" | "plain" | "root"))
    else {
        return refuse("a part of a document this engine does not read");
    };
    // `{"ok":true,"value":…}`, as `json!` writes it.
    let answer = |value: &str| {
        let mut out = String::with_capacity(value.len() + 20);
        out.push_str("{\"ok\":true,\"value\":");
        out.push_str(value);
        out.push('}');
        out
    };
    if let Some(docs) = request["docs"].as_array() {
        return read_many(request, &loaded, docs, part, framed);
    }
    let Some((i, parsed)) =
        position(&request["doc"]).and_then(|i| Some((i, loaded.parsed.get(i)?)))
    else {
        return refuse("a document the corpus does not hold");
    };
    if framed && part == "text" {
        return framed_texts(&[parsed]);
    }
    match Reading::of(part) {
        Some(reading) => answer(&loaded.tree(i, parsed, reading)),
        None if part == "root" => answer(&loaded.tree(i, parsed, Reading::picked(parsed))),
        None => answer(&part_text(parsed, part)),
    }
}

/// `{"ok":true,"value":[…]}` written once, at its length, each part's text dropped once it is
/// copied in: a batch's trees are several times its documents' text, and the list joined, then
/// wrapped, then wrapped again made three more copies of all of them at once.
/// [`read_text`] of several documents (`docs`), read on every thread of the pool, answered as a
/// list in their order.
fn read_many(
    request: &Value,
    loaded: &Arc<Loaded>,
    docs: &[Value],
    part: &str,
    framed: bool,
) -> String {
    let Some(parsed) = docs
        .iter()
        .map(|v| position(v).and_then(|i| Some((i, loaded.parsed.get(i)?))))
        .collect::<Option<Vec<(usize, &Parsed)>>>()
    else {
        return refuse("a document the corpus does not hold");
    };
    if framed && part == "text" {
        let texts: Vec<&Parsed> = parsed.iter().map(|&(_, p)| p).collect();
        return framed_texts(&texts);
    }
    let values: Vec<String> = match Reading::of(part) {
        Some(reading) => {
            let values = eess_kernel::pool::map(&parsed, |&(i, p)| loaded.tree(i, p, reading));
            make_ahead(loaded, &ahead_of(request), reading);
            values
        }
        None if part == "root" => {
            let values =
                eess_kernel::pool::map(&parsed, |&(i, p)| loaded.tree(i, p, Reading::picked(p)));
            let ahead = ahead_of(request);
            for reading in [Reading::FrontMatter, Reading::Plain] {
                let these: Vec<usize> = ahead
                    .iter()
                    .copied()
                    .filter(|&i| {
                        loaded
                            .parsed
                            .get(i)
                            .is_some_and(|p| Reading::picked(p) == reading)
                    })
                    .collect();
                make_ahead(loaded, &these, reading);
            }
            values
        }
        None => eess_kernel::pool::map(&parsed, |&(_, p)| part_text(p, part)),
    };
    list_answer(values)
}

/// A request's `ahead`: the documents to read ahead, of those it names.
fn ahead_of(request: &Value) -> Vec<usize> {
    request["ahead"]
        .as_array()
        .map(|a| a.iter().filter_map(position).collect())
        .unwrap_or_default()
}

/// A document's position, as a request names it.
fn position(v: &Value) -> Option<usize> {
    v.as_u64().and_then(|i| usize::try_from(i).ok())
}

/// A refusal, as the JSON text a link writes.
fn refuse(reason: &str) -> String {
    json!({ "ok": false, "reason": reason }).to_string()
}

fn list_answer(parts: Vec<String>) -> String {
    let len: usize = parts.iter().map(|p| p.len() + 1).sum();
    let mut out = String::with_capacity(len + 24);
    out.push_str("{\"ok\":true,\"value\":[");
    for (i, part) in parts.into_iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&part);
    }
    out.push_str("]}");
    out
}

/// One part of a document as JSON text: its text, its model, or one of its two readings, a tree
/// written from the parser's own tree without a JSON value (finding 4543).
fn part_text(parsed: &Parsed, part: &str) -> String {
    let text: &str = &parsed.doc.text;
    match part {
        "text" => json!(text).to_string(),
        "model" => parsed.model.document_json().to_string(),
        "fm" => crate::handoff::tree::tree_text(text, true),
        _ => crate::handoff::tree::tree_text(text, false),
    }
}

/// The host's caches were cleared (eess's `clearRegisteredCaches`, through a handle's `clear()`):
/// as eess-md's parse memo forgets every text then, a corpus loaded from now on shares no parse with
/// one loaded before, though each corpus a host still holds keeps its own (`corpus/in-process-memo-warm`:
/// a corpus the host dropped is released only when its collector gets to it, so its parses would
/// otherwise make the next cold run warm).
pub fn forget() {
    store().generation += 1;
}

/// `release`: the ticket given back; the corpus goes when no ticket names it.
pub fn release(request: &Value) -> Value {
    if let Some(ticket) = request["ticket"].as_u64() {
        let gone = store().tickets.remove(&ticket);
        // Dropped outside the store's lock: a large corpus takes a while to free.
        drop(gone);
    }
    json!({ "ok": true })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bug 1107: a corpus's key is the SHA-256 of the text of
    /// `[root, documents, fileIndex, roots, ignore, texts]`, as it was when that text was made of a
    /// copy of the index: the same key for the same content, whatever its paths hold. Each expected
    /// key was computed once, 2026-12-28, by the formula as it stood before the change,
    /// `Sha256::digest(json!([root, documents, file_index, roots, ignore, texts]).to_string())` with
    /// `texts` the sorted `[path, text_hash(text)]` pairs of a text corpus or `null`, and written
    /// down: the test shares no code with what it checks.
    #[test]
    fn a_corpus_key_is_the_hash_of_the_same_text_as_before() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
        let listed = vec![
            ("docs/a.md".to_string(), false),
            ("docs/\"q\"\\ é\u{1}\u{2028}\u{7f}/b.md".to_string(), true),
        ];
        let hashes = s(&["h1", "h2"]);
        let index = s(&[
            "docs/a.md",
            "docs/\"q\"\\ é\u{1}\u{2028}\u{7f}/b.md",
            "x/\u{fffd}.txt",
            "€/🙂",
        ]);
        let (roots, ignore) = (s(&["docs/**", "!x/**"]), s(&["**/\"drafts\"/**"]));
        // Six texts, so that a key made of them in the map's order is not the sorted one.
        let text_corpus: HashMap<String, String> = [
            ("docs/a.md", "# A\n"),
            ("z.txt", "\t\""),
            ("b/c.md", "# C\n"),
            ("a.txt", ""),
            ("m/é.md", "é"),
            ("y/z.md", "# Z"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        // A corpus on disk.
        assert_eq!(
            content_key(
                "/r\\o\"ot",
                &listed,
                &hashes,
                &index,
                &roots,
                &ignore,
                &None
            ),
            "e0c0012bef2edb1aa7a9b78f74d2d7bf17b49a8897b6285b27dfaf5891abfb20"
        );
        // A text corpus.
        assert_eq!(
            content_key(
                "",
                &listed,
                &hashes,
                &index,
                &roots,
                &ignore,
                &Some(text_corpus)
            ),
            "2017cf8b7ac28af716609057c6f3a8ef5c6e9db372131e2082de0b8494bac632"
        );
        // The empty corpus.
        assert_eq!(
            content_key("/r", &[], &[], &[], &[], &[], &None),
            "ff21ad09b4f2d6c7dd2bff20a12864993d78f2f3414e004be25aba4aac31fc99"
        );
    }

    /// A folder of the disk with a document, and one a build wrote.
    fn folder_with_built_files() -> String {
        let root = std::env::temp_dir().join(format!("eess-md-walk-{}", std::process::id()));
        for (file, text) in [("docs/a.md", "# A\n"), ("dist/b.md", "# B\n")] {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        root.to_string_lossy().into_owned()
    }

    /// Bug 0701: a kept parse is never replaced; keeping a text already kept hands back the parse
    /// kept first and makes none, so the kept parses only grow between trims.
    #[test]
    fn a_kept_parse_is_never_replaced() {
        let mut kept = KeptParses::new();
        let first = kept.keep("h".into(), || Parsed::of("# First\n")).clone();
        let again = kept.keep("h".into(), || panic!("a kept text parsed again"));
        assert_eq!(again.doc.text, first.doc.text);
        assert_eq!(kept.len(), 1);
        kept.keep("g".into(), || Parsed::of("# Second\n"));
        assert_eq!(kept.len(), 2);
    }

    /// A text that is no corpus document is read as one is: its two readings, by the text.
    #[test]
    fn a_bare_text_is_read_by_its_text() {
        let text = "---\ntitle: a\n---\n\n# Doc\n";
        let fm = read(&json!({ "op": "read", "text": text, "part": "fm" }));
        assert_eq!(fm["ok"], true, "{fm}");
        assert_eq!(fm["value"]["children"][0]["type"], "yaml", "{fm}");
        let plain = read(&json!({ "op": "read", "text": text, "part": "plain" }));
        assert_eq!(
            plain["value"]["children"][0]["type"], "thematicBreak",
            "{plain}"
        );
        let model = read(&json!({ "op": "read", "text": text, "part": "model" }));
        assert_eq!(model["ok"], false, "{model}");
    }

    fn invocation() -> eess_kernel::Invocation {
        eess_kernel::Invocation::default()
    }

    /// `corpusFromText(texts)` as the host asks it: its root named by its content, every `.md` key a
    /// root.
    fn text_corpus(texts: Value) -> Value {
        json!({ "op": "load", "root": null, "options": {}, "texts": texts })
    }

    /// A loaded corpus answers each part of each document as `documents` sends it, shares one held
    /// corpus between tickets of one content, and is gone once its last ticket is given back.
    #[test]
    fn a_loaded_corpus_is_read_by_ticket_and_released() {
        let mut kept = KeptParses::new();
        let a = "# A\n\n| x |\n| - |\n| 1 |\n\n```ts\nlet a\n```\n";
        let b = "---\ntitle: b\n---\n# B\n";
        let request = text_corpus(json!({ "a.md": a, "b.md": b, "c.ts": "x" }));
        let one = load(&request, &invocation(), &mut kept);
        assert_eq!(one["ok"], true, "{one}");
        let two = load(&request, &invocation(), &mut kept);
        assert_eq!(one["key"], two["key"]);
        let (t1, t2) = (
            one["ticket"].as_u64().expect("ticket"),
            two["ticket"].as_u64().expect("ticket"),
        );
        assert_ne!(t1, t2);
        let (l1, l2) = (loaded(t1).expect("held"), loaded(t2).expect("held"));
        assert!(Arc::ptr_eq(&l1, &l2), "one content, one held corpus");
        assert_eq!(one["chars"], a.len() + b.len());
        let part = |doc: usize, part: &str| {
            read(&json!({ "op": "read", "ticket": t1, "doc": doc, "part": part }))
        };
        assert_eq!(part(0, "text")["value"], a);
        let model = part(0, "model");
        assert_eq!(model["value"], Parsed::of(a).model.document_json());
        assert_eq!(model["value"]["tables"][0]["rows"], json!([["1"]]));
        assert_eq!(model["value"]["codeBlocks"][0]["lang"], "ts");
        // A YAML block: the model and the tree of the reading eess-md picks, the engine's (finding
        // 5209: the host picks nothing).
        assert_eq!(
            part(1, "model")["value"],
            Parsed::of(b).model.document_json()
        );
        assert_eq!(
            part(1, "root")["value"],
            crate::cmd::documents::raw(b, Parsed::of(b).not_read.is_none())
        );
        // A line-1 block that holds a task box is no front matter: the whole text read as Markdown.
        let boxed = "---\n- [ ] x\n---\n# B\n";
        assert_eq!(
            read(&json!({ "op": "read", "text": boxed, "part": "root" }))["value"],
            crate::cmd::documents::raw(boxed, false)
        );
        assert_ne!(
            crate::cmd::documents::raw(boxed, false),
            crate::cmd::documents::raw(boxed, true)
        );
        assert_eq!(part(1, "fm")["value"], crate::cmd::documents::raw(b, true));
        assert_eq!(
            part(1, "plain")["value"],
            crate::cmd::documents::raw(b, false)
        );
        assert_eq!(part(2, "text")["ok"], false, "no third document");
        let both = read(&json!({ "op": "read", "ticket": t1, "docs": [1, 0], "part": "fm" }));
        assert_eq!(
            both["value"],
            json!([
                crate::cmd::documents::raw(b, true),
                crate::cmd::documents::raw(a, true)
            ])
        );
        let past = read(&json!({ "op": "read", "ticket": t1, "docs": [0, 2], "part": "fm" }));
        assert_eq!(
            past["ok"], false,
            "one document it does not hold refuses the list"
        );
        assert_eq!(part(0, "tree")["ok"], false, "no such part");
        // The corpus a held one is made from judges as a corpus handed over with its texts.
        let held = l1.held().expect("held");
        assert_eq!(held.md.docs.len(), 2);
        assert!(Arc::ptr_eq(&held.md.docs[0].text, &l1.parsed[0].doc.text));
        drop((l1, l2));
        release(&json!({ "op": "release", "ticket": t1 }));
        assert!(loaded(t1).is_none());
        assert_eq!(
            read(&json!({ "op": "read", "ticket": t2, "doc": 0, "part": "text" }))["value"],
            a
        );
        release(&json!({ "op": "release", "ticket": t2 }));
        assert_eq!(
            read(&json!({ "op": "read", "ticket": t2, "doc": 0, "part": "text" }))["ok"],
            false
        );
    }

    /// A framed `text` read answers the texts as they are after a head of their lengths in UTF-16
    /// units, so each is a slice of the answer (finding 4710); unframed, and through `read`, it is
    /// the JSON answer it always was; another part is answered as before either way.
    #[test]
    fn a_framed_text_read_answers_the_texts_by_their_lengths() {
        let mut kept = KeptParses::new();
        let texts = ["# A \"quoted\"\n\\ back\n", "# B ünï 😀\r\n\u{0}x\n", ""];
        let names = ["a.md", "b.md", "c.md"];
        let corpus: serde_json::Map<String, Value> = names
            .iter()
            .zip(texts)
            .map(|(n, t)| ((*n).to_string(), json!(t)))
            .collect();
        let answer = load(
            &text_corpus(Value::Object(corpus)),
            &invocation(),
            &mut kept,
        );
        let ticket = answer["ticket"].as_u64().expect("ticket");
        let l = loaded(ticket).expect("held");
        let order: Vec<usize> = names
            .iter()
            .map(|n| {
                l.corpus
                    .documents
                    .iter()
                    .position(|d| d.rel == **n)
                    .expect("listed")
            })
            .collect();
        drop(l);
        let framed = read_text(
            &json!({ "op": "read", "ticket": ticket, "docs": order, "part": "text", "framed": true }),
        );
        let (head, rest) = framed.split_once('\n').expect("a head");
        let head: Value = serde_json::from_str(head).expect("JSON");
        assert_eq!(head["ok"], true);
        let lengths: Vec<usize> = head["lengths"]
            .as_array()
            .expect("lengths")
            .iter()
            .map(|n| n.as_u64().expect("a length") as usize)
            .collect();
        let units: Vec<u16> = rest.encode_utf16().collect();
        let mut at = 0;
        for (n, text) in lengths.iter().zip(texts) {
            assert_eq!(String::from_utf16_lossy(&units[at..at + n]), text);
            at += n;
        }
        assert_eq!(at, units.len());
        let one = read_text(
            &json!({ "op": "read", "ticket": ticket, "doc": order[1], "part": "text", "framed": true }),
        );
        assert_eq!(
            one,
            format!(
                "{{\"ok\":true,\"lengths\":[{}]}}\n{}",
                texts[1].encode_utf16().count(),
                texts[1]
            )
        );
        // Unframed, and through `read`, the JSON answer it always was.
        let plain =
            read_text(&json!({ "op": "read", "ticket": ticket, "doc": order[1], "part": "text" }));
        assert_eq!(plain, json!({ "ok": true, "value": texts[1] }).to_string());
        let read_framed = read(
            &json!({ "op": "read", "ticket": ticket, "doc": order[1], "part": "text", "framed": true }),
        );
        assert_eq!(read_framed["value"], texts[1]);
        let model = read_text(
            &json!({ "op": "read", "ticket": ticket, "doc": order[0], "part": "model", "framed": true }),
        );
        assert!(model.starts_with("{\"ok\":true,\"value\":{"), "{model}");
        release(&json!({ "ticket": ticket }));
    }

    /// Trees asked for ahead are the trees a read makes, taken once by the read that asks for them,
    /// whether made by the pool first or by the read (finding 4697).
    #[test]
    fn trees_made_ahead_are_the_trees_read() {
        let mut kept = KeptParses::new();
        let texts = [
            "---\ntitle: a\n---\n# A\n\n- [ ] x\n",
            "# B\n\nsee [a](a.md)\n",
            "---\nnot: [yaml\n---\n# C\n",
            "\u{feff}# D\n\n| x |\n| - |\n| 1 |\n",
        ];
        let names = ["a.md", "b.md", "c.md", "d.md"];
        let corpus: serde_json::Map<String, Value> = names
            .iter()
            .zip(texts)
            .map(|(n, t)| ((*n).to_string(), json!(t)))
            .collect();
        let answer = load(
            &text_corpus(Value::Object(corpus)),
            &invocation(),
            &mut kept,
        );
        let ticket = answer["ticket"].as_u64().expect("ticket");
        let l = loaded(ticket).expect("held");
        let order: Vec<usize> = (0..names.len())
            .map(|i| {
                l.corpus
                    .documents
                    .iter()
                    .position(|d| d.rel == names[i])
                    .expect("listed")
            })
            .collect();
        for part in ["fm", "plain"] {
            let alone: Vec<String> = order
                .iter()
                .map(|&d| {
                    read_text(&json!({ "op": "read", "ticket": ticket, "doc": d, "part": part }))
                })
                .collect();
            let first = read_text(&json!({ "op": "read", "ticket": ticket,
                "docs": [order[0]], "part": part, "ahead": [order[1], order[2], 99] }));
            let value = |a: &str| {
                a.strip_prefix("{\"ok\":true,\"value\":")
                    .and_then(|v| v.strip_suffix('}'))
                    .expect("answered")
                    .to_string()
            };
            assert_eq!(value(&first), format!("[{}]", value(&alone[0])));
            // Taken by the read that asks, made or not yet made: each the tree a read makes.
            let next = read_text(&json!({ "op": "read", "ticket": ticket,
                "docs": [order[1], order[2], order[3]], "part": part }));
            let parts: Vec<String> = alone[1..].iter().map(|a| value(a)).collect();
            assert_eq!(value(&next), format!("[{}]", parts.join(",")));
            assert!(l.ahead().is_empty(), "taken once");
        }
        // A slot no thread began is made by the read; one being made is waited for.
        let slot = Slot {
            state: Mutex::new(Ahead::Asked),
            done: Condvar::new(),
        };
        let reading = Reading::FrontMatter;
        let tree = slot.take(&l.parsed[0], reading).expect("made by the read");
        assert_eq!(tree, tree_of(&l.parsed[0], reading));
        let slot = Arc::new(Slot {
            state: Mutex::new(Ahead::Asked),
            done: Condvar::new(),
        });
        *slot.lock() = Ahead::Making;
        let maker = Arc::clone(&slot);
        let made = std::thread::spawn(move || {
            *maker.lock() = Ahead::Made("made".into());
            maker.done.notify_all();
        });
        assert_eq!(slot.take(&l.parsed[0], reading).as_deref(), Some("made"));
        made.join().expect("joined");
        drop(l);
        release(&json!({ "ticket": ticket }));
    }

    /// Every corpus held of one loaded corpus reads its boxes once (finding 4390).
    #[test]
    fn corpora_held_of_one_loaded_corpus_share_their_boxes() {
        let mut kept = KeptParses::new();
        let text = "# T\n\n- [ ] open\n- [x] done\n";
        let answer = load(
            &text_corpus(json!({ "t.md": text })),
            &invocation(),
            &mut kept,
        );
        let ticket = answer["ticket"].as_u64().expect("ticket");
        let l = loaded(ticket).expect("held");
        let (one, two) = (l.held().expect("held"), l.held().expect("held"));
        let marks = vec![(" ".to_string(), "open".to_string())];
        let (a, b) = (one.boxes(&marks), two.boxes(&marks));
        assert!(Arc::ptr_eq(&a, &b), "read once");
        assert_eq!(a.lists[0].len(), 2);
        let other = vec![("x".to_string(), "done".to_string())];
        assert!(
            !Arc::ptr_eq(&a, &two.boxes(&other)),
            "other marks, other boxes"
        );
        drop((one, two, l));
        release(&json!({ "ticket": ticket }));
    }

    /// Corpora of other documents that share a text read its boxes once: an adopter's lanes are
    /// corpora of the same documents, and each read every tree again for its boxes.
    #[test]
    fn corpora_sharing_a_parse_read_its_boxes_once() {
        let mut kept = KeptParses::new();
        let shared = "# T\n\n- [ ] open\n  - [~] nested\n- [x] done\n";
        let tickets: Vec<u64> = [
            json!({ "t.md": shared }),
            json!({ "t.md": shared, "u.md": "# U\n\n- [ ] other\n" }),
        ]
        .into_iter()
        .map(|texts| {
            load(&text_corpus(texts), &invocation(), &mut kept)["ticket"]
                .as_u64()
                .expect("ticket")
        })
        .collect();
        let (one, two) = (
            loaded(tickets[0]).expect("held").held().expect("held"),
            loaded(tickets[1]).expect("held").held().expect("held"),
        );
        let marks = vec![("~".to_string(), "deferred".to_string())];
        let (a, b) = (one.boxes(&marks), two.boxes(&marks));
        assert!(!Arc::ptr_eq(&a, &b), "two corpora");
        assert!(Arc::ptr_eq(&a.lists[0], &b.lists[0]), "one text, read once");
        // As read from the tree.
        let tree = crate::cmd::corpus::tree_value(shared);
        let read = crate::tasks::collect(
            &tree,
            &crate::re::units(shared),
            &crate::tasks::Marks::of(&marks),
        );
        let states = |l: &[crate::tasks::TaskBox]| -> Vec<(String, String, u64)> {
            l.iter()
                .map(|t| (t.state.clone(), t.text.clone(), t.line))
                .collect()
        };
        assert_eq!(states(&a.lists[0]), states(&read));
        assert_eq!(a.lists[0].len(), 3);
        assert_eq!(b.lists[1].len(), 1);
        drop((one, two));
        for ticket in tickets {
            release(&json!({ "ticket": ticket }));
        }
    }

    /// A text the link keeps is not parsed again: the loaded corpus shares the kept parse.
    #[test]
    fn a_kept_parse_is_shared_not_made_again() {
        let text = "# K\n\nSee [x](x.md).\n";
        let mut kept = KeptParses::new();
        let p = Parsed::of(text);
        kept.keep(crate::cmd::documents::text_hash(text), || p.clone());
        let answer = load(
            &text_corpus(json!({ "k.md": text })),
            &invocation(),
            &mut kept,
        );
        let ticket = answer["ticket"].as_u64().expect("ticket");
        let l = loaded(ticket).expect("held");
        assert!(Arc::ptr_eq(&l.parsed[0].doc.text, &p.doc.text));
        assert!(Arc::ptr_eq(&l.parsed[0].model, &p.model));
        drop(l);
        release(&json!({ "ticket": ticket }));
    }

    /// `prose`: eess-md's `proseText` and `unclosedFences` of a text the host holds no tree of, from
    /// the parse a loaded corpus holds of it (finding 4815). The expected answers are stock
    /// eess-md's of the same text.
    #[test]
    fn a_prose_text_is_read_from_the_parse_a_corpus_holds() {
        let text = "# P\n\n```\ncode\n```\n\n    indented\n\n<div>\n\n```\nin html\n```\n\n</div>\n\n```\nopen\n";
        let mut kept = KeptParses::new();
        let answer = load(
            &text_corpus(json!({ "p.md": text })),
            &invocation(),
            &mut kept,
        );
        let ticket = answer["ticket"].as_u64().expect("ticket");
        let l = loaded(ticket).expect("held");
        let mut none = KeptParses::new();
        let held = held_parse(text, &none).expect("the corpus's parse");
        assert!(Arc::ptr_eq(&held.doc.text, &l.parsed[0].doc.text));
        assert!(held_parse("# Not held\n", &none).is_none());
        let prose = |want: &str| {
            super::prose(
                &json!({ "op": "prose", "text": text, "want": want }),
                &mut KeptParses::new(),
            )
        };
        assert_eq!(
            prose("closed-fences"),
            json!({ "ok": true, "value": "# P\n\n\n\n\n\n    indented\n\n<div>\n\n\n\n\n\n</div>\n\n```\nopen\n" })
        );
        assert_eq!(
            prose("code-blocks"),
            json!({ "ok": true, "value": "# P\n\n\n\n\n\n\n\n<div>\n\n\n\n\n\n</div>\n\n\n\n" })
        );
        assert_eq!(
            prose("unclosed-fences"),
            json!({ "ok": true, "value": [17] })
        );
        assert_eq!(prose("everything")["ok"], false);
        // A text no corpus holds is parsed, answered alike, and kept: asked again, it is not parsed.
        let alone = super::prose(
            &json!({ "op": "prose", "text": "```\nx\n```\ny\n", "want": "closed-fences" }),
            &mut none,
        );
        assert_eq!(alone["value"], "\n\n\ny\n");
        assert_eq!(none.len(), 1);
        assert!(held_parse("```\nx\n```\ny\n", &none).is_some());
        drop(l);
        release(&json!({ "ticket": ticket }));
    }

    /// The engine decides what a text corpus is (finding 5302): its root named by its content, its
    /// index in JavaScript's order, which documents load and which are frozen (none here: no
    /// `frozen` option freezes nothing, eess bug 0497, finding 6089).
    #[test]
    fn a_text_corpus_is_chosen_by_the_engine() {
        let mut kept = KeptParses::new();
        let texts = json!({ "z.md": "# Z\n", "docs/archived/a.md": "# A\n", "docs/b.md": "# B\n",
            "docs/c.ts": "x", "docs/skip/d.md": "# D\n" });
        let answer = load(
            &json!({ "op": "load", "root": null, "options": { "roots": ["docs/**"], "ignore": ["docs/skip/**"] },
                "texts": texts }),
            &invocation(),
            &mut kept,
        );
        assert_eq!(answer["ok"], true, "{answer}");
        assert_eq!(
            answer["documents"],
            json!([["docs/archived/a.md", false], ["docs/b.md", false]])
        );
        assert_eq!(
            answer["fileIndex"],
            json!([
                "docs/archived/a.md",
                "docs/b.md",
                "docs/c.ts",
                "docs/skip/d.md",
                "z.md"
            ])
        );
        let files: Vec<(String, String)> = texts
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
            .collect();
        assert_eq!(
            answer["root"],
            format!(
                "/__eess_text_corpus__/{}",
                corpus_load::content_name(&files)
            )
        );
        release(&json!({ "ticket": answer["ticket"] }));
    }

    /// Each refusal is eess-md's, with the subject its `ArchConfigError` names; a refusal of the
    /// frozen globs carries the length read, which eess-md reserved before it refused.
    #[test]
    fn a_corpus_is_refused_by_the_engine_as_eess_md_refuses_it() {
        let mut kept = KeptParses::new();
        let mut ask = |options: Value, texts: Value, root: Value| {
            load(
                &json!({ "op": "load", "root": root, "options": options, "texts": texts }),
                &invocation(),
                &mut kept,
            )
        };
        let one = json!({ "docs/a.md": "# A\n" });
        let dead = ask(
            json!({ "roots": ["docs/**", "dcos/**"] }),
            one.clone(),
            Value::Null,
        );
        assert_eq!(dead["subject"], "corpus");
        assert!(
            dead["refused"]
                .as_str()
                .is_some_and(|m| m.starts_with("corpus root 'dcos/**' matches no file")),
            "{dead}"
        );
        assert!(
            dead.get("chars").is_none(),
            "refused before any text is read"
        );
        let frozen = ask(json!({ "frozen": ["old/**"] }), one.clone(), Value::Null);
        assert_eq!(
            (frozen["subject"].clone(), frozen["chars"].clone()),
            (json!("corpus"), json!(4))
        );
        let key = ask(json!({}), json!({ "./a.md": "# A\n" }), Value::Null);
        assert_eq!(key["subject"], "corpusFromText");
        let reserved = ask(json!({}), one, json!("/__eess_text_corpus__/mine"));
        assert_eq!(reserved["subject"], "corpusFromText");
        let disk = load(
            &json!({ "op": "load", "root": "/nonexistent-eess-root", "fileIndex": ["a.md"], "options": {},
                "texts": null }),
            &invocation(),
            &mut kept,
        );
        assert_eq!(
            disk,
            json!({ "ok": false, "reason": "a corpus on disk with no roots" })
        );
    }

    /// A corpus whose `cwd` is an empty text is refused by name, never walked: stock's walk read
    /// nothing there and the native walk read the working directory (finding 5993).
    #[test]
    fn a_corpus_whose_cwd_is_empty_is_refused_by_name() {
        let mut kept = KeptParses::new();
        let refused = load(
            &json!({ "op": "load", "root": "", "walk": { "ignoreDirs": [] },
                "options": { "roots": ["**"] }, "texts": null }),
            &invocation(),
            &mut kept,
        );
        assert_eq!(
            refused,
            json!({ "ok": false, "reason": "corpus()'s cwd is an empty text, which names no folder: give the folder, or leave it out for the working directory" })
        );
    }

    /// A corpus on disk says what it was walked by, or it is refused: a folder entered that should
    /// not be is one a link resolves to, and an index that is missing resolves nothing (task 82 of
    /// plan 0686). `true` is the engine's own list, which no host then copies.
    #[test]
    fn a_walk_says_which_folders_it_does_not_enter() {
        let mut kept = KeptParses::new();
        let root = folder_with_built_files();
        let mut ask = |more: Value| {
            let mut request = json!({ "op": "load", "root": root, "texts": null,
                "options": { "roots": ["**/*.md"] } });
            if let (Value::Object(r), Value::Object(m)) = (&mut request, more) {
                r.extend(m);
            }
            load(&request, &invocation(), &mut kept)
        };
        let own = ask(json!({ "walk": true }));
        assert_eq!(own["fileIndex"], json!(["docs/a.md"]), "{own}");
        assert_eq!(
            own["fileIndex"],
            ask(json!({ "walk": { "ignoreDirs": corpus_load::BUILTIN_IGNORE } }))["fileIndex"]
        );
        assert_eq!(
            ask(json!({ "walk": { "ignoreDirs": [] } }))["fileIndex"],
            json!(["dist/b.md", "docs/a.md"])
        );
        for walk in [
            json!({}),
            json!(false),
            json!({ "ignoreDirs": null }),
            json!("dist"),
        ] {
            let refused = ask(json!({ "walk": walk }));
            assert_eq!(
                refused["reason"], "a `walk` that is neither true nor names its `ignoreDirs`",
                "{walk}"
            );
        }
        for none in [
            json!({}),
            json!({ "fileIndex": null }),
            json!({ "walk": null }),
        ] {
            let refused = ask(none.clone());
            assert_eq!(
                refused["reason"],
                "a corpus on disk with neither a `walk` nor the `fileIndex` of a walk made",
                "{none}"
            );
        }
        let refused = ask(json!({ "fileIndex": ["docs/a.md", 1] }));
        assert_eq!(refused["reason"], "a list holds a value that is not text");
        std::fs::remove_dir_all(root).unwrap();
    }

    /// `corpus()` asks the engine to walk (finding 5956): the walk is the kernel's `walkFiles`, the
    /// folders named never entered, and comes back as the corpus's index.
    #[test]
    fn a_corpus_on_disk_is_walked_by_the_engine() {
        let mut kept = KeptParses::new();
        let root = env!("CARGO_MANIFEST_DIR");
        let answer = load(
            &json!({ "op": "load", "root": root, "walk": { "ignoreDirs": ["cmd"] },
                "options": { "roots": ["no-such/**"], "expectEmptyRoots": ["no-such/**"] }, "texts": null }),
            &invocation(),
            &mut kept,
        );
        assert_eq!(answer["ok"], true, "{answer}");
        let walked = eess_kernel::file_walk::walk_files("", root, root, &|n| n == "cmd");
        assert_eq!(answer["fileIndex"], json!(walked));
        assert!(walked.iter().any(|p| p == "src/lib.rs"), "{walked:?}");
        assert!(
            !walked.iter().any(|p| p.starts_with("src/cmd/")),
            "{walked:?}"
        );
        release(&json!({ "ticket": answer["ticket"] }));
    }

    /// A document that cannot be read is named, so the host reads it and fails as it would have.
    #[test]
    fn an_unreadable_document_is_named() {
        let mut kept = KeptParses::new();
        let answer = load(
            &json!({ "op": "load", "root": "/nonexistent-eess-root", "fileIndex": ["a.md"],
                "options": { "roots": ["**"] }, "texts": null }),
            &invocation(),
            &mut kept,
        );
        assert_eq!(answer, json!({ "ok": false, "unreadable": "a.md" }));
    }
}
