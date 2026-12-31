//! `eess-md-native serve`: rules judged for a JavaScript caller over a line link. One request per
//! line on stdin, one answer per line on stdout, in order; the corpora a caller hands over are held
//! until it drops them or the link closes.
//!
//!   {"op":"documents", …`documents`' request…} → `documents`' stdout line
//!     `eess-md-native documents` over the link (its payload written to `out` as there). Each
//!     document it reads is parsed as the rules read it too, from the same parse of each reading,
//!     and the parse is kept, by the text's hash, for the rules judged later.
//!   {"op":"corpus","id":"c1","root":"/abs","documents":[[relPath, frozen, text], …],
//!    "fileIndex":[…],"roots":[…],"ignore":[…],"texts":{relPath: text}|null}
//!       → {"ok":true,"ms":…} or {"ok":false,"reason":…}
//!     A corpus as the caller's `corpus()`/`corpusFromText()` loaded it: its documents in load
//!     order with their frozen flags and texts, its file index, the globs it was loaded with, and for
//!     a text corpus the texts of its files (otherwise a file outside the documents is read from disk).
//!     A document may be `[relPath, frozen, null, hash]`: a text a `documents` request read, whose
//!     parse the link kept, so the text is neither sent nor parsed again.
//!   {"op":"judge","kind":"rule"|"preset","plan":{"chain":[…]},"unfiltered":true}
//!       → `judge::answer_json`, with "ms"
//!     The rule as the recorder writes it; its corpus argument is `{ "corpus": "<id>" }`.
//!     With `"corpora": {"<id>": {"ticket", "key"}}` the request says itself what its plan's names
//!     are, each a corpus the host loaded (`cmd::named`). With `"context": true` the answer is what
//!     the kernel's `terminal` takes, `{"receipt", "rule"}` (`judge::terminal_json`).
//!     Before its filters a rule with an id is said with the documents that hold a waiver of it
//!     (`"waiverFiles"`: of the rule, or beside the findings), which that `terminal` reads (ADR-028).
//!   {"op":"drop","id":"c1"} → {"ok":true}
//!   {"op":"corpus","id":"c1","ticket":7} → as above: the corpus a host loaded (`load`, below)
//!   {"op":"load", …}, {"op":"read", …}, {"op":"release", …}: a corpus held for the host by ticket,
//!     and its documents read by index (`cmd::loaded`, finding 4313)
//!
//! The request handling is [`Link`]'s (finding 4152), which a binding calls too: it writes to no
//! stream and reads nothing of the process (finding 4153). [`main`] is the command line's loop.
use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::time::Instant;

use eess_kernel::fail::{Context, Fail};
use eess_kernel::words::Words;
use serde_json::{Value, json};

use crate::cmd::named::{Named, Unheld};
use crate::corpus_load::{Corpus, Document};
use crate::judge::{self, Corpora, Given, Held};
use crate::link_rule::Parsed;

/// What the link keeps of each text a `documents` request read: its parse (which holds the text), by
/// hash.
type Kept = crate::cmd::loaded::KeptParses;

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

/// A `corpus` request's corpus, and each document's parse: the one the link keeps for its text
/// (named by its hash, or a text sent whose hash it keeps), else made now and kept too. A parse's
/// text, links and model are shared, so every corpus of one text holds them once (finding 4278);
/// `"take": true` (a host that hands each kept text over once) changes nothing now.
fn given(request: &Value, kept: &mut Kept) -> Result<(Given, Vec<Parsed>), String> {
    let root = request["root"]
        .as_str()
        .ok_or("a corpus with no root")?
        .to_string();
    let mut documents = Vec::new();
    let mut parsed: Vec<Option<Parsed>> = Vec::new();
    // The hash of each text sent that the link does not keep: its parse is kept once made.
    let mut new: Vec<Option<String>> = Vec::new();
    for d in request["documents"]
        .as_array()
        .ok_or("a corpus with no documents list")?
    {
        let (Some(rel), Some(frozen)) = (d[0].as_str(), d[1].as_bool()) else {
            return Err("a document that is not [relPath, frozen, text]".into());
        };
        // The parse holds the text; the corpus reads it there (`Held::from_parsed`).
        let text = match (d[2].as_str(), d[3].as_str()) {
            (Some(text), _) => {
                let hash = crate::cmd::documents::text_hash(text);
                match kept.get(&hash) {
                    Some(p) => {
                        parsed.push(Some(p.clone()));
                        new.push(None);
                        String::new()
                    }
                    None => {
                        parsed.push(None);
                        new.push(Some(hash));
                        text.to_string()
                    }
                }
            }
            (None, Some(hash)) => {
                let p = kept
                    .get(hash)
                    .ok_or("a document by a hash this link does not keep")?;
                parsed.push(Some(p.clone()));
                new.push(None);
                String::new()
            }
            _ => return Err("a document with neither a text nor a hash".into()),
        };
        documents.push(Document {
            rel: rel.to_string(),
            frozen,
            text,
        });
    }
    let texts = match &request["texts"] {
        Value::Null => None,
        Value::Object(m) => Some(
            m.iter()
                .map(|(k, v)| {
                    v.as_str()
                        .map(|t| (k.clone(), t.to_string()))
                        .ok_or("a text corpus file whose text is not text".to_string())
                })
                .collect::<Result<HashMap<_, _>, _>>()?,
        ),
        _ => return Err("texts that are not an object".into()),
    };
    // A text sent that the link does not keep is parsed here, on the threads their number asks
    // for, and kept.
    let pairs: Vec<_> = parsed.into_iter().zip(&documents).collect();
    let parsed: Vec<Parsed> =
        eess_kernel::pool::map_owned(pairs, |(p, d)| p.unwrap_or_else(|| Parsed::of(&d.text)));
    for (hash, p) in new.into_iter().zip(&parsed) {
        if let Some(hash) = hash {
            kept.keep(hash, || p.clone());
        }
    }
    let given = Given {
        corpus: Corpus {
            root,
            documents,
            file_index: strings(&request["fileIndex"])?.into(),
            roots: strings(&request["roots"])?,
            ignore: strings(&request["ignore"])?,
        },
        texts: texts.map(crate::judge::file_texts),
    };
    Ok((given, parsed))
}

/// `documents` on every core: one long parallel step, where the link's small pool would leave
/// cores idle. A pool that cannot be built leaves it to the link's own. A caller that already judges
/// in a pool, or names the pool its parts ask (a host library's handle, which sizes its own:
/// findings 4286 and 6036), keeps it.
fn documents(
    request: &Value,
    run: &eess_kernel::Invocation,
) -> Result<crate::cmd::documents::Documents, Fail> {
    if rayon::current_thread_index().is_some() || eess_kernel::pool::named() {
        return crate::cmd::documents::answer(request, true, run);
    }
    let all = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    match rayon::ThreadPoolBuilder::new().num_threads(all).build() {
        Ok(pool) => pool.install(|| crate::cmd::documents::answer(request, true, run)),
        Err(_) => crate::cmd::documents::answer(request, true, run),
    }
}

/// What a link keeps between requests: the corpora handed over, by id, and the parse of each text
/// a `documents` request read, by its hash.
pub struct Link {
    /// What the link runs in: a `documents` request's relative paths are read from its working
    /// directory, and its environment says whether timings are asked for.
    run: eess_kernel::Invocation,
    held: Corpora,
    named: Named,
    kept: Kept,
    /// The lines for stderr the requests answered so far said, until taken.
    stderr: Vec<String>,
}

impl Link {
    pub fn new(run: eess_kernel::Invocation) -> Self {
        Self {
            run,
            held: HashMap::new(),
            named: Named::default(),
            kept: Kept::new(),
            stderr: Vec::new(),
        }
    }

    /// Keeps the parses of the texts `documents` requests read up to `bytes` of text in all, the
    /// earliest-read going first and never one the last request read (finding 4164). A host's handle
    /// calls it between requests. The corpora handed over stay: a caller holds and drops them by id.
    ///
    /// The kept parses only grow between trims (a request keeps the parse of a text it read, keyed
    /// by the text's hash, and nothing but this removes one: the kernel's map allows nothing else,
    /// bug 0718), so a request that read no new text is not followed by a walk of them all (bug 0699).
    pub fn trim(&mut self, bytes: usize) {
        self.kept.trim(bytes);
    }

    /// How many times [`Link::trim`] has walked what the link keeps (bug 0699).
    pub fn trim_walks(&self) -> usize {
        self.kept.walks()
    }

    /// Run the next requests as `run` says (what the link holds stays).
    pub fn run_as(&mut self, run: eess_kernel::Invocation) {
        self.run = run;
    }

    /// The answer to one line of the link.
    pub fn answer_line(&mut self, line: &str) -> Value {
        match serde_json::from_str::<Value>(line) {
            Ok(request) => self.answer(&request),
            Err(e) => {
                json!({ "judged": false, "ok": false, "reason": format!("a request that is not JSON: {e}") })
            }
        }
    }

    /// The answer to one request.
    pub fn answer(&mut self, request: &Value) -> Value {
        self.answer_with(request, None)
    }

    /// [`Link::answer`], with the host that evaluates a rule's hand-written functions
    /// (`host.rs`, decision 4200 item 3).
    pub fn answer_with(&mut self, request: &Value, host: Option<&crate::host::Host>) -> Value {
        answer(
            request,
            &self.run,
            (&mut self.held, &mut self.named),
            &mut self.kept,
            &mut self.stderr,
            host,
        )
    }

    /// [`Link::answer_with`], as the JSON text of the answer: a `read` writes its parts as it reads
    /// them ([`crate::cmd::loaded::read_text`]); any other answer is written whole.
    pub fn answer_text_with(
        &mut self,
        request: &Value,
        host: Option<&crate::host::Host>,
    ) -> String {
        match request["op"].as_str() {
            Some("read") => crate::cmd::loaded::read_text(request),
            _ => self.answer_with(request, host).to_string(),
        }
    }

    /// Why a request's own corpora cannot be judged on, where they cannot ([`Named::of`]): a caller
    /// that refuses by name asks before it asks for the answer.
    pub fn unheld(&mut self, request: &Value) -> Option<Unheld> {
        self.named.of(request).err()
    }

    /// A corpus handed over, by its id (for a measurement or a test).
    pub fn held(&self, id: &str) -> Option<&Held> {
        self.held.get(id).map(AsRef::as_ref)
    }

    /// The lines for stderr said since they were last taken (`documents`' timings, when asked for).
    pub fn take_stderr(&mut self) -> Vec<String> {
        std::mem::take(&mut self.stderr)
    }
}

fn answer(
    request: &Value,
    run: &eess_kernel::Invocation,
    (held, named): (&mut Corpora, &mut Named),
    kept: &mut Kept,
    stderr: &mut Vec<String>,
    host: Option<&crate::host::Host>,
) -> Value {
    let started = Instant::now();
    let ms = || (started.elapsed().as_secs_f64() * 1e4).round() / 10.0;
    match request["op"].as_str() {
        Some("documents") => match documents(request, run) {
            Ok(read) => {
                stderr.extend(read.timings);
                for (hash, p) in read.kept {
                    kept.keep(hash, || p);
                }
                read.head
            }
            Err(e) => json!({ "failed": e.to_string() }),
        },
        Some("corpus") => {
            let Some(id) = request["id"].as_str() else {
                return json!({ "ok": false, "reason": "a corpus with no id" });
            };
            // A corpus the host loaded is named by its ticket: nothing is sent again.
            let made = match request["ticket"].as_u64() {
                Some(ticket) => crate::cmd::loaded::loaded(ticket)
                    .ok_or_else(|| "a corpus the engine no longer holds".to_string())
                    .and_then(|l| l.held()),
                None => given(request, &mut *kept).and_then(|(g, p)| Held::from_parsed(g, Some(p))),
            };
            match made {
                Ok(h) => {
                    held.insert(id.to_string(), std::sync::Arc::new(h));
                    json!({ "ok": true, "ms": ms() })
                }
                Err(reason) => {
                    held.remove(id);
                    json!({ "ok": false, "reason": reason })
                }
            }
        }
        Some("judge") => {
            let named = match named.of(request) {
                Ok(named) => named,
                Err(why) => return json!({ "judged": false, "reason": why.words() }),
            };
            let held = named.as_ref().unwrap_or(held);
            // The words of the host that wrote the plan, which every sentence is said in.
            let words = match Words::of_host(request.get("host")) {
                Ok(words) => words,
                Err(why) => return json!({ "judged": false, "reason": why }),
            };
            let kind = request["kind"].as_str().unwrap_or("rule");
            // What the kernel's `terminal` takes is the receipt before its filters.
            let context = request["context"].as_bool() == Some(true);
            let unfiltered = context || request["unfiltered"].as_bool().unwrap_or(false);
            // A non-vacuity probe's engine mutants (`mutants.rs`), only in a library built with the
            // `nonvacuity-mutants` feature: loud, and refused by name.
            #[cfg(feature = "nonvacuity-mutants")]
            {
                let mutants = match crate::mutants::of_run(run) {
                    Ok(m) => m,
                    Err(why) => return judge::answer_json(&judge::Judgement::Refused(why)),
                };
                if !mutants.is_empty() {
                    stderr.push(crate::mutants::banner(&mutants));
                }
                crate::mutants::set_mutants(mutants);
            }
            // What a preset writes is coloured as `ansi.ts` decides it: the host says whether its
            // stdout is a terminal, as it does for the kernel's writes.
            let mut run = run.clone();
            run.stdout_is_terminal = request["stdoutIsTerminal"].as_bool() == Some(true);
            let j = judge::judge_with(kind, &request["plan"], held, unfiltered, host, &run, &words);
            #[cfg(feature = "nonvacuity-mutants")]
            crate::mutants::set_mutants(Vec::new());
            let mut a = if context {
                judge::terminal_json(&j)
            } else {
                judge::answer_json(&j)
            };
            if let Value::Object(m) = &mut a {
                m.insert("ms".into(), json!(ms()));
            }
            a
        }
        Some("load") => {
            let mut a = crate::cmd::loaded::load(request, run, kept);
            if let Value::Object(m) = &mut a {
                m.insert("ms".into(), json!(ms()));
            }
            a
        }
        Some("read") => crate::cmd::loaded::read(request),
        Some("prose") => crate::cmd::loaded::prose(request, kept),
        // How many document texts this process has parsed: what eess-md's `parseMemoStats()`
        // counts of its own parser, which the native build never calls (finding 4694).
        Some("parses") => json!({ "ok": true, "value": crate::link_rule::document_parses() }),
        Some("release") => {
            let answer = crate::cmd::loaded::release(request);
            named.let_go();
            answer
        }
        Some("drop") => {
            if let Some(id) = request["id"].as_str() {
                held.remove(id);
            }
            json!({ "ok": true })
        }
        _ => json!({ "judged": false, "ok": false, "reason": "a request this link does not read" }),
    }
}

/// The link's pool: at most four threads unless `RAYON_NUM_THREADS` says otherwise. Measured on
/// eess's own ledger gate, twelve threads judged it 0.35 s sooner for nearly twice the CPU (idle
/// workers spin between the many short parallel steps); four kept the CPU of one thread.
const THREADS: usize = 4;

pub fn main(_args: Vec<String>) -> Result<(), Fail> {
    if std::env::var_os("RAYON_NUM_THREADS").is_none() {
        let n = std::thread::available_parallelism().map_or(1, |n| n.get().min(THREADS));
        // A pool already built (none is, before this) keeps its size: nothing to do then.
        let _ = rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build_global();
    }
    let mut link = Link::new(eess_kernel::Invocation::of_process());
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line.context("stdin")?;
        if line.trim().is_empty() {
            continue;
        }
        let a = link.answer_line(&line);
        for said in link.take_stderr() {
            eprintln!("{said}");
        }
        serde_json::to_writer(&mut stdout, &a).context("stdout")?;
        stdout.write_all(b"\n").context("stdout")?;
        stdout.flush().context("flush")?;
    }
    note_cpu();
    Ok(())
}

/// With `EESS_MD_SERVE_CPU=<file>`, this process's CPU seconds (user, system) appended to the file
/// when the link closes: a caller that does not wait for it cannot count them otherwise.
fn note_cpu() {
    let Some(file) = std::env::var_os("EESS_MD_SERVE_CPU") else {
        return;
    };
    let Ok(stat) = std::fs::read_to_string("/proc/self/stat") else {
        return;
    };
    // The fields after the command's closing parenthesis: utime and stime are the 12th and 13th.
    let Some((_, rest)) = stat.rsplit_once(')') else {
        return;
    };
    let fields: Vec<&str> = rest.split_whitespace().collect();
    let ticks = |i: usize| {
        fields
            .get(i)
            .and_then(|f| f.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    // Linux reports both in clock ticks of 1/100 s.
    let line = json!({ "pid": std::process::id(), "userS": ticks(11) / 100.0, "systemS": ticks(12) / 100.0 });
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
    {
        let _ = writeln!(f, "{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(request: Value, held: &mut Corpora, kept: &mut Kept) -> Value {
        answer(
            &request,
            &eess_kernel::Invocation::default(),
            (held, &mut Named::default()),
            kept,
            &mut Vec::new(),
            None,
        )
    }

    /// A corpus `c1` of one document, `a.md`, handed over with its text.
    fn load_one(root: &str, text: &str, held: &mut Corpora, kept: &mut Kept) {
        let loaded = ask(
            json!({ "op": "corpus", "id": "c1", "root": root,
                "documents": [["a.md", false, text]], "fileIndex": ["a.md"], "roots": ["a.md"],
                "ignore": [], "texts": { "a.md": text } }),
            held,
            kept,
        );
        assert_eq!(loaded["ok"], true, "{loaded}");
    }

    fn links_rule(corpus: &str, extra: Value) -> Value {
        json!({ "op": "judge", "kind": "rule", "plan": { "chain": [
            { "name": "links", "args": [{ "corpus": corpus }] },
            { "name": "that", "args": [] }, { "name": "areInternal", "args": [] },
            { "name": "should", "args": [] }, { "name": "resolve", "args": [] },
            { "name": "rule", "args": [{ "id": "t/links" }] }, extra,
        ] } })
    }

    /// A corpus `c1` of `a.md`, which links to `b.md#part`, and `b.md`, handed over to `link`.
    fn linked_corpus(link: &mut Link) {
        two_documents(link, "# A\n\n[part](b.md#part)\n", "# B\n\n## Part\n");
    }

    /// A corpus `c1` of `a.md` and `b.md`, their texts `a` and `b`, handed over to `link`.
    fn two_documents(link: &mut Link, a: &str, b: &str) {
        let loaded = link.answer(&json!({ "op": "corpus", "id": "c1", "root": "/nowhere",
            "documents": [["a.md", false, a], ["b.md", false, b]], "fileIndex": ["a.md", "b.md"],
            "roots": ["a.md", "b.md"], "ignore": [], "texts": { "a.md": a, "b.md": b } }));
        assert_eq!(loaded["ok"], true, "{loaded}");
    }

    /// `resolveLink(link, c1)` as eess-md asks it outside a rule.
    fn resolve_link(url: &str) -> Value {
        json!({ "op": "judge", "kind": "call", "plan": { "chain": [{ "name": "resolveLink", "args": [
            { "url": url, "external": false, "doc": { "relPath": "a.md" } }, { "corpus": "c1" }
        ] }] } })
    }

    /// Bug 0699: a call that reads no new text (`resolveLink`, `cleanValue`) is not followed by a
    /// walk of every parse the link keeps; the trim walks again once a parse arrives, and keeps its
    /// bound: what came before goes, and what arrived goes at the next trim if it alone is over it.
    #[test]
    fn a_call_that_reads_no_text_is_not_followed_by_a_walk_of_what_the_link_keeps() {
        let mut link = Link::new(eess_kernel::Invocation::default());
        linked_corpus(&mut link);
        link.trim(1 << 20);
        let walked = link.trim_walks();
        assert_eq!(link.kept.len(), 2, "the two texts handed over");
        for _ in 0..3 {
            let said = link.answer(&resolve_link("b.md"));
            assert_eq!(said["judged"], true, "{said}");
            link.trim(1 << 20);
        }
        assert_eq!(
            link.trim_walks(),
            walked,
            "a walk after each call that read no text"
        );
        let c = "# C\n";
        let loaded = link.answer(&json!({ "op": "corpus", "id": "c2", "root": "/nowhere",
            "documents": [["c.md", false, c]], "fileIndex": ["c.md"], "roots": ["c.md"],
            "ignore": [], "texts": { "c.md": c } }));
        assert_eq!(loaded["ok"], true, "{loaded}");
        assert_eq!(link.kept.len(), 3);
        link.trim(0);
        assert_eq!(link.trim_walks(), walked + 1, "an arrival: a walk");
        assert_eq!(
            link.kept.len(),
            1,
            "what came before goes; the arrival stays"
        );
        link.trim(0);
        assert_eq!(link.trim_walks(), walked + 2, "left over its bound: a walk");
        assert!(link.kept.is_empty(), "the arrival goes at the next trim");
    }

    /// Bug 0700: a target read from disk, a file of the corpus that is not one of its documents, is
    /// read again for every call; its anchors are not kept with the held corpus, so a change to the
    /// file is seen.
    #[test]
    fn a_target_read_from_disk_is_not_kept_with_the_corpus() {
        let dir = std::env::temp_dir().join(format!("eess-md-native-0700-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("b.md"), "# B\n\n## Part\n").unwrap();
        let root = dir.to_string_lossy().into_owned();
        // A corpus read from disk (`texts: null`): a file that is not one of its documents is read
        // from the disk; one handed over with its texts reads only those.
        let a = "# A\n\n[part](b.md#part)\n";
        let mut link = Link::new(eess_kernel::Invocation::default());
        let loaded = link.answer(&json!({ "op": "corpus", "id": "c1", "root": root,
            "documents": [["a.md", false, a]], "fileIndex": ["a.md", "b.md"],
            "roots": ["a.md"], "ignore": [], "texts": null }));
        assert_eq!(loaded["ok"], true, "{loaded}");
        let kind = |link: &mut Link| {
            let said = link.answer(&resolve_link("b.md#part"));
            said["output"]["value"]["fragment"]["kind"].clone()
        };
        assert_eq!(kind(&mut link), "found");
        std::fs::write(dir.join("b.md"), "# B\n").unwrap();
        let after = kind(&mut link);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(after, "absent", "the file as it is now");
    }

    /// Bug 0707: a held corpus reads each document's anchors at load, while its tree exists; the
    /// first fragment link into a document does not parse it again.
    #[test]
    fn a_documents_anchors_are_read_at_load() {
        let mut link = Link::new(eess_kernel::Invocation::default());
        linked_corpus(&mut link);
        let held = link.held("c1").expect("held");
        assert_eq!(
            held.md.anchor_sources_read(),
            2,
            "both documents' anchors, at load"
        );
        let said = link.answer(&resolve_link("b.md#part"));
        assert_eq!(
            said["output"]["value"]["fragment"]["kind"], "found",
            "{said}"
        );
    }

    /// Bug 0707: `collectMentions` of a loaded document reads its running text once, however often
    /// it is asked, and answers alike each time.
    #[test]
    fn a_loaded_documents_running_text_is_read_once_for_every_mention_call() {
        let (mut held, mut kept) = (HashMap::new(), Kept::new());
        let text = "# A\n\nSee bug 0698 and bug 0699.\n";
        let loaded = ask(
            json!({ "op": "load", "root": "/eess-test-root-0707", "options": { "roots": ["a.md"] },
                "texts": { "a.md": text } }),
            &mut held,
            &mut kept,
        );
        let ticket = loaded["ticket"]
            .as_u64()
            .unwrap_or_else(|| panic!("{loaded}"));
        let call = json!({ "op": "judge", "kind": "call", "plan": { "chain": [{
            "name": "collectMentions", "from": "@nielspeter/eess-md",
            "args": [{ "tree": { "ticket": ticket, "index": 0 } }, { "regex": "bug (\\d{4})", "flags": "g" }]
        }] } });
        let one = ask(call.clone(), &mut held, &mut kept);
        let two = ask(call, &mut held, &mut kept);
        assert_eq!(
            one["output"]["value"]["mentions"].as_array().map(Vec::len),
            Some(2),
            "{one}"
        );
        assert_eq!(one["output"], two["output"]);
        let corpus = crate::cmd::loaded::loaded(ticket).expect("held");
        assert_eq!(corpus.phrasings_read(), 1);
    }

    /// Bug 0698: `resolveLinksOf` answers each distinct link of the named documents as
    /// `resolveLink` answers it, and vouches for none read from a file outside the corpus, read
    /// first or read again.
    #[test]
    fn resolve_links_of_answers_as_resolve_link_and_vouches_for_no_disk_read() {
        let dir = std::env::temp_dir().join(format!("eess-md-native-0698-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("out.md"), "# Out\n\n## Part\n").unwrap();
        std::fs::write(dir.join("out.txt"), "one\n").unwrap();
        let root = dir.to_string_lossy().into_owned();
        let a = "# A\n\n[o](out.md#part) [p](out.md#gone) [c](c.md) [s](#a) [m](missing.md) [x](https://x.y) [t](out.txt#L1)\n";
        let c = "# C\n\n[a](a.md#a) [a](a.md#a)\n";
        let mut link = Link::new(eess_kernel::Invocation::default());
        let loaded = link.answer(&json!({ "op": "corpus", "id": "c1", "root": root,
            "documents": [["a.md", false, a], ["c.md", false, c]],
            "fileIndex": ["a.md", "c.md", "out.md", "out.txt"], "roots": ["a.md", "c.md"], "ignore": [],
            "texts": null }));
        assert_eq!(loaded["ok"], true, "{loaded}");
        let said = link.answer(&json!({ "op": "judge", "kind": "call", "plan": { "chain": [{
            "name": "resolveLinksOf", "args": [["a.md", "c.md", "nowhere.md"], { "corpus": "c1" }] }] } }));
        let out = &said["output"]["value"];
        let rows = out["rows"].as_array().unwrap_or_else(|| panic!("{said}"));
        assert_eq!(rows.len(), 8, "each distinct link once: {said}");
        for row in rows {
            let (from, url, external) = (
                row[0].as_str().unwrap(),
                row[1].as_str().unwrap(),
                row[2] == true,
            );
            let one = link.answer(&json!({ "op": "judge", "kind": "call", "plan": { "chain": [{
                "name": "resolveLink", "args": [
                    { "url": url, "external": external, "doc": { "relPath": from } }, { "corpus": "c1" }
                ] }] } }));
            let read_outside = url.starts_with("out.");
            match row[3].as_u64() {
                Some(i) => {
                    assert!(!read_outside, "{url}: read outside the corpus, vouched for");
                    assert_eq!(
                        out["targets"][usize::try_from(i).unwrap()],
                        one["output"]["value"],
                        "{url}"
                    );
                }
                None => assert!(
                    read_outside,
                    "{url}: from the corpus alone, not vouched for"
                ),
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Bug 0709: a links selection written as tables is today's selection: each row, its document,
    /// block path and section path read back from the tables, is the view `select` writes, in order;
    /// each document, block and section path is written once; two rows are counted alike exactly
    /// where their views are equal; and a row's identity is its document's place and its own among
    /// that document's links.
    #[test]
    fn a_links_selection_as_tables_is_the_selection_written_whole() {
        let a = "# A\n\n## One\n\n- [b](b.md) and [b](b.md)\n- > [x](https://x.y)\n\n[r][ref] [r][ref]\n\n[ref]: b.md#part\n";
        let b = "# B\n\n## Part\n\n[a](a.md) [up](../)\n";
        let mut link = Link::new(eess_kernel::Invocation::default());
        two_documents(&mut link, a, b);
        let plan = json!({ "chain": [{ "name": "links", "args": [{ "corpus": "c1" }] }] });
        let whole = link.answer(&json!({ "op": "judge", "kind": "select", "plan": plan }));
        let tables = link.answer(&json!({ "op": "judge", "kind": "selectTables", "plan": plan }));
        let views = whole["output"]["elements"]
            .as_array()
            .unwrap_or_else(|| panic!("{whole}"));
        let out = &tables["output"];
        let rows = out["rows"].as_array().unwrap_or_else(|| panic!("{tables}"));
        assert_eq!(rows.len(), views.len());
        let docs = out["docs"].as_array().unwrap();
        let block = |i: &Value| {
            let b = &out["blocks"][usize::try_from(i.as_u64().unwrap()).unwrap()];
            json!({ "line": b[0], "text": b[1] })
        };
        let mut seen: Vec<(String, u64)> = Vec::new();
        for (row, view) in rows.iter().zip(views) {
            let doc = &docs[usize::try_from(row[1].as_u64().unwrap()).unwrap()];
            let mut e = serde_json::Map::new();
            for (k, at) in [("url", 2), ("text", 3), ("line", 4), ("external", 5)] {
                e.insert(k.into(), row[at].clone());
            }
            if !row[6].is_null() {
                e.insert("urlStart".into(), row[6].clone());
                e.insert("urlEnd".into(), row[7].clone());
            }
            if !row[8].is_null() {
                e.insert(
                    "definition".into(),
                    json!({ "label": row[8][0], "line": row[8][1] }),
                );
            }
            if !row[9].is_null() {
                let path: Vec<Value> = out["blockPaths"]
                    [usize::try_from(row[9].as_u64().unwrap()).unwrap()]
                .as_array()
                .unwrap()
                .iter()
                .map(block)
                .collect();
                e.insert("block".into(), path.last().cloned().unwrap());
                e.insert("blockPath".into(), Value::Array(path));
            }
            e.insert(
                "sectionPath".into(),
                out["sectionPaths"][usize::try_from(row[10].as_u64().unwrap()).unwrap()].clone(),
            );
            let mut expected = view.clone();
            expected["doc"] = view["doc"]["$document"].clone();
            e.insert("doc".into(), doc[1].clone());
            assert_eq!(Value::Object(e), expected);
            seen.push((
                doc[1].as_str().unwrap().to_string(),
                row[0].as_u64().unwrap(),
            ));
        }
        let ids: std::collections::HashSet<&(String, u64)> = seen.iter().collect();
        assert_eq!(ids.len(), seen.len(), "each row its own identity: {seen:?}");
        assert_eq!(docs.len(), 2, "each document once");
        let texts: Vec<&Value> = out["blocks"].as_array().unwrap().iter().collect();
        assert!(
            texts
                .iter()
                .enumerate()
                .all(|(i, b)| !texts[..i].contains(b)),
            "each block once"
        );
        let alike = |v: &Value| views.iter().filter(|w| *w == v).count();
        let counted: std::collections::HashMap<u64, u64> = out["alike"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| (x[0].as_u64().unwrap(), x[1].as_u64().unwrap()))
            .collect();
        for (k, v) in views.iter().enumerate() {
            let n = u64::try_from(alike(v)).unwrap();
            assert_eq!(
                counted
                    .get(&u64::try_from(k).unwrap())
                    .copied()
                    .unwrap_or(1),
                n,
                "row {k}"
            );
        }
        assert!(
            counted.values().any(|&n| n > 1),
            "the fixture has alike links"
        );
    }

    /// Bug 0709: a row's identity is its document's place in the corpus and its own among that
    /// document's links, the same in a narrower selection, where neither the row's place nor the
    /// document's place in the answer's table is; a link in a table cell has no block path; a span
    /// after a two-byte character is counted in UTF-16 units; links on two lines are not alike.
    #[test]
    fn a_rows_identity_is_the_same_in_a_narrower_selection() {
        let a = "# A\n\né [x](b.md) [y](b.md)\n\n[r][ref]\n[r][ref]\n\n[ref]: b.md\n";
        let b = "# B\n\n## Part\n\n[a](a.md) [c](a.md#x)\n\n| x |\n|---|\n| [t](a.md) |\n";
        let mut link = Link::new(eess_kernel::Invocation::default());
        two_documents(&mut link, a, b);
        let mut ask = |chain: Value| {
            link.answer(
                &json!({ "op": "judge", "kind": "selectTables", "plan": { "chain": chain } }),
            )
        };
        let ids = |answer: &Value| -> Vec<(u64, String, u64)> {
            let out = &answer["output"];
            out["rows"]
                .as_array()
                .unwrap_or_else(|| panic!("{answer}"))
                .iter()
                .map(|row| {
                    let doc = &out["docs"][usize::try_from(row[1].as_u64().unwrap()).unwrap()];
                    (
                        doc[0].as_u64().unwrap(),
                        doc[1].as_str().unwrap().to_string(),
                        row[0].as_u64().unwrap(),
                    )
                })
                .collect()
        };
        let id = |d: u64, rel: &str, o: u64| (d, rel.to_string(), o);
        let whole = ask(json!([{ "name": "links", "args": [{ "corpus": "c1" }] }]));
        assert_eq!(
            ids(&whole),
            vec![
                id(0, "a.md", 0),
                id(0, "a.md", 1),
                id(0, "a.md", 2),
                id(0, "a.md", 3),
                id(1, "b.md", 0),
                id(1, "b.md", 1),
                id(1, "b.md", 2)
            ]
        );
        let part = ask(json!([{ "name": "links", "args": [{ "corpus": "c1" }] },
            { "name": "that", "args": [] }, { "name": "areInSection", "args": ["Part"] }]));
        assert_eq!(
            ids(&part),
            vec![id(1, "b.md", 0), id(1, "b.md", 1), id(1, "b.md", 2)]
        );
        let out = &whole["output"];
        assert_eq!(
            out["rows"][6][9],
            Value::Null,
            "a table cell's link: no block path"
        );
        assert_eq!(out["sourceEmpty"], json!(false));
        assert_eq!(
            out["rows"][0][6],
            json!(11),
            "after `é`, 2 bytes and 1 UTF-16 unit"
        );
        assert_eq!(out["alike"], json!([]), "[r][ref] on two lines: not alike");
        let none = link.answer(&json!({ "op": "corpus", "id": "c2", "root": "/nowhere",
            "documents": [], "fileIndex": [], "roots": [], "ignore": [], "texts": {} }));
        assert_eq!(none["ok"], true, "{none}");
        let empty = link.answer(
            &json!({ "op": "judge", "kind": "selectTables", "plan": { "chain": [
            { "name": "links", "args": [{ "corpus": "c2" }] }] } }),
        );
        assert_eq!(
            empty["output"]["sourceEmpty"],
            json!(true),
            "a corpus that loaded nothing: {empty}"
        );
    }

    /// Bug 0700: a fragment's anchors are built once per anchor rule and document of a held corpus,
    /// as stock built them, not again for every call that resolves a link into the document.
    #[test]
    fn a_documents_anchors_are_built_once_for_every_call_into_it() {
        let mut link = Link::new(eess_kernel::Invocation::default());
        linked_corpus(&mut link);
        let before = crate::resolve::anchor_sets_built();
        for _ in 0..3 {
            let said = link.answer(&resolve_link("b.md#part"));
            assert_eq!(
                said["output"]["value"]["fragment"]["kind"], "found",
                "{said}"
            );
        }
        assert_eq!(
            crate::resolve::anchor_sets_built() - before,
            1,
            "anchor sets built for three calls"
        );
    }

    /// Finding 5206: what a token eess-md exports says it is, asked outside a rule (`judge` kind
    /// `describe`); each description stock eess 8595143's for the same call.
    #[test]
    fn a_tokens_description_is_the_engines() {
        let (mut held, mut kept) = (HashMap::new(), Kept::new());
        let mut describe = |step: Value, as_: &str| {
            ask(
                json!({ "op": "judge", "kind": "describe", "plan": { "chain": [step], "as": as_ } }),
                &mut held,
                &mut kept,
            )
        };
        let section = |args: Value| json!({ "name": "predicateHaveSection", "from": "@nielspeter/eess-md", "args": args });
        assert_eq!(
            describe(section(json!(["Relations"])), "predicate")["output"]["description"],
            "have section \"Relations\""
        );
        assert_eq!(
            describe(section(json!(["Relations", { "depth": 2 }])), "predicate")["output"]["description"],
            "have section \"Relations\" at depth 2"
        );
        let lifted = json!({ "name": "inDocuments", "from": "@nielspeter/eess-md", "args": [{ "chain": [section(json!(["Verification"]))] }] });
        assert_eq!(
            describe(lifted, "predicate")["output"]["description"],
            "are in documents that have section \"Verification\""
        );
        let unknown = describe(json!({ "name": "noSuchThing", "args": [] }), "predicate");
        assert_eq!(unknown["judged"], false, "{unknown}");
    }

    /// Finding 5205: a step's arguments checked as eess-md checks them when the step is written
    /// (`judge` kind `validate`); each message is stock eess 8595143's for the same call.
    #[test]
    fn a_step_is_refused_at_the_call_as_eess_md_refuses_it() {
        let (mut held, mut kept) = (HashMap::new(), Kept::new());
        let text = "# A\n\nSee `legacy-src/Thing.groovy:1`.\n";
        load_one("/__eess_text_corpus__/v", text, &mut held, &mut kept);
        let step = |name: &str, args: Value| json!({ "name": name, "args": args });
        let mut validate = |chain: Value| {
            ask(
                json!({ "op": "judge", "kind": "validate", "plan": { "chain": chain } }),
                &mut held,
                &mut kept,
            )
        };
        let c = json!({ "corpus": "c1" });
        let re = |source: &str, flags: &str| json!({ "regex": source, "flags": flags });
        let function =
            |id: u64| json!({ "host": id, "as": "function", "description": "", "source": null });
        let refused = |answer: Value| answer["refused"].as_str().map(str::to_string);
        // `docs(c).should().agreeWithPath({ path: /(\d{4})-/, title: /^Note (?<value>\d{4}):/ })`
        assert_eq!(
            refused(validate(json!([step("docs", json!([c])), step("should", json!([])),
                step("agreeWithPath", json!([{ "path": re("(\\d{4})-", ""), "title": re("^Note (?<value>\\d{4}):", "") }]))]))),
            Some("agreeWithPath: path /(\\d{4})-/ has no named group `value`; write the part to compare as (?<value>…)".into())
        );
        // The same with both groups: not refused.
        let fine = validate(json!([
            step("docs", json!([c])),
            step("should", json!([])),
            step(
                "agreeWithPath",
                json!([{ "path": re("(?<value>\\d{4})-", ""), "title": re("^Note (?<value>\\d{4}):", "") }])
            )
        ]));
        assert_eq!(fine["output"]["ok"], true, "{fine}");
        // `sections(c).should().haveTable({ columns: [/x/], section: 'A' })`
        assert_eq!(
            refused(validate(json!([step("sections", json!([c])), step("should", json!([])),
                step("haveTable", json!([{ "columns": [re("x", "")], "section": "A" }]))]))),
            Some("sections().haveTable() takes { columns } only: the sections are the selection, so select them with .that().areNamed(…) instead of passing `section`".into())
        );
        // `sections(c).that().areAtDepth(1.5)`, and `predicateHaveSection('X', { depth: -1 })` alone.
        assert_eq!(
            refused(validate(json!([
                step("sections", json!([c])),
                step("that", json!([])),
                step("areAtDepth", json!([1.5]))
            ]))),
            Some(
                "areAtDepth: depth must be an integer from 1 to 6 (a heading's level), got 1.5"
                    .into()
            )
        );
        assert_eq!(
            refused(validate(json!([step(
                "predicateHaveSection",
                json!(["X", { "depth": -1 }])
            )]))),
            Some(
                "haveSection: depth must be an integer from 1 to 6 (a heading's level), got -1"
                    .into()
            )
        );
        // `mentions(c, { pattern, keepBackticks: false }).should().appearInTheCitedFile()`
        let mentions = step(
            "mentions",
            json!([c, { "pattern": re("`(?<name>\\w+)`(?<path>[\\w./]+)", "g"), "keepBackticks": false }]),
        );
        assert_eq!(
            refused(validate(json!([mentions, step("should", json!([])), step("appearInTheCitedFile", json!([]))]))),
            Some("appearInTheCitedFile() needs the mentions read with inline code's backticks kept: write mentions(corpus, { pattern, keepBackticks: true }). Without it a pattern written with backticks matches nothing, and nothing says which part of a match is code.".into())
        );
        // `….beLinked({ fix })` without a target, its functions the host's.
        let fix = json!({ "records": { "elements": [], "label": "bugs", "identify": function(0) },
            "key": { "mention": function(1), "record": function(2) }, "foreign": re("(?!)", "") });
        assert_eq!(
            refused(validate(json!([
                step(
                    "mentions",
                    json!([c, { "pattern": re("bug (?<n>\\d+)", "g") }])
                ),
                step("should", json!([])),
                step("beLinked", json!([{ "fix": fix }]))
            ]))),
            Some(
                "beLinked: the fix's target must be a function giving a record's path or URL"
                    .into()
            )
        );
        // `pointers(corpusFromText(…)).should().resolve({ externalRoots: ['/tmp'] })`
        assert_eq!(
            refused(validate(json!([step("pointers", json!([c])), step("should", json!([])),
                step("resolve", json!([{ "externalRoots": ["/tmp"] }]))]))),
            Some("pointers().resolve({ externalRoots }) over a corpus built by corpusFromText: external roots are read from the real disk, so the test would ground on one checkout and skip on another. Test external roots with corpus() over a fixture.".into())
        );
    }

    /// Finding 5251: what an entry or a predicate eess-md exports checks of its options when it is
    /// called (`judge` kind `validate`); each message is stock eess 8595143's for the same call
    /// (`.harness-data/s5209/probes/p5209md.mjs`).
    #[test]
    fn an_entry_is_refused_at_the_call_as_eess_md_refuses_it() {
        let (mut held, mut kept) = (HashMap::new(), Kept::new());
        let step = |name: &str, args: Value| json!({ "name": name, "args": args });
        let mut refused = |chain: Value| {
            ask(
                json!({ "op": "judge", "kind": "validate", "plan": { "chain": chain } }),
                &mut held,
                &mut kept,
            )["refused"]
                .as_str()
                .map(str::to_string)
        };
        let c = json!({ "corpus": "c1" });
        let field =
            |region: Value| json!({ "label": "Status", "forms": ["bold"], "region": region });
        let cases = [
            (
                json!([step("taskItems", json!([c, { "marks": { "[": "open" } }]))]),
                "box mark \"[\" can never be read as a mark: a bracket ends the box, and GFM reads whitespace as its own.",
            ),
            (
                json!([step("taskItems", json!([c, { "marks": { "ab": "done" } }]))]),
                "box mark 'ab' is not one grapheme; a mark is the one character a reader sees between the brackets.",
            ),
            (
                json!([step(
                    "mentions",
                    json!([c, { "pattern": { "regex": "x*", "flags": "" } }])
                )]),
                "mentions: the pattern /x*/ matches the empty string, so every position in every document would be a mention. Write a pattern that needs at least one character.",
            ),
            (
                json!([step(
                    "fields",
                    json!([c, field(json!({ "section": "Meta", "depth": 0 }))])
                )]),
                "fields: depth must be an integer from 1 to 6 (a heading's level), got 0",
            ),
            (
                json!([step("predicateHaveField", json!([field(json!("nope"))]))]),
                "predicateHaveField: region must be 'header' or { section, depth? }, got \"nope\"",
            ),
            (
                json!([
                    step("docs", json!([c])),
                    step("that", json!([])),
                    step(
                        "haveField",
                        json!([field(json!({ "section": "M", "depth": 1.5 }))])
                    )
                ]),
                "predicateHaveField: depth must be an integer from 1 to 6 (a heading's level), got 1.5",
            ),
            (
                json!([
                    step("docs", json!([c])),
                    step("should", json!([])),
                    step("haveField", json!([field(json!(7))]))
                ]),
                "haveField: region must be 'header' or { section, depth? }, got 7",
            ),
        ];
        for (chain, message) in cases {
            assert_eq!(refused(chain.clone()).as_deref(), Some(message), "{chain}");
        }
        // The same entries with what eess-md takes: not refused.
        assert_eq!(
            refused(json!([step(
                "taskItems",
                json!([c, { "marks": { "~": "unjudged" } }])
            )])),
            None
        );
        assert_eq!(
            refused(json!([step("fields", json!([c, field(json!("header"))]))])),
            None
        );
    }

    /// Finding 5209: eess-md's functions a caller calls outside a rule, answered by the engine
    /// (`judge` kind `call`) over a corpus it loaded, its documents and trees named by ticket and
    /// index; each answer is stock eess 8595143's for the same call
    /// (`.harness-data/s5209/probes/p5209md.mjs`, the same files).
    #[test]
    fn a_function_called_outside_a_rule_is_answered_by_the_engine() {
        let (mut held, mut kept) = (HashMap::new(), Kept::new());
        let files = [
            (
                "docs/a.md",
                "---\ntitle: A\n---\n# A\n\n**Status:** open\n**Tags:** red, blue\n\n## Meta\n\n| Name | Kind |\n| --- | --- |\n| x | y |\n| z | w |\n\n- [ ] one\n- [x] two\n- [~] three\n\nSee [b](./b.md#install) and [c](./missing.md) and `pathSuffixIndex`.\n\n```mermaid\ngraph TD\n```\n",
            ),
            (
                "docs/b.md",
                "# B\n\n## Install\n\n**State:** Done\n\n```\nunclosed\n",
            ),
            ("docs/c/README.md", "# C\n\n## Install\n"),
            ("src/x.ts", "export const x = 1\n"),
            ("work/0001-x.md", "# X\n\n**State:** Done\n\n- [ ] left\n"),
        ];
        let texts: serde_json::Map<String, Value> = files
            .iter()
            .map(|(p, t)| ((*p).to_string(), json!(t)))
            .collect();
        let docs: Vec<&str> = files
            .iter()
            .map(|(p, _)| *p)
            .filter(|p| p.ends_with(".md"))
            .collect();
        let loaded = ask(
            json!({ "op": "load", "root": "/eess-test-root-p5209", "options": { "roots": docs }, "texts": texts }),
            &mut held,
            &mut kept,
        );
        let ticket = loaded["ticket"]
            .as_u64()
            .unwrap_or_else(|| panic!("{loaded}"));
        let handed = ask(
            json!({ "op": "corpus", "id": "c1", "ticket": ticket }),
            &mut held,
            &mut kept,
        );
        assert_eq!(handed["ok"], true, "{handed}");
        let c = json!({ "corpus": "c1" });
        let doc =
            |i: usize| json!({ "document": { "ticket": ticket, "index": i }, "relPath": docs[i] });
        let tree = |i: usize| json!({ "tree": { "ticket": ticket, "index": i } });
        let mut call = |name: &str, args: Value| {
            let a = ask(
                json!({ "op": "judge", "kind": "call", "plan": { "chain": [{ "name": name, "from": "@nielspeter/eess-md", "args": args }] } }),
                &mut held,
                &mut kept,
            );
            if a["judged"] == false {
                return json!({ "declined": a["reason"] });
            }
            match a["refused"].as_str() {
                Some(m) => json!({ "refused": m }),
                None => a["output"]["value"].clone(),
            }
        };
        let (a, b) = (files[0].1, files[1].1);
        assert_eq!(
            call("findState", json!([b, ["Done", "Open"], tree(1)])),
            json!({ "state": "Done", "raw": "Done", "line": 5 })
        );
        assert_eq!(
            call("findState", json!(["**State:** Maybe\n", ["Done"]])),
            json!({ "raw": "Maybe", "line": 1 })
        );
        assert_eq!(
            call(
                "ledgerStats",
                json!([c, { "states": ["Open", "Done"], "terminalStates": ["Done"] }])
            ),
            json!({ "scanned": 3, "withReadableState": 2, "unreadableState": 0, "doneItems": 2 })
        );
        assert!(
            call("ledgerStats", json!([c, { "states": ["Open"] }]))["refused"]
                .as_str()
                .is_some_and(
                    |m| m.starts_with("ledgerStats was given `states` without `terminalStates`.")
                )
        );
        assert_eq!(
            call(
                "collectTaskItems",
                json!([tree(0), { "source": a, "marks": { "~": "unjudged" } }])
            ),
            json!([{ "mark": " ", "state": "open", "text": "one", "checked": false, "line": 16 },
                { "mark": "x", "state": "done", "text": "two", "checked": true, "line": 17 },
                { "mark": "~", "state": "unjudged", "text": "three", "checked": false, "line": 18 }])
        );
        assert_eq!(
            call(
                "collectTaskItems",
                json!([tree(0), { "source": a, "marks": { "~": "bogus" } }])
            ),
            json!({ "refused": "box mark '~' is declared \"bogus\"; declare it 'open', 'done' or 'unjudged'." })
        );
        assert_eq!(
            call(
                "collectMentions",
                json!([tree(0), { "regex": "`(?<n>\\w+)`", "flags": "g" }, { "keepBackticks": true }])
            ),
            json!({ "mentions": [{ "line": 20, "text": "`pathSuffixIndex`", "groups": { "n": "pathSuffixIndex" }, "inCode": true, "codeGroups": ["n"] }], "unread": [] })
        );
        assert_eq!(
            call(
                "resolveFieldValue",
                json!([doc(0), { "label": "Tags", "forms": ["bold"], "value": { "chain": [{ "name": "untilDelimiter", "args": [[","]] }] } }])
            ),
            json!({ "kind": "value", "values": ["red"], "line": 7, "label": "Tags", "form": "bold", "notes": [] })
        );
        assert_eq!(
            call(
                "resolveFieldValue",
                json!([doc(1), { "label": "Status", "forms": ["bold"], "region": "header" }])
            ),
            json!({ "kind": "absent", "message": "no Status field (read as bold); its labels: State" })
        );
        assert_eq!(
            call(
                "resolveFieldValue",
                json!([doc(0), { "label": "Status", "forms": ["bold"], "region": "footer" }])
            ),
            json!({ "refused": "resolveFieldValue: region must be 'header' or { section, depth? }, got \"footer\"" })
        );
        assert_eq!(call("cleanValue", json!(["  **open**  "])), json!("open"));
        assert_eq!(
            call(
                "cut",
                json!([{ "chain": [{ "name": "untilDelimiter", "args": [["—", ","]] }] }, "red — blue, green"])
            ),
            json!("red")
        );
        assert_eq!(
            call(
                "cut",
                json!([{ "chain": [{ "name": "longestOf", "args": [["Done", "Won't-do", "Done-ish"]] }] }, "Won't-do now"])
            ),
            json!("Won't-do")
        );
        let rows = call(
            "matchTableRows",
            json!([doc(0), { "columns": { "name": { "regex": "Name", "flags": "" }, "kind": { "regex": "Kind", "flags": "" } } }]),
        );
        assert_eq!(rows.as_array().map(Vec::len), Some(2), "{rows}");
        assert_eq!(
            (
                rows[0]["cells"].clone(),
                rows[0]["line"].clone(),
                rows[1]["get"]["kind"].clone()
            ),
            (json!(["x", "y"]), json!(13), json!("w"))
        );
        let link = |url: &str| json!({ "url": url, "external": false, "doc": doc(0) });
        assert_eq!(
            call("resolveLink", json!([link("./b.md#nope"), c])),
            json!({ "kind": "document", "path": "docs/b.md", "fragment": { "kind": "absent", "fragment": "nope", "rule": "GitHub", "nearest": [] },
                "doc": { "$document": "docs/b.md", "file": "/eess-test-root-p5209/docs/b.md", "frozen": false } })
        );
        assert_eq!(
            call("resolveLink", json!([link("./missing.md"), c])),
            json!({ "kind": "missing", "tried": ["docs/missing.md"] })
        );
        assert_eq!(
            call("resolveLink", json!([link("./c#install"), c])),
            json!({ "kind": "directory", "path": "docs/c", "fragment": { "kind": "found" } })
        );
        // A corpus assembled by hand of the loaded one's root, index and documents (finding 5302).
        let index: Vec<&str> = files.iter().map(|(p, _)| *p).collect();
        let all: Vec<Value> = (0..docs.len()).map(doc).collect();
        let hand_built = |root: &str, index: &[&str], documents: &[Value]| json!({ "handBuilt": { "corpus": c, "root": root, "fileIndex": index, "documents": documents } });
        assert_eq!(
            call(
                "resolveLink",
                json!([
                    link("../src/x.ts"),
                    hand_built("/eess-test-root-p5209", &index, &all)
                ])
            ),
            json!({ "kind": "not-in-corpus", "path": "src/x.ts", "reasons": ["not-markdown", "outside-roots"] })
        );
        for (made, why) in [
            (hand_built("/elsewhere", &index, &all), "root"),
            (
                hand_built("/eess-test-root-p5209", &index[1..], &all),
                "file index",
            ),
            (
                hand_built("/eess-test-root-p5209", &index, &all[1..]),
                "documents",
            ),
        ] {
            let a = call("resolveLink", json!([link("../src/x.ts"), made]));
            assert!(
                a["declined"].as_str().is_some_and(|r| r.contains(why)),
                "{a}"
            );
        }
        assert_eq!(
            call(
                "githubAnchors",
                json!(["ids", ["Install", "Install", "A B!"]])
            ),
            json!(["install", "install-1", "a-b"])
        );
        assert_eq!(
            call("githubAnchors", json!(["aliases", "install"])),
            json!(["user-content-install"])
        );
        assert_eq!(
            call("githubAnchors", json!(["keepsHtmlAnchor", "div", "id"])),
            json!(false)
        );
        assert_eq!(
            call(
                "vocabulary",
                json!([c, { "fromHeadings": { "files": "docs/**", "depth": 2 }, "terms": [" extra "] }])
            ),
            json!(["Install", "Meta", "extra"])
        );
        assert_eq!(
            call("proseText", json!([b, "code-blocks"])),
            json!("# B\n\n## Install\n\n**State:** Done\n\n\n\n")
        );
        assert_eq!(
            call("proseText", json!([b, "closed-fences", tree(1)])),
            json!(b)
        );
        assert_eq!(call("unclosedFences", json!([b])), json!([7]));
        assert_eq!(call("unterminatedFence", json!([b, tree(1)])), json!(7));
        assert_eq!(
            call("tagIsLanguage", json!(["Mermaid", "mermaid"])),
            json!(true)
        );
        assert_eq!(
            call("tagIsLanguage", json!([null, "mermaid"])),
            json!(false)
        );
        let have_field = json!({ "chain": [{ "name": "predicateHaveField", "from": "@nielspeter/eess-md", "args": [{ "label": "Status", "forms": ["bold"] }] }] });
        assert_eq!(
            call("testDocument", json!([have_field, c, doc(0)])),
            json!({ "membership": true, "causes": [] })
        );
        assert_eq!(
            call("testDocument", json!([have_field, c, doc(1)])),
            json!({ "membership": false, "causes": [] })
        );
        let parser = |canaries: Value| json!({ "name": "p", "version": "1", "canaries": canaries });
        let invalid = json!([{ "text": "x", "expect": "invalid" }]);
        assert_eq!(
            call(
                "parseCodeBlocks",
                json!([c, { "language": " ", "parser": parser(invalid.clone()) }])
            ),
            json!({ "refused": "parseCodeBlocks: `language` is empty. Name the info-string tag to check, e.g. \"mermaid\"." })
        );
        assert_eq!(
            call(
                "parseCodeBlocks",
                json!([c, { "language": "mermaid", "budget": { "startUpMs": { "$number": "NaN" } }, "parser": parser(invalid.clone()) }])
            ),
            json!({ "refused": "parseCodeBlocks: budget.startUpMs is null; it must be a whole number of milliseconds from 0 to 2147483647." })
        );
        let plan = call(
            "parseCodeBlocks",
            json!([c, { "language": "mermaid", "parser": parser(invalid) }]),
        );
        assert_eq!(
            (plan["texts"].clone(), plan["blocks"].clone()),
            (
                json!(["x", "graph TD"]),
                json!([{ "doc": "docs/a.md", "index": 0, "line": 22 }])
            ),
            "{plan}"
        );
        let read = call(
            "readCodeBlockVerdicts",
            json!([plan, { "kind": "returned", "values": [{ "outcome": "valid" }, { "outcome": "valid" }], "elapsedMs": 1 }]),
        );
        assert_eq!(
            read["summary"],
            "0 of 1 mermaid block checked: p 1 failed — canary 1 was answered wrongly: expected \"invalid\", got \"valid\"; a parser that accepts a block it must reject cannot be trusted to reject a broken one"
        );
        let thrown = call(
            "readCodeBlockVerdicts",
            json!([plan, { "kind": "threw", "error": { "message": "boom", "remedy": "fix it", "blockIndex": 1 } }]),
        );
        assert_eq!(
            thrown["failure"],
            json!({ "cause": "the parser threw at the block at docs/a.md:22: boom", "remedy": "fix it" })
        );
        // A document's tree, the reading eess-md picks: front matter read as such.
        let root = crate::cmd::loaded::read(
            &json!({ "op": "read", "ticket": ticket, "doc": 0, "part": "root" }),
        );
        let kinds: Vec<&str> = root["value"]["children"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|n| n["type"].as_str())
            .collect();
        assert_eq!(
            kinds,
            [
                "yaml",
                "heading",
                "paragraph",
                "heading",
                "table",
                "list",
                "paragraph",
                "code"
            ]
        );
    }

    /// Finding 5940: `inSections(p)` asked outside a rule of an element on a line of a document
    /// (`testInSections`): the answers for every line at once are each line's own call's, a line
    /// past the table is answered alone, and a copy of the document with a `file` of its own is
    /// declined when `p` holds a function the caller wrote (eess-md hands it the copy's sections).
    #[test]
    fn in_sections_of_every_line_at_once_is_each_lines_own_answer() {
        let (mut held, mut kept) = (HashMap::new(), Kept::new());
        let text = "# N\n\n## Received\n\n- [ ] a\n\n### Deeper\n\n- [ ] b\n\n## Other\n\nc\n\n## Received late\n\nd\n";
        let loaded = ask(
            json!({ "op": "load", "root": "/eess-test-root-p5940", "options": { "roots": ["docs/n.md"] }, "texts": { "docs/n.md": text } }),
            &mut held,
            &mut kept,
        );
        let ticket = loaded["ticket"]
            .as_u64()
            .unwrap_or_else(|| panic!("{loaded}"));
        let handed = ask(
            json!({ "op": "corpus", "id": "c1", "ticket": ticket }),
            &mut held,
            &mut kept,
        );
        assert_eq!(handed["ok"], true, "{handed}");
        let md = |name: &str, args: Value| json!({ "chain": [{ "name": name, "from": "@nielspeter/eess-md", "args": args }] });
        let p = json!({ "chain": [{ "name": "and", "from": "@nielspeter/eess", "args": [md("sectionsAtDepth", json!([2])), md("sectionsNamed", json!(["Received"]))] }] });
        let doc = json!({ "document": { "ticket": ticket, "index": 0 }, "relPath": "docs/n.md" });
        let mut call = |args: Value| {
            let a = ask(
                json!({ "op": "judge", "kind": "call", "plan": { "chain": [{ "name": "testInSections", "from": "@nielspeter/eess-md", "args": args }] } }),
                &mut held,
                &mut kept,
            );
            if a["judged"] == false {
                return json!({ "declined": a["reason"] });
            }
            a["output"]["value"].clone()
        };
        let table = call(json!([p, { "corpus": "c1" }, doc, null]))["table"].clone();
        let lines = table["lines"].as_array().cloned().unwrap_or_default();
        assert_eq!(lines.len(), text.split('\n').count(), "{table}");
        let mut held_lines = 0;
        for (line, at) in lines.iter().enumerate() {
            let own = call(json!([p, { "corpus": "c1" }, doc, line]));
            let i = at.as_u64().and_then(|i| usize::try_from(i).ok());
            assert_eq!(
                i.map(|i| table["answers"][i].clone()),
                Some(own.clone()),
                "line {line}"
            );
            held_lines += usize::from(own["membership"] == true);
        }
        assert_eq!(held_lines, 8, "{table}");
        assert_eq!(
            call(json!([p, { "corpus": "c1" }, doc, lines.len() + 3])),
            json!({ "membership": false, "causes": [] })
        );
        let mine = json!({ "host": 1, "description": "mine" });
        let copy = json!({ "document": { "ticket": ticket, "index": 0 }, "relPath": "docs/n.md", "file": "/elsewhere/n.md" });
        assert_eq!(
            call(json!([mine, { "corpus": "c1" }, copy, 3])),
            json!({ "declined": "testInSections(): a hand-written section predicate asked of a copy the caller made of a document" })
        );
        assert_eq!(
            call(json!([p, { "corpus": "c1" }, copy, 3])),
            json!({ "membership": true, "causes": [] })
        );
    }

    /// A corpus handed over with its texts, a rule judged over it whole, a rule holding a function
    /// no stand-in reads declined by that reason, and a corpus the link does not hold declined.
    #[test]
    fn a_rule_is_judged_over_a_corpus_handed_over() {
        let (mut held, mut kept) = (HashMap::new(), Kept::new());
        let text = "# A\n\nSee [b](b.md) and [a](a.md).\n";
        load_one("/__eess_text_corpus__/t", text, &mut held, &mut kept);
        let judged = ask(
            links_rule("c1", json!({ "name": "because", "args": ["t"] })),
            &mut held,
            &mut kept,
        );
        assert_eq!(judged["judged"], true, "{judged}");
        assert_eq!(judged["examined"], 2, "{judged}");
        let findings = judged["findings"].as_array().expect("findings");
        assert_eq!(findings.len(), 1, "{judged}");
        assert_eq!(findings[0]["element"], "a.md → b.md", "{judged}");
        assert_eq!(findings[0]["ruleId"], "t/links");
        let declined = ask(
            links_rule(
                "c1",
                json!({ "name": "satisfy", "args": [{ "opaque": "object with functions",
                    "members": ["test"], "data": { "description": "d" },
                    "sources": { "test": "(l) => l.target.length > 3" } }] }),
            ),
            &mut held,
            &mut kept,
        );
        assert_eq!(declined["judged"], false, "{declined}");
        assert_eq!(
            declined["reason"],
            "a hand-written function whose text is not one of the stand-ins (stays with Node)"
        );
        let unheld = ask(
            links_rule("c9", json!({ "name": "because", "args": ["t"] })),
            &mut held,
            &mut kept,
        );
        assert_eq!(unheld["judged"], false, "{unheld}");
        ask(json!({ "op": "drop", "id": "c1" }), &mut held, &mut kept);
        assert!(held.is_empty());
    }

    /// Two corpora of one text, the second sent it as text after the first took it by hash, hold
    /// one parse (finding 4278): the same text, links and model, and the same judgement.
    #[test]
    fn corpora_of_one_text_share_its_parse() {
        let (mut held, mut kept) = (HashMap::new(), Kept::new());
        let text = "# A\n\nSee [b](b.md) and [a](a.md).\n";
        let p = Parsed::of(text);
        let hash = crate::cmd::documents::text_hash(text);
        kept.keep(hash.clone(), || p);
        let corpus = |id: &str, document: Value| {
            json!({ "op": "corpus", "id": id, "take": true, "root": "/__eess_text_corpus__/s",
                "documents": [document], "fileIndex": ["a.md"], "roots": ["a.md"],
                "ignore": [], "texts": { "a.md": text } })
        };
        let first = ask(
            corpus("c1", json!(["a.md", false, null, hash])),
            &mut held,
            &mut kept,
        );
        assert_eq!(first["ok"], true, "{first}");
        let second = ask(
            corpus("c2", json!(["a.md", false, text])),
            &mut held,
            &mut kept,
        );
        assert_eq!(second["ok"], true, "{second}");
        let (c1, c2) = (&held["c1"].md, &held["c2"].md);
        assert!(std::sync::Arc::ptr_eq(&c1.docs[0].text, &c2.docs[0].text));
        assert!(std::sync::Arc::ptr_eq(&c1.links[0], &c2.links[0]));
        assert!(std::sync::Arc::ptr_eq(&c1.models[0], &c2.models[0]));
        assert!(held["c1"].given.corpus.documents[0].text.is_empty());
        let rule = |id: &str| links_rule(id, json!({ "name": "because", "args": ["t"] }));
        let one = ask(rule("c1"), &mut held, &mut kept);
        let two = ask(rule("c2"), &mut held, &mut kept);
        let mut fresh = (HashMap::new(), Kept::new());
        ask(
            corpus("c3", json!(["a.md", false, text])),
            &mut fresh.0,
            &mut fresh.1,
        );
        let three = ask(rule("c3"), &mut fresh.0, &mut fresh.1);
        let without_ms = |mut v: Value| {
            v.as_object_mut().map(|m| m.remove("ms"));
            v
        };
        assert_eq!(
            without_ms(one.clone()),
            without_ms(three.clone()),
            "{one} {three}"
        );
        assert_eq!(without_ms(two), without_ms(three));
    }

    /// A document named by a hash the link never kept is refused, not judged on nothing.
    #[test]
    fn a_document_by_an_unkept_hash_is_refused() {
        let (mut held, mut kept) = (HashMap::new(), Kept::new());
        let loaded = ask(
            json!({ "op": "corpus", "id": "c1", "root": "/r", "documents": [["a.md", false, null, "00"]],
                "fileIndex": ["a.md"], "roots": ["a.md"], "ignore": [], "texts": null }),
            &mut held,
            &mut kept,
        );
        assert_eq!(loaded["ok"], false, "{loaded}");
        assert!(held.is_empty());
    }

    /// ADR-028 clause 2: a rule handed on before its filters is said with the documents of its corpus that hold a waiver of
    /// it, by the paths its findings name them by, and no document of another rule's: among the rule's members where the
    /// host hands those on unread, beside the receipt where it has them itself. A rule with no id is said with none. A document
    /// that holds nothing the rule examined is said so (clause 7).
    #[test]
    fn a_rule_is_handed_on_with_the_documents_that_hold_a_waiver_of_it() {
        let (mut held, mut kept) = (HashMap::new(), Kept::new());
        let documents = json!([
            ["a.md", false, "# A\n"],
            [
                "b.md",
                false,
                "# B\n\n<!-- eess-exclude t/r: left over -->\n"
            ],
            [
                "c.md",
                false,
                "# C\n\n<!-- eess-exclude t/other: left over -->\n"
            ],
            [
                "done/d.md",
                true,
                "# D\n\n<!-- eess-exclude-start t/r: left over -->\n\n<!-- eess-exclude-end -->\n"
            ],
        ]);
        let texts: Value = documents
            .as_array()
            .into_iter()
            .flatten()
            .map(|d| (d[0].as_str().unwrap_or("").to_string(), d[2].clone()))
            .collect::<serde_json::Map<_, _>>()
            .into();
        let files = json!(["a.md", "b.md", "c.md", "done/d.md"]);
        let mut asked = |request: &Value| {
            answer(
                request,
                &eess_kernel::Invocation::default(),
                (&mut held, &mut Named::default()),
                &mut kept,
                &mut Vec::new(),
                None,
            )
        };
        let loaded = asked(
            &json!({ "op": "corpus", "id": "c1", "root": "/__t__/h", "documents": documents,
            "fileIndex": files, "roots": files, "ignore": [], "texts": texts }),
        );
        assert_eq!(loaded["ok"], true, "{loaded}");
        let mut judged = |how: &str, id: Option<&str>, live: bool| {
            let mut chain = vec![json!({ "name": "docs", "args": [{ "corpus": "c1" }] })];
            if live {
                chain.push(json!({ "name": "that", "args": [] }));
                chain.push(json!({ "name": "areLive", "args": [] }));
            }
            chain.extend([
                json!({ "name": "should", "args": [] }),
                json!({ "name": "haveTitle", "args": [] }),
            ]);
            chain.extend(id.map(|id| json!({ "name": "rule", "args": [{ "id": id }] })));
            let said = asked(
                &json!({ "op": "judge", "kind": "rule", how: true, "plan": { "chain": chain } }),
            );
            assert_eq!(said["judged"], true, "{said}");
            said
        };
        let of_r = json!(["/__t__/h/b.md", "/__t__/h/done/d.md"]);
        let of_live = json!(["/__t__/h/b.md", { "file": "/__t__/h/done/d.md", "examined": false }]);
        for (live, files) in [(false, of_r), (true, of_live)] {
            let context = judged("context", Some("t/r"), live);
            assert_eq!(context["rule"]["waiverFiles"], files);
            assert_eq!(
                judged("unfiltered", Some("t/r"), live)["waiverFiles"],
                files
            );
        }
        assert_eq!(
            judged("unfiltered", Some("t/none"), false)["waiverFiles"],
            json!([])
        );
        assert_eq!(
            judged("unfiltered", None, false)["waiverFiles"],
            Value::Null
        );
    }

    /// A rule holding hand-written functions is judged with a host (decision 4200 item 3): the
    /// engine asks the host to test each document and to evaluate the condition over what it
    /// selected, and reports the host's findings with its own evidence. Without a host the same rule
    /// is declined; a host whose function threw declines it by that reason.
    #[test]
    fn a_hand_written_function_is_evaluated_by_the_host() {
        let (mut held, mut kept) = (HashMap::new(), Kept::new());
        let texts = json!({ "a.md": "# A\n", "b.md": "# B\n" });
        let loaded = ask(
            json!({ "op": "corpus", "id": "c1", "root": "/__eess_text_corpus__/h",
                "documents": [["a.md", false, "# A\n"], ["b.md", false, "# B\n"]],
                "fileIndex": ["a.md", "b.md"], "roots": ["a.md", "b.md"], "ignore": [], "texts": texts }),
            &mut held,
            &mut kept,
        );
        assert_eq!(loaded["ok"], true, "{loaded}");
        let rule = json!({ "op": "judge", "kind": "rule", "unfiltered": true, "plan": { "chain": [
            { "name": "docs", "args": [{ "corpus": "c1" }] },
            { "name": "that", "args": [] },
            { "name": "satisfy", "args": [{ "host": 0, "description": "are not b" }] },
            { "name": "should", "args": [] },
            { "name": "satisfy", "args": [{ "host": 1, "description": "be reviewed" }] },
            { "name": "rule", "args": [{ "id": "t/host" }] },
        ] } });
        let mut calls: Vec<Value> = Vec::new();
        let mut host = |call: &str| -> Result<String, String> {
            let call: Value = serde_json::from_str(call).map_err(|e| e.to_string())?;
            calls.push(call.clone());
            let elements: Vec<&str> = call["elements"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            Ok(match call["call"].as_str() {
                Some("test") => json!({ "values": elements.iter().map(|e| *e != "b.md").collect::<Vec<_>>() }),
                _ => json!({ "violations": elements.iter().map(|e| json!({
                    "rule": call["context"]["rule"], "ruleId": call["context"]["ruleId"],
                    "element": e, "file": format!("/r/{e}"), "line": 1, "message": format!("{e} is not reviewed") })).collect::<Vec<_>>() }),
            }
            .to_string())
        };
        let host = crate::host::Host::new(&mut host);
        let judged = answer(
            &rule,
            &eess_kernel::Invocation::default(),
            (&mut held, &mut Named::default()),
            &mut kept,
            &mut Vec::new(),
            Some(&host),
        );
        assert_eq!(judged["judged"], true, "{judged}");
        assert_eq!(judged["examined"], 1, "{judged}");
        let findings = judged["findings"].as_array().expect("findings");
        assert_eq!(findings.len(), 1, "{judged}");
        assert_eq!(findings[0]["message"], "a.md is not reviewed", "{judged}");
        assert_eq!(findings[0]["ruleId"], "t/host", "{judged}");
        assert_eq!(calls.len(), 2, "{calls:?}");
        assert_eq!(calls[0]["call"], "test");
        assert_eq!(calls[1]["elements"], json!(["a.md"]));
        let declined = ask(rule.clone(), &mut held, &mut kept);
        assert_eq!(declined["judged"], false, "{declined}");
        let mut threw =
            |_: &str| -> Result<String, String> { Ok(json!({ "threw": "boom" }).to_string()) };
        let threw = crate::host::Host::new(&mut threw);
        let refused = answer(
            &rule,
            &eess_kernel::Invocation::default(),
            (&mut held, &mut Named::default()),
            &mut kept,
            &mut Vec::new(),
            Some(&threw),
        );
        assert_eq!(refused["judged"], false, "{refused}");
        assert!(
            refused["reason"]
                .as_str()
                .is_some_and(|r| r.contains("boom")),
            "{refused}"
        );
    }
}
