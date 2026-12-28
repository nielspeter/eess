//! The one seam of eess's native engines for every host language (finding 4150, ADR-025 clause 14).
//!
//! A host calls `judge(request) -> answer`: one JSON text in, one JSON text out. Both are defined by
//! the plan schema `eess-plan/1` (`native/conformance/eess-plan-1.schema.json`, finding 4161). The
//! request is an envelope that names the plan format it is written in (`version`), the dialect, the
//! operation, the working directory (`cwd`, absolute) and, when it matters, the environment (`env`);
//! the rest is that dialect's request as its command line or `serve` link reads it. The engines read
//! neither the process's working directory nor its environment (finding 4153), so a host judges a
//! project anywhere without moving its own.
//!
//! Every answer is one of three shapes, so a host tells them apart without reading a dialect:
//!
//!   {"stdout": "…", "stderr": "…", "exit": 0}   judged: what the command writes on each stream,
//!                                                and how it ends (finding 4178)
//!   {"declined": "<reason>", "detail": "…"}       not judged, by a reason from a closed list
//!   {"fault": "panic", "detail": "…", "at"?: "…"} the engine failed while judging
//!
//! A host hands `stdout` to its caller and writes `stderr` on its own stderr, where the command line
//! would have. A request that names `"framed": true` has a judged answer framed instead (finding
//! 4546): its head `{"stderr": "…", "exit": 0}`, one line break, then `stdout` as the command wrote
//! it, not escaped into a JSON string. A dialect's stdout is itself JSON, so a host then parses it
//! once, where the envelope had it unescaped into a new string and parsed again. A declined or
//! faulted answer is the same either way, and no answer in one JSON line has a line break in it, so
//! the first line break tells a framed answer from any other.
//!
//! A fault is not a decline (ADR-025 clause 5): it is a finding against the engine. A
//! handle that faulted answers every later request with `{"fault": "earlier-panic", …}` until it is
//! dropped, since what it holds may be half-written; [`Handles`] drops it by itself. A caught panic
//! prints nothing (finding 4159).
//!
//! The Node and Python host crates are each a few lines over this crate: neither reads a string, so
//! the two cannot drift. Each dialect's request handling is its engine library's own function, the
//! one its command line and `serve` call (finding 4152): this crate reads the envelope and hands the
//! rest on.
use std::num::NonZeroUsize;
use std::sync::{Mutex, OnceLock};

use serde_json::{Map, Value, json};

// The library allocates on the system allocator, as its host does. mimalloc, the command lines'
// (finding 1701), crashed Node when a second worker thread loaded the library (finding 4276).

mod beside;
pub mod counts;
#[cfg(feature = "crossvalidate")]
mod crossvalidate;
#[cfg(feature = "gherkin")]
mod gherkin;
mod handles;
mod kernel;
#[cfg(feature = "md")]
mod md;
#[cfg(feature = "mermaid")]
mod mermaid;
#[cfg(feature = "planted-panic")]
mod planted;
#[cfg(feature = "py")]
mod py;
mod quiet;
mod relay;
mod trim;
#[cfg(feature = "ts")]
mod ts;

/// A caller's combinations, compiled by the kernel into the instruction list every host runs
/// (ADR-025 amendment 3): Node's `predicatesSource` and Python's `judge_predicates`.
pub use kernel::predicates;

pub use handles::Handles;

/// The plan formats this library reads (ADR-025 clause 3). `eess-plan/0`, the spike's unversioned
/// format, is no longer read: its answers had no place for stderr.
pub const READS: &[&str] = &["eess-plan/1"];

/// The environment variables the engines read (finding 4545), as `version()` names them: a host
/// sends these of its environment and no others, and the seam keeps only these of a request's
/// `env`. The whole environment of an `npm run` (about 90 variables, 7.3 KB) cost every request
/// about 60 µs to write, read and copy. `every_variable_an_engine_reads_is_named` (the seam's
/// tests) reads the engines' sources for each `Invocation::var`, so an engine that reads another
/// fails the build until it is named here.
///
/// The variables that switch the non-vacuity rows' engine mutants on are read only by a library
/// built with `nonvacuity-mutants` (finding 4850), and named only there: the library that ships
/// does not carry them to an engine.
#[cfg(not(feature = "nonvacuity-mutants"))]
pub const ENV_READ: &[&str] = &[
    "CI",
    "EESS_CROSSVAL_ADR_ROOT",
    "EESS_CROSSVAL_GHERKIN_ROOT",
    "EESS_MD_NATIVE_TIMINGS",
    "EESS_MERMAID_PLANS",
    "EESS_TS_NATIVE_WATCH_RUN",
    "FORCE_COLOR",
    "GITHUB_ACTIONS",
    "GITHUB_WORKSPACE",
    "NO_COLOR",
];
/// [`ENV_READ`] of the non-vacuity rows' library: the same, and the two variables that name the
/// engine mutants (`EESS_MD_NATIVE_SABOTAGE`, `EESS_MERMAID_NATIVE_SABOTAGE`).
#[cfg(feature = "nonvacuity-mutants")]
pub const ENV_READ: &[&str] = &[
    "CI",
    "EESS_CROSSVAL_ADR_ROOT",
    "EESS_CROSSVAL_GHERKIN_ROOT",
    "EESS_MD_NATIVE_SABOTAGE",
    "EESS_MD_NATIVE_TIMINGS",
    "EESS_MERMAID_NATIVE_SABOTAGE",
    "EESS_MERMAID_PLANS",
    "EESS_TS_NATIVE_WATCH_RUN",
    "FORCE_COLOR",
    "GITHUB_ACTIONS",
    "GITHUB_WORKSPACE",
    "NO_COLOR",
];

/// How many projects a handle keeps in each of its maps between requests (finding 4164). eess's own
/// two rule files read two tsconfig projects (`tsconfig.build.json`, `tsconfig.json`), held once per
/// rule file: four entries, so a gate's projects all stay warm, while a test suite that reads a
/// fixture project per test keeps only the latest 32. An adopter's suite that judges each rule over
/// its packages in turn reads more than eight projects round and round: the first adopter's
/// `test:arch` (16 projects, its hygiene rules each over 14) read each again for every rule at
/// eight, the earliest-read going first, and reads each once at 32 (finding 4541).
pub const PROJECTS_AT_MOST: usize = 32;

/// What the files eess-ts's calls about their nodes name may weigh on one handle between requests
/// (bug 0703), each at what its readings hold once all are made
/// (`eess_ts_native::called::weight_of`: 40 bytes a byte of its text and path, and 5 kB): 128 MB,
/// about 3 MB of text, eess-ts's own sources (1.1 MB) twice over. A caller who comes back to the
/// files of a project that size finds each kept; one who sweeps a larger project sends each file
/// once a sweep, the earliest-sent going first. Per handle: a host keeps one handle per depth of
/// host calls, and a test runner one set per worker process.
pub const HELD_FILES_AT_MOST: usize = 128 << 20;

/// How many threads a handle judges on unless it asks for another number (finding 4286): two, or
/// one on a machine of one core. On the adopter's shared CI runner, capping at two changed no step's
/// wall or CPU time beyond noise and cut the threads of a process by a third. A property of the
/// library, not read from the environment (ADR-025 clause 15); a host that wants more says so when
/// it makes its handle ([`Engine::with_threads`]).
pub const THREADS: usize = 2;

/// How much text a handle keeps parsed between eess-md `documents` requests (finding 4164): three
/// times eess's own repository's Markdown (19.5 MB), so a gate's corpora find every parse kept.
pub const PARSED_TEXT_AT_MOST: usize = 64 << 20;

/// The reasons a request is declined: a closed list (ADR-025 clause 5), as the schema lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Declined {
    /// The request is not JSON, not an object, or its envelope is not one (`cwd`, `env`).
    NotARequest,
    /// The envelope names no plan format, or one this library does not read.
    PlanVersionNotRead,
    /// The dialect is not built into this library.
    DialectNotInThisBinding,
    /// The dialect does not read this operation, or this shape of it.
    OperationNotRead,
    /// The operation reads files, and the request names no working directory that exists (`cwd`,
    /// absolute): a library has none of its own to fall back on (finding 4153).
    NoWorkingDirectory,
    /// The loaders' own: no library loads on this platform, or the one that loads does not read the
    /// loader's plan format. The library itself never answers it.
    NoBinaryForThisPlatform,
    /// A host function asked the handle that is judging the request it was called from, on the
    /// thread that holds it (finding 5048): waiting for the handle would never end, so the request
    /// is not taken. A host function judges on another handle (eess keeps one per depth of calls);
    /// where the library finds it that handle ([`Handles`]), the request was asked deeper inside
    /// functions than one thread may be.
    HandleAlreadyJudging,
    /// The Python loader's own: this process was forked from one where the library had started its
    /// threads ([`threads_started`]) or was judging, and a fork copies neither. The library itself
    /// never answers it: asked there, it would wait for ever (bug 0887).
    ForkedProcess,
    /// A corpus an eess-md request names by a ticket this process gave another corpus: a rule
    /// written in one process and judged in another (plan 0686, task 82).
    CorpusOfAnotherProcess,
    /// A corpus an eess-md request names by a ticket no corpus has here.
    CorpusReleased,
}

impl Declined {
    pub const ALL: [Declined; 10] = [
        Declined::NotARequest,
        Declined::PlanVersionNotRead,
        Declined::DialectNotInThisBinding,
        Declined::OperationNotRead,
        Declined::NoWorkingDirectory,
        Declined::NoBinaryForThisPlatform,
        Declined::HandleAlreadyJudging,
        Declined::ForkedProcess,
        Declined::CorpusOfAnotherProcess,
        Declined::CorpusReleased,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Declined::NotARequest => "not-a-request",
            Declined::PlanVersionNotRead => "plan-version-not-read",
            Declined::DialectNotInThisBinding => "dialect-not-in-this-binding",
            Declined::OperationNotRead => "operation-not-read",
            Declined::NoWorkingDirectory => "no-working-directory",
            Declined::NoBinaryForThisPlatform => "no-binary-for-this-platform",
            Declined::HandleAlreadyJudging => "handle-already-judging",
            Declined::ForkedProcess => "forked-process",
            Declined::CorpusOfAnotherProcess => "corpus-of-another-process",
            Declined::CorpusReleased => "corpus-released",
        }
    }

    fn answer(self, detail: impl Into<String>) -> String {
        json!({ "declined": self.code(), "detail": detail.into() }).to_string()
    }
}

/// The ways judging fails: a closed list, as the schema lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The engine panicked while judging this request.
    Panic,
    /// The handle panicked on an earlier request and refuses every later one.
    EarlierPanic,
}

impl Fault {
    pub const ALL: [Fault; 2] = [Fault::Panic, Fault::EarlierPanic];

    pub fn code(self) -> &'static str {
        match self {
            Fault::Panic => "panic",
            Fault::EarlierPanic => "earlier-panic",
        }
    }
}

/// A judged answer: what the command writes on stdout and on stderr, and its exit status.
pub(crate) struct Said {
    stdout: String,
    stderr: String,
    exit: i32,
}

impl Said {
    /// What a command that wrote `stdout`, nothing on stderr, and ended well said.
    pub(crate) fn out(stdout: String) -> Said {
        Said {
            stdout,
            stderr: String::new(),
            exit: 0,
        }
    }

    /// What a command said and how it ended.
    #[cfg(any(feature = "ts", feature = "md", feature = "mermaid", test))]
    pub(crate) fn of(stdout: String, stderr: String, exit: i32) -> Said {
        Said {
            stdout,
            stderr,
            exit,
        }
    }

    /// What `program` says when it stops on an error: `<program>: <error>` on stderr, and the
    /// kernel's exit code (`eess_kernel::fail::exit`).
    #[cfg(any(feature = "ts", feature = "mermaid", feature = "crossvalidate"))]
    pub(crate) fn failed(program: &str, stdout: String, stderr: &str, error: &str) -> Said {
        Said {
            stdout,
            stderr: format!("{stderr}{program}: {error}\n"),
            exit: i32::from(eess_kernel::fail::EXIT_CODE),
        }
    }

    /// The answer's text: `{"stdout", "stderr", "exit"}`, or framed, its head, a line break and
    /// `stdout` as it is. Written from the strings themselves, with no JSON value of them made
    /// first (which copied `stdout` once more).
    fn answer(mut self, framed: bool) -> String {
        if framed {
            // The head written before `stdout` in place: a terminal's report is ten megabytes
            // (finding 6184), which a copy would hold twice.
            let mut head = Vec::with_capacity(self.stderr.len() + 48);
            if let Ok(Ok(mut head)) = self.head(&mut head).map(|()| String::from_utf8(head)) {
                head.push('\n');
                let mut text = std::mem::take(&mut self.stdout);
                text.insert_str(0, &head);
                return text;
            }
        } else {
            let mut text = Vec::with_capacity(self.stdout.len() + self.stderr.len() + 48);
            if let Ok(Ok(text)) = self.whole(&mut text).map(|()| String::from_utf8(text)) {
                return text;
            }
        }
        // Neither fails: serde_json writes text into a `Vec` without fail, and what it writes of
        // text is text. Were it to, the value's own writer answers.
        json!({ "stdout": self.stdout, "stderr": self.stderr, "exit": self.exit }).to_string()
    }

    /// `{"stdout":…,"stderr":…,"exit":…}`, as `json!` writes it (`answers_are_written_as_before`).
    fn whole(&self, text: &mut Vec<u8>) -> serde_json::Result<()> {
        text.extend_from_slice(br#"{"stdout":"#);
        serde_json::to_writer(&mut *text, &self.stdout)?;
        text.push(b',');
        self.stderr_and_exit(text)
    }

    /// A framed answer's head: `{"stderr":…,"exit":…}`, one line.
    fn head(&self, text: &mut Vec<u8>) -> serde_json::Result<()> {
        text.push(b'{');
        self.stderr_and_exit(text)
    }

    /// `"stderr":…,"exit":…}`: the members both forms end with, and the closing brace.
    fn stderr_and_exit(&self, text: &mut Vec<u8>) -> serde_json::Result<()> {
        text.extend_from_slice(br#""stderr":"#);
        serde_json::to_writer(&mut *text, &self.stderr)?;
        text.extend_from_slice(br#","exit":"#);
        serde_json::to_writer(&mut *text, &self.exit)?;
        text.push(b'}');
        Ok(())
    }
}

/// The dialects built into this library, by the package each serves.
pub fn dialects() -> Vec<&'static str> {
    // The kernel (`@nielspeter/eess`): every library carries it (finding 4285).
    let mut all = vec!["eess"];
    if cfg!(feature = "ts") {
        all.push("eess-ts");
    }
    if cfg!(feature = "md") {
        all.push("eess-md");
    }
    if cfg!(feature = "mermaid") {
        all.push("eess-mermaid");
    }
    if cfg!(feature = "gherkin") {
        all.push("eess-gherkin");
    }
    if cfg!(feature = "crossvalidate") {
        all.push("eess-crossvalidate");
    }
    if cfg!(feature = "py") {
        all.push("eess-py");
    }
    all
}

/// What this library is and reads: `{"binding", "reads", "dialects", "env", "unwinds", "planted",
/// "mutants"}`. `env` names the environment variables the engines read ([`ENV_READ`]); `unwinds`
/// is false for a library built to abort on a panic (the command lines' profile), which the loaders
/// refuse; `planted` is true only for the panic proof's build, and `mutants` only for the
/// non-vacuity rows' (finding 4850). `binding` is the version of the package the library ships in:
/// `EESS_BINDING_VERSION` when it was built (the binding package's build sets it to its own
/// `package.json` version, so a release moves both; finding 6130), else this crate's.
pub fn version() -> String {
    json!({
        "binding": option_env!("EESS_BINDING_VERSION").unwrap_or(env!("CARGO_PKG_VERSION")),
        "reads": READS,
        "dialects": dialects(),
        "env": ENV_READ,
        "unwinds": cfg!(panic = "unwind"),
        "planted": cfg!(feature = "planted-panic"),
        "mutants": cfg!(feature = "nonvacuity-mutants"),
    })
    .to_string()
}

/// What the engines hold for their hosts now, in bytes, by structure (finding 4391): the parses of
/// every corpus eess-md holds (loaded by ticket, handed over, or kept between `documents` requests)
/// and the projects eess-ts holds for any handle. The process's, not a handle's: both are shared
/// between handles. A host whose collector gives them back (a ticket's, a handle's) tells it this.
pub fn held_bytes() -> u64 {
    let bytes: usize = 0;
    #[cfg(feature = "md")]
    let bytes = bytes + eess_md_native::weight::held();
    #[cfg(feature = "ts")]
    let bytes = bytes + eess_ts_native::loading::held_bytes();
    u64::try_from(bytes).unwrap_or(u64::MAX)
}

/// Whether this library has started threads that stay ([`eess_kernel::pool::started`]): a process
/// forked from this one has none of them, and must ask the library nothing (bug 0887).
pub fn threads_started() -> bool {
    eess_kernel::pool::started()
}

/// How many Python projects this process has read ([`eess_py_native::project::loads`]): for a host's test that one
/// run of its command reads a project once, whichever of its handles read it (bug 1083). No request asks it.
pub fn python_projects_read() -> u64 {
    #[cfg(feature = "py")]
    let read = eess_py_native::project::loads();
    #[cfg(not(feature = "py"))]
    let read = 0;
    read
}

/// What an engine keeps between requests on one handle: loaded projects, held corpora.
#[derive(Default)]
struct Kept {
    #[cfg(feature = "ts")]
    ts: ts::State,
    #[cfg(feature = "md")]
    md: md::State,
    /// eess-py's: the projects its rules read (plan 0686, task 56).
    #[cfg(feature = "py")]
    py: py::State,
    #[cfg(feature = "crossvalidate")]
    crossvalidate: crossvalidate::State,
    /// The run's reporting state (the kernel's module state in JavaScript): not a cache, so
    /// `clear()` keeps it.
    kernel: kernel::State,
    /// The panic that ended this handle: what it said, and where.
    faulted: Option<(String, Option<String>)>,
}

/// A handle: what its requests loaded stays until `clear()` or the handle is dropped, bounded
/// (finding 4164). One request at a time: a second caller waits for the first. Every method takes
/// `&self`, so a host may share one handle between threads (finding 4154).
///
/// A request is judged in a rayon pool of the library's: the one every handle that asked for no
/// number of threads shares, or the one of the number it asked for ([`Engine::with_threads`]),
/// shared by every handle that asked for as many. Never rayon's global pool, whose size is the
/// host's (ADR-025 clause 15). A request with a host ([`Engine::judge_with`]) too: its calls to the
/// host are answered on the calling thread, where the host's functions must run (`relay`, finding
/// 4522). An eess-ts request is judged on the calling thread instead, each of its parallel parts
/// asking the pool for threads by its work (`eess_kernel::pool`, finding 6026); one of eess-md or
/// eess-crossvalidate too, until one of its parts builds the pool (finding 6036).
#[derive(Default)]
pub struct Engine {
    kept: Mutex<Kept>,
    /// The pool of the number of threads the handle asked for, when it asked.
    own: Option<&'static Lazy>,
}

/// A pool of the library's: its number of threads, and the pool, built the first time a request
/// is judged in it or a part of one has work for more than one of its threads (finding 6026), and
/// kept while the library is loaded: a run whose requests are all small starts none.
struct Lazy {
    threads: usize,
    built: OnceLock<Option<rayon::ThreadPool>>,
}

impl Lazy {
    /// The pool, built when first asked, its threads named `eess-judge-<n>` so a process's threads
    /// say whose they are; `None` when it cannot be built: requests are then judged on the calling
    /// thread.
    fn get(&self) -> Option<&rayon::ThreadPool> {
        self.built
            .get_or_init(|| eess_kernel::pool::kept("eess-judge", self.threads))
            .as_ref()
    }
}

impl eess_kernel::pool::Lazy for Lazy {
    fn threads(&self) -> usize {
        self.threads
    }
    fn pool(&self) -> Option<&rayon::ThreadPool> {
        self.get()
    }
}

/// The pool every handle that asked for no number of threads judges in: at most [`THREADS`]
/// threads, so a host that makes many handles (a test runner's worker threads) still runs at most
/// that many.
fn shared_pool() -> &'static Lazy {
    static POOL: OnceLock<&'static Lazy> = OnceLock::new();
    POOL.get_or_init(|| {
        let cores = std::thread::available_parallelism().map_or(1, NonZeroUsize::get);
        pool_of(cores.min(THREADS))
    })
}

/// The pool of `threads` threads: one per number asked for, shared by every handle that asked for
/// that number (finding 6021). Each thread that allocates holds an arena of glibc's of its own, a
/// megabyte or two once a request has run on it: a command line's two handles on pools of their
/// own held 24 judging threads where 12 judge as soon.
fn pool_of(threads: usize) -> &'static Lazy {
    /// Each pool, by its number of threads: kept while the library is loaded.
    static POOLS: Mutex<Vec<&'static Lazy>> = Mutex::new(Vec::new());
    let mut pools = POOLS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(pool) = pools.iter().find(|p| p.threads == threads) {
        return pool;
    }
    let pool: &'static Lazy = Box::leak(Box::new(Lazy {
        threads,
        built: OnceLock::new(),
    }));
    pools.push(pool);
    pool
}

/// A host's answer to a call an engine makes while judging: one JSON text in, one out (decision
/// 4200 item 3, `eess_md_native::host`). An `Err` is a host that could not answer. The text is the
/// host's to keep or drop: an eess-ts call carrying views is tens of megabytes, and is handed on
/// without a copy (finding 4523).
pub type HostFn<'a> = dyn FnMut(String) -> Result<String, String> + 'a;

/// `host` as the engines call it back: a JSON value in, a JSON value out. The call is handed to the
/// host as its text and the answer read back; an answer that is not JSON is one the host could
/// not give.
pub(crate) fn json_host<'h>(
    host: &'h mut HostFn<'_>,
) -> impl FnMut(Value) -> Result<Value, String> + 'h {
    move |call: Value| {
        let said = host(call.to_string())?;
        serde_json::from_str(&said).map_err(|e| format!("the host's answer is not JSON: {e}"))
    }
}

/// One request on a fresh engine: nothing is kept.
pub fn judge(request: &str) -> String {
    Engine::default().judge(request)
}

impl Engine {
    pub fn new() -> Engine {
        Engine::default()
    }

    /// A handle that judges in a pool of `threads` threads, for a host that wants more (or fewer)
    /// than [`THREADS`]: the field `threads` of the host libraries' `Engine` creation. The pool is
    /// the library's for that number, shared by every handle that asks for as many, built when a
    /// request first needs its threads and kept while the library is loaded ([`pool_of`]). Should it
    /// not be built, the handle judges on the calling thread. `Err`, saying why, for a number from
    /// 1 to the machine's cores it is not:
    /// more threads than cores never judge sooner, and a number a host got wrong (a negative one
    /// read as unsigned) would start billions.
    pub fn with_threads(threads: i64) -> Result<Engine, String> {
        let cores = std::thread::available_parallelism().map_or(1, NonZeroUsize::get);
        match usize::try_from(threads) {
            Ok(n) if (1..=cores).contains(&n) => Ok(Engine {
                kept: Mutex::default(),
                own: Some(pool_of(n)),
            }),
            _ => Err(format!(
                "threads is {threads}: a handle judges on 1 to {cores} threads, the machine's cores"
            )),
        }
    }

    /// A fresh handle that judges in this one's pool: it keeps nothing of what this one does.
    pub(crate) fn beside(&self) -> Engine {
        Engine {
            kept: Mutex::default(),
            own: self.own,
        }
    }

    /// Whether it panicked on a request, so that it answers each later one with that panic.
    pub(crate) fn faulted(&self) -> bool {
        self.lock().faulted.is_some()
    }

    /// How many threads this handle judges on: its own pool's, or the library's, built or not.
    pub fn threads(&self) -> usize {
        self.pool().threads
    }

    /// The handle's pool: its own, or the library's shared one only where it has none of its own
    /// (finding 6021).
    fn pool(&self) -> &'static Lazy {
        self.own.unwrap_or_else(shared_pool)
    }

    /// Where a request read is judged: on the calling thread where what it asks is read on one
    /// thread (finding 5686), naming the handle's pool, so that a part it reaches all the same (a
    /// corpus's lazily made parts) asks that pool by its work, never rayon's global pool (finding
    /// 6042); on the calling thread with its parallel parts asking the handle's pool for threads
    /// by their work where it is eess-ts's (findings 5691 and 6026): a token asked of elements,
    /// whose hop to the pool and back cost more than the judging, and every other request, which
    /// starts the pool's threads only where a part has work for them; the same for eess-md's and
    /// eess-crossvalidate's until a part had work for the pool's threads, then in the pool as
    /// before (finding 6036: judged on the calling thread throughout, eess's `check:crossval`
    /// peaked 12 MB higher); handed over by the calling thread where it is eess-py's, whose engine
    /// judges on a thread of its own and never in parallel, so that its calls to a host cross once
    /// ([`relay::judged_on`]); on the calling thread where it is the kernel's, eess-gherkin's or
    /// eess-mermaid's, whose engines never judge in parallel: [`on_one_thread`] knows those that
    /// Node writes by their first bytes, before they are read, and not those that Python's
    /// `json.dumps` does; else in the handle's pool.
    fn place(&self, envelope: &Map<String, Value>) -> Place<'_> {
        if on_one_thread_read(envelope) {
            return Place::HereAsking(self.pool());
        }
        match envelope.get("dialect").and_then(Value::as_str) {
            Some("eess-ts") => Place::HereAsking(self.pool()),
            // Until a part had work for the pool's threads; once built, in it, as before.
            Some("eess-md" | "eess-crossvalidate") => match self.pool().built.get() {
                Some(Some(pool)) => Place::Pool(pool),
                _ => Place::HereAsking(self.pool()),
            },
            Some("eess-py" | "eess" | "eess-gherkin" | "eess-mermaid") => Place::Here,
            _ => self.pool().get().map_or(Place::Here, Place::Pool),
        }
    }

    /// Drops everything the handle keeps (ADR-025 clause 12: `clearRegisteredCaches` clears it too).
    /// A handle that faulted stays faulted. `Err`, and nothing dropped, when asked by a host function
    /// of a request this handle is judging on this thread (finding 5048): what the request reads is
    /// in use until it is answered, and waiting for it would never end.
    pub fn clear(&self) -> Result<(), String> {
        let Some(_judging) = Judging::enter(self) else {
            return Err(REENTERED.to_string());
        };
        let mut kept = self.lock();
        let faulted = kept.faulted.take();
        let run = std::mem::take(&mut kept.kernel);
        *kept = Kept::default();
        kept.faulted = faulted;
        kept.kernel = run;
        // A corpus loaded from now on shares no parse with one loaded before (finding 4882).
        #[cfg(feature = "md")]
        {
            eess_md_native::cmd::loaded::forget();
            eess_md_native::calls::forget_patterns();
        }
        Ok(())
    }

    /// One request, one answer. Never panics, and prints nothing: a panic inside an engine is
    /// caught here and answered as a fault.
    pub fn judge(&self, request: &str) -> String {
        self.judged(request, None, None, Waits::InThePool)
    }

    /// [`Engine::judge`] of a request whose file texts are handed beside its JSON (finding 5725):
    /// a node's `text` written `{"$text": i}` is text `i` of `texts` ([`beside`]). The engines read
    /// the request as if each text were written where it is named.
    pub fn judge_texts(&self, request: &str, texts: Vec<String>) -> String {
        self.judged(request, Some(texts), None, Waits::InThePool)
    }

    /// [`Engine::judge`], with a host the engine calls back to evaluate a rule's hand-written
    /// functions (decision 4200 item 3). The request is judged in the handle's pool and the calls
    /// are made on the calling thread, while the handle is held: a host function may judge on
    /// another handle; one that judges on this one is declined `handle-already-judging` (finding
    /// 5048), where it would wait for itself. [`Handles`] gives it another by itself.
    pub fn judge_with(&self, request: &str, host: &mut HostFn<'_>) -> String {
        self.judged(request, None, Some(host), Waits::InThePool)
    }

    /// [`Engine::judge_with`] of a request whose file texts are handed beside its JSON, as
    /// [`Engine::judge_texts`] takes them (finding 5796): a rule over a project built by hand, its
    /// files' texts sent with it, whose hand-written functions are called back.
    pub fn judge_texts_with(
        &self,
        request: &str,
        texts: Vec<String>,
        host: &mut HostFn<'_>,
    ) -> String {
        self.judged(request, Some(texts), Some(host), Waits::InThePool)
    }

    fn judged(
        &self,
        request: &str,
        texts: Option<Vec<String>>,
        host: Option<&mut HostFn<'_>>,
        waits: Waits,
    ) -> String {
        // Before the lock: this thread may be the one that holds it, inside a host function.
        let Some(_judging) = Judging::enter(self) else {
            return Declined::HandleAlreadyJudging.answer(REENTERED);
        };
        let mut guard = self.lock();
        if let Some((detail, at)) = &guard.faulted {
            return fault(Fault::EarlierPanic, detail, at.as_deref());
        }
        let kept: &mut Kept = &mut guard;
        // The guard runs where the request is judged, so a panic there is known as the seam's.
        let began = std::time::Instant::now();
        let mut resident = trim::resident_kb();
        // What the host freed since the last request ended, where the process grew meanwhile, is
        // given back first (finding 6038).
        if trim::before(trim::last_end(), resident) && trim::give_back() {
            resident = trim::resident_kb();
        }
        // A request whose engine judges on one thread is judged on the calling thread: handing it
        // to the pool and back costs two wake-ups, which a loaded machine delays (finding 4597).
        // Any other is read here, and judged here too where what it asks is read on one thread
        // (finding 5686); else in the pool.
        let judged = if texts.is_none() && on_one_thread(request) {
            quiet::guarded(|| kept.dispatch(request, host))
        } else {
            match quiet::guarded(|| Kept::read_beside(request, texts)) {
                Err(caught) => Err(caught),
                Ok(Read::Answered(answer)) => Ok(answer),
                Ok(Read::Envelope(envelope, carried)) => match self.place(&envelope) {
                    Place::Here => quiet::guarded(|| kept.answer(envelope, carried, None, host)),
                    Place::HereAsking(pool) => {
                        let mut trimmed = host.map(trim::before_large_calls);
                        let host = trimmed.as_mut().map(|h| h as &mut HostFn<'_>);
                        eess_kernel::pool::judging_in(pool, || {
                            quiet::guarded(|| kept.answer(envelope, carried, None, host))
                        })
                    }
                    Place::Pool(pool) => match (host, waits) {
                        (None, _) => pool.install(|| {
                            quiet::guarded(|| kept.answer(envelope, carried, None, None))
                        }),
                        (Some(host), Waits::InThePool) => {
                            relay::judged_in(pool, host, |asked: &mut HostFn<'_>| {
                                quiet::guarded(|| kept.answer(envelope, carried, None, Some(asked)))
                            })
                        }
                        (Some(host), Waits::Apart) => {
                            let pool = self.pool();
                            let thread = std::thread::Builder::new().name("eess-judge".to_owned());
                            relay::judged_on(thread, Some(host), |host| {
                                eess_kernel::pool::judging_in(pool, || {
                                    kept.answer(envelope, carried, None, host)
                                })
                            })
                            .unwrap_or_else(|error| {
                                Ok(Declined::OperationNotRead.answer(format!(
                                    "eess could not start the thread it judges on: {error}"
                                )))
                            })
                        }
                    },
                },
            }
        };
        // What a long request, or one while which the process grew, freed is given back before
        // the host goes on (findings 4863 and 6021).
        let mut now = trim::resident_kb();
        if trim::after(began.elapsed(), resident, now) && trim::give_back() {
            now = trim::resident_kb();
        }
        trim::ended(now);
        match judged {
            Ok(answer) => answer,
            Err(caught) => {
                let answer = fault(Fault::Panic, &caught.detail, caught.at.as_deref());
                guard.faulted = Some((caught.detail, caught.at));
                answer
            }
        }
    }

    /// The handle's state. A panic is caught inside the lock, so it is never poisoned by one; were
    /// it, the state is still the handle's, and `faulted` says what happened to it.
    fn lock(&self) -> std::sync::MutexGuard<'_, Kept> {
        self.kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// What a host function that asks the handle judging it is told (finding 5048).
const REENTERED: &str = "a host function asked the handle that is judging the request it was called from; \
     ask another handle (eess keeps one per depth of host calls)";

std::thread_local! {
    /// The handles this thread holds now, each by its address (finding 5048). A host function runs
    /// on the thread that holds its request's handle (`relay`), so asking that handle again there
    /// would wait on its own lock, which `std::sync::Mutex` leaves unspecified (on Linux it never
    /// returns). Another thread asking it waits its turn, as before.
    static JUDGING: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A handle held by this thread while it judges or clears: released when dropped, also on unwind.
struct Judging(usize);

impl Judging {
    /// `None` when this thread holds `engine` already.
    fn enter(engine: &Engine) -> Option<Judging> {
        let at = std::ptr::from_ref(engine).addr();
        JUDGING.with_borrow_mut(|held| {
            if held.contains(&at) {
                return None;
            }
            held.push(at);
            Some(Judging(at))
        })
    }

    /// How many handles this thread holds: how deep it is inside functions of requests it asked.
    fn depth() -> usize {
        JUDGING.with_borrow(Vec::len)
    }
}

impl Drop for Judging {
    fn drop(&mut self) {
        JUDGING.with_borrow_mut(|held| {
            if let Some(i) = held.iter().rposition(|at| *at == self.0) {
                held.remove(i);
            }
        });
    }
}

/// Whether `request` names a dialect whose engine never judges in parallel (the kernel's,
/// eess-gherkin's, eess-mermaid's: none of them uses the pool) near its start, where the hosts
/// write it (`{"version":…,"dialect":…`). A request that names another, or none there, is judged
/// in the pool, as every request was.
fn on_one_thread(request: &str) -> bool {
    let head = &request.as_bytes()[..request.len().min(96)];
    let has = |needle: &[u8]| head.windows(needle.len()).any(|w| w == needle);
    has(br#""dialect":"eess","#)
        || has(br#""dialect":"eess"}"#)
        || has(br#""dialect":"eess-gherkin""#)
        || has(br#""dialect":"eess-mermaid""#)
}

/// eess-ts's calls that read a file the host sends on one thread (`called::models`, findings 5320
/// and 5630): asked once per file of a project, each is answered on the calling thread, where the
/// hop to the pool and back would cost more than the reading (finding 5686).
const READ_ON_ONE_THREAD: [&str; 5] = [
    "collectCalls",
    "collectJsxElements",
    "collectFunctions",
    "functionFactsOf",
    "functionValuesOf",
];

/// Where a request is judged ([`Engine::place`]).
enum Place<'e> {
    /// On the calling thread.
    Here,
    /// On the calling thread, its parallel parts asking this pool for threads
    /// (`eess_kernel::pool`).
    HereAsking(&'static Lazy),
    /// In this pool, the host's calls answered on the calling thread (`relay`).
    Pool(&'e rayon::ThreadPool),
}

/// Where a request with a host waits for its answers, where the pool is its place ([`Place::Pool`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Waits {
    /// On a thread of the pool, which takes the pool's other requests meanwhile
    /// ([`relay::judged_in`]). One taken so runs on top of the one that waits, which goes on only
    /// when that has ended. eess's Node host asks so: each thread of Node's has handles of its own,
    /// so none waits for another's; a function that itself waits for another worker's rule can still
    /// hang there (bug 0889).
    InThePool,
    /// On a thread of its own, which takes nothing meanwhile, its parallel parts asking the pool for
    /// threads by their work ([`relay::judged_on`]). [`Handles`] asks so: the threads of its host do
    /// wait for each other's handles, and where the holder waits in turn for the request on top of
    /// it, two threads whose functions each judge never end (measured; plan 0686, task 84). Node's
    /// requests stay in the pool: what a thread for each costs there is not measured, and judged
    /// outside it eess's `check:crossval` peaked 12 MB higher (finding 6036).
    Apart,
}

/// eess-md's functions called outside a rule that read one document, one tree or one text on one
/// thread, each answered on the calling thread, where the hop to the pool and back, and a host call
/// relayed across it, cost more than the reading: `resolveLink`, asked once per link (finding
/// 5946), and the rest, asked once per document or field (finding 5992: the second adopter's
/// `eess:check` asks `resolveFieldValue` 1,557 times and `cut` 1,546 times, each hop about 2 ms on a
/// loaded machine). `resolveLinksOf` reads a batch of documents for `resolveLink`'s kept answers (bug
/// 0698), asked a few times a pass, its first batches one or two documents, where a hop to the pool
/// and back cost a batch of one about 64 to 75 µs (spike 0702). `ledgerStats`, `vocabulary` and
/// `parseCodeBlocks` read the whole corpus, in the pool.
const MD_CALLS_ON_ONE_THREAD: [&str; 19] = [
    "cleanValue",
    "collectMentions",
    "collectTaskItems",
    "cut",
    "findState",
    "githubAnchors",
    "matchTableRows",
    "presentExternalRoots",
    "proseText",
    "readCodeBlockVerdicts",
    "resolveFieldValue",
    "resolveLink",
    "resolveLinksOf",
    "tagIsLanguage",
    "testDocument",
    "testInSections",
    "trim",
    "unclosedFences",
    "unterminatedFence",
];

/// Whether a request read is one of eess-ts's calls of [`READ_ON_ONE_THREAD`], or eess-md's: one of
/// its calls of [`MD_CALLS_ON_ONE_THREAD`], or what a builder or token says it is (`describe`) or
/// refuses at the call (`validate`), which read its plan (finding 5992), but over `codeBlocks()`,
/// whose plan names a parse of the corpus.
fn on_one_thread_read(envelope: &Map<String, Value>) -> bool {
    let text = |key: &str| envelope.get(key).and_then(Value::as_str);
    let chain = envelope
        .get("plan")
        .and_then(|p| p.get("chain"))
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let named = |step: &Value, is: &dyn Fn(&str) -> bool| {
        step.get("name").and_then(Value::as_str).is_some_and(is)
    };
    let md = || match (text("kind"), chain) {
        (Some("call"), [step]) => named(step, &|f| MD_CALLS_ON_ONE_THREAD.contains(&f)),
        (Some("describe" | "validate"), [entry, ..]) => named(entry, &|f| f != "codeBlocks"),
        _ => false,
    };
    match text("dialect") {
        Some("eess-ts") => {
            text("op") == Some("call")
                && text("function").is_some_and(|f| READ_ON_ONE_THREAD.contains(&f))
        }
        Some("eess-md") => text("op") == Some("judge") && md(),
        _ => false,
    }
}

/// A request read: its envelope and whether its texts carry stand-ins (finding 5401), or the
/// answer that refuses it.
enum Read {
    Envelope(Map<String, Value>, bool),
    Answered(String),
}

fn fault(fault: Fault, detail: &str, at: Option<&str>) -> String {
    let mut answer = json!({ "fault": fault.code(), "detail": detail });
    if let (Some(at), Value::Object(o)) = (at, &mut answer) {
        o.insert("at".into(), json!(at));
    }
    answer.to_string()
}

impl Kept {
    /// A request answered. One that holds half of a surrogate pair alone, as `JSON.stringify`
    /// writes it (`\udXXX`, which serde_json refuses), is read with each as a stand-in
    /// (`eess_kernel::carried`, finding 5401), answered where its dialect carries such texts, and
    /// its answer written with each as `\udXXX` again, which the host's `JSON.parse` reads back.
    fn dispatch(&mut self, request: &str, host: Option<&mut HostFn<'_>>) -> String {
        // A kernel terminal of many plain findings: its receipt read straight into one (finding 6184).
        if let Some((envelope, receipt)) = kernel::plain_terminal(request) {
            return self.answer(envelope, false, Some(receipt), host);
        }
        // A formatter's call of plain findings: its findings read straight (bug 0710).
        if let Some((envelope, read)) = kernel::plain_formatter_call(request) {
            return self.answer(envelope, false, Some(read), host);
        }
        match Kept::read(request) {
            Read::Answered(answer) => answer,
            Read::Envelope(envelope, carried) => self.answer(envelope, carried, None, host),
        }
    }

    /// [`Kept::read`], then each text handed beside it put where it names it ([`beside`]); a
    /// request that names a text not handed is not a request.
    fn read_beside(request: &str, texts: Option<Vec<String>>) -> Read {
        match (Kept::read(request), texts) {
            (Read::Envelope(mut envelope, carried), Some(texts)) => {
                match beside::put(&mut envelope, texts, carried) {
                    Ok(()) => Read::Envelope(envelope, carried),
                    Err(detail) => Read::Answered(Declined::NotARequest.answer(detail)),
                }
            }
            (read, _) => read,
        }
    }

    /// A request read by serde_json, its texts' lone halves as stand-ins; or its refusal.
    fn read(request: &str) -> Read {
        let carried = match eess_kernel::carried::request(request) {
            Ok(carried) => carried,
            Err(detail) => return Read::Answered(Declined::NotARequest.answer(detail)),
        };
        let (text, carrying) = match &carried {
            None => (request, false),
            Some(read) => (read.as_str(), true),
        };
        let refused = match serde_json::from_str(text) {
            Ok(Value::Object(o)) => return Read::Envelope(o, carrying),
            Ok(_) => Declined::NotARequest.answer("a request that is not an object"),
            Err(e) => Declined::NotARequest.answer(format!("a request that is not JSON: {e}")),
        };
        Read::Answered(if carrying {
            eess_kernel::carried::json_escaped(&refused).into_owned()
        } else {
            refused
        })
    }

    /// A request read answered; `carried`: its texts carry stand-ins, written back in its answer.
    /// `receipt`: the request's receipt, read already ([`kernel::plain_terminal`]).
    fn answer(
        &mut self,
        envelope: Map<String, Value>,
        carried: bool,
        receipt: Option<eess_kernel::collect_result::CollectResult>,
        host: Option<&mut HostFn<'_>>,
    ) -> String {
        let answer = self.dispatch_read(envelope, carried, receipt, host);
        if carried {
            eess_kernel::carried::json_escaped(&answer).into_owned()
        } else {
            answer
        }
    }

    /// [`Kept::answer`] of a request read; `carried`: its texts carry stand-ins.
    fn dispatch_read(
        &mut self,
        envelope: Map<String, Value>,
        carried: bool,
        receipt: Option<eess_kernel::collect_result::CollectResult>,
        host: Option<&mut HostFn<'_>>,
    ) -> String {
        let version = envelope.get("version").and_then(Value::as_str);
        if !version.is_some_and(|v| READS.contains(&v)) {
            return Declined::PlanVersionNotRead.answer(format!(
                "the request is written in {}; this library reads {}",
                version.unwrap_or("no named format"),
                READS.join(", ")
            ));
        }
        let run = match invocation(&envelope) {
            Ok(run) => run,
            Err(detail) => return Declined::NotARequest.answer(detail),
        };
        let framed = match envelope.get("framed") {
            None | Some(Value::Bool(false)) => false,
            Some(Value::Bool(true)) => true,
            Some(_) => return Declined::NotARequest.answer("a framed that is not true or false"),
        };
        // Owned, so the envelope itself can be handed on whole: eess-md's requests carry corpora.
        let text = |key: &str| {
            envelope
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        let (op, dialect) = (text("op"), text("dialect"));
        let op = op.as_str();
        let run = run.as_ref();
        // Only eess-ts's calls carry such texts (finding 5401); any other request that holds one
        // is declined by name (finding 5410).
        if carried && !(dialect == "eess-ts" && op == "call") {
            return Declined::OperationNotRead.answer(format!(
                "{dialect} {op:?}: a request that holds half of a surrogate pair alone, which eess-native carries only in eess-ts's calls (finding 5410)"
            ));
        }
        let answered: Option<Result<Said, Refused>> = match dialect.as_str() {
            "eess" => kernel::answer(op, &envelope, receipt, &mut self.kernel, run, host),
            #[cfg(feature = "ts")]
            "eess-ts" => ts::answer(op, &envelope, &mut self.ts, run, host, carried),
            #[cfg(feature = "md")]
            "eess-md" => md::answer(op, envelope, &mut self.md, run, host),
            #[cfg(feature = "mermaid")]
            "eess-mermaid" => mermaid::answer(op, &envelope, run, host),
            #[cfg(feature = "gherkin")]
            "eess-gherkin" => gherkin::answer(op, &envelope, run, host),
            #[cfg(feature = "crossvalidate")]
            "eess-crossvalidate" => {
                crossvalidate::answer(op, &envelope, &mut self.crossvalidate, run, host)
            }
            #[cfg(feature = "py")]
            "eess-py" => py::answer(op, &envelope, run, host, &mut self.py),
            #[cfg(feature = "planted-panic")]
            "eess-seam" => planted::answer(op),
            _ => {
                return Declined::DialectNotInThisBinding.answer(format!(
                    "{dialect:?}; this library carries {}",
                    dialects().join(", ")
                ));
            }
        };
        match answered {
            None => Declined::OperationNotRead.answer(format!("{dialect} does not read {op:?}")),
            Some(Ok(said)) => said.answer(framed),
            Some(Err(Refused(reason, detail))) => reason.answer(detail),
        }
    }
}

/// Why a dialect's operation was not judged: a reason from the closed list, and its detail.
pub(crate) struct Refused(pub Declined, pub String);

impl From<String> for Refused {
    fn from(detail: String) -> Self {
        Refused(Declined::OperationNotRead, detail)
    }
}

/// The working directory the request names, as `getcwd` would answer it in that directory, and the
/// variables of the environment it gives that an engine reads ([`ENV_READ`]): `None` when it names
/// no directory. `Err`: a `cwd` or `env` that is not one.
fn invocation(envelope: &Map<String, Value>) -> Result<Option<eess_kernel::Invocation>, String> {
    let Some(cwd) = envelope.get("cwd") else {
        return Ok(None);
    };
    let cwd = cwd
        .as_str()
        .filter(|c| c.starts_with('/'))
        .ok_or("a cwd that is not an absolute path")?;
    let Some(real) = resolved(cwd) else {
        return Ok(None);
    };
    let mut run = eess_kernel::Invocation::at(real);
    match envelope.get("env") {
        None | Some(Value::Null) => {}
        Some(Value::Object(vars)) => {
            for (name, value) in vars {
                let value = value
                    .as_str()
                    .ok_or("an env whose values are not all text")?;
                if ENV_READ.contains(&name.as_str()) {
                    run.env.insert(name.clone(), value.to_string());
                }
            }
        }
        Some(_) => return Err("an env that is not an object".to_string()),
    }
    Ok(Some(run))
}

/// The directory `cwd` names, as `getcwd` would answer it there; `None` where it names none.
/// Resolving a path reads each of its folders (`realpath`): it is done again only where `cwd` is
/// another text, or no longer the same directory (its device and inode, read with one `stat`),
/// since the last request (finding 6203: a rule of three findings resolved its folder twice).
fn resolved(cwd: &str) -> Option<String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        static LAST: Mutex<Option<(String, u64, u64, String)>> = Mutex::new(None);
        let here = std::fs::metadata(cwd)
            .ok()
            .filter(std::fs::Metadata::is_dir)?;
        let mut last = LAST
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((text, dev, ino, real)) = last.as_ref()
            && text == cwd
            && *dev == here.dev()
            && *ino == here.ino()
        {
            return Some(real.clone());
        }
        let real = std::fs::canonicalize(cwd).ok()?;
        let found = std::fs::metadata(&real)
            .ok()
            .filter(std::fs::Metadata::is_dir)?;
        let real = real.to_string_lossy().into_owned();
        // Kept only where the folder resolved is the one `cwd` named a moment before.
        *last = (found.dev() == here.dev() && found.ino() == here.ino())
            .then(|| (cwd.to_string(), here.dev(), here.ino(), real.clone()));
        Some(real)
    }
    #[cfg(not(unix))]
    {
        let real = std::fs::canonicalize(cwd).ok()?;
        real.is_dir().then(|| real.to_string_lossy().into_owned())
    }
}

/// `{"op":"rule","cwd","plan","select"?}` of a dialect whose engine judges a rule its host's builder
/// recorded (`answer(request, select, cwd, host)`, eess-gherkin's and eess-mermaid's): the answer
/// line, each function the caller wrote called back on the host (`judge_with`, ADR-025 clause 6).
/// With `"describe": true` it is the builder's `describeRule()`, read off the plan alone
/// (`describe(plan)`, finding 6053): no file is read and nothing is called back.
#[cfg(any(feature = "mermaid", feature = "gherkin"))]
pub(crate) fn recorded_rule(
    request: &Map<String, Value>,
    run: Option<&eess_kernel::Invocation>,
    host: Option<&mut HostFn<'_>>,
    answer: fn(
        &Map<String, Value>,
        bool,
        &str,
        Option<&mut eess_kernel::host_rule::Host<'_>>,
    ) -> Value,
    describe: fn(&Value) -> Value,
) -> Result<Said, Refused> {
    let line = recorded_rule_with(
        request,
        run,
        host,
        |request, select, cwd, host| Ok(answer(request, select, cwd, host)),
        describe,
    )?;
    Ok(Said::out(format!("{line}\n")))
}

/// [`recorded_rule`] for a dialect whose rule can be refused with a word of its own (eess-py's): the
/// answer line is given back as a value.
#[cfg(any(feature = "mermaid", feature = "gherkin", feature = "py"))]
pub(crate) fn recorded_rule_with(
    request: &Map<String, Value>,
    run: Option<&eess_kernel::Invocation>,
    host: Option<&mut HostFn<'_>>,
    answer: impl FnOnce(
        &Map<String, Value>,
        bool,
        &str,
        Option<&mut eess_kernel::host_rule::Host<'_>>,
    ) -> Result<Value, Refused>,
    describe: fn(&Value) -> Value,
) -> Result<Value, Refused> {
    let plan = request.get("plan").unwrap_or(&Value::Null);
    if request.get("describe").and_then(Value::as_bool) == Some(true) {
        return Ok(describe(plan));
    }
    let run = needed(run)?;
    let mut asked = host.map(json_host);
    answer(
        request,
        request.get("select").and_then(Value::as_bool) == Some(true),
        &run.cwd,
        asked
            .as_mut()
            .map(|f| f as &mut eess_kernel::host_rule::Host<'_>),
    )
}

/// The run an operation that reads files needs: a dialect's, or the kernel's own (`applyFixes`), so
/// it is there whichever dialects the library carries (finding 5191).
pub(crate) fn needed(
    run: Option<&eess_kernel::Invocation>,
) -> Result<&eess_kernel::Invocation, Refused> {
    run.ok_or_else(|| {
        Refused(
            Declined::NoWorkingDirectory,
            "the operation reads files, and the request names no working directory that exists (`cwd`, absolute)".to_string(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(answer: &str) -> Value {
        serde_json::from_str(answer).expect("an answer is JSON")
    }

    /// Bug 0710: a formatter's call whose findings are plain is read with them read straight
    /// ([`kernel::plain_formatter_call`]), and answers, whole, as the same request read as a value:
    /// each formatter, a list and a receipt, each argument it reads, its answer beside the line or in
    /// it, framed or not; a request it cannot read is read as a value and refused as before.
    #[test]
    fn a_formatter_call_read_straight_answers_as_read_as_a_value() {
        let findings = [
            r#"{"rule":"r","element":"e","file":"src/a.ts","line":3,"message":"m"}"#,
            r#"{"rule":"r","element":"e","file":"","line":0,"message":"no place"}"#,
            r#"{"rule":"r2","ruleId":"x/y","element":"é😀","file":"/abs/b.ts","line":7,"message":"m \"q\"","because":"b","suggestion":"s","docs":"d","codeFrame":"  1 | a","severity":"warn","relatedFiles":["c.ts"],"measured":2.5,"measuredUnit":"lines","identity":"i"}"#,
        ]
        .join(",");
        let request = |function: &str, args: &str, tail: &str| {
            format!(
                r#"{{"version":"eess-plan/1","dialect":"eess","cwd":"/","env":{{}},"stdoutIsTerminal":false,{tail}"op":"call","function":"{function}","args":{args}}}"#
            )
        };
        let list = format!("[{findings}]");
        let receipt = format!(r#"{{"violations":[{findings}],"evidence":{{"examined":3}}}}"#);
        let mut read = Vec::new();
        for function in [
            "formatViolations",
            "formatViolationsPlain",
            "formatViolationsJson",
            "formatViolationsGitHub",
        ] {
            for first in [&list, &receipt] {
                for rest in [
                    "",
                    r#","why""#,
                    r#","why",{"cwd":"/abs","codeFrames":false}"#,
                    r#",null,[{"rule":"r","subjects":2,"edges":1}]"#,
                    r#","warning""#,
                ] {
                    for tail in ["", r#""beside":true,"#, r#""framed":true,"beside":true,"#] {
                        read.push(request(function, &format!("[{first}{rest}]"), tail));
                    }
                }
            }
        }
        for request in &read {
            assert!(
                kernel::plain_formatter_call(request).is_some(),
                "not read straight: {request}"
            );
        }
        // Read as a value, never straight: findings the host holds a member of or that bypass the
        // filters (answered as before), and arguments that are no list of findings (refused).
        let as_before = [
            request(
                "formatViolationsPlain",
                r#"[[{"rule":"r","element":{"$member":{"held":0}},"file":"","line":0,"message":"m"}]]"#,
                "",
            ),
            request(
                "formatViolationsJson",
                r#"[[{"rule":"r","element":"e","file":"","line":0,"message":"m","bypassFilters":true}]]"#,
                "",
            ),
        ];
        let refused = [
            request("formatViolationsPlain", r#"[{"violations":3}]"#, ""),
            request("formatViolationsPlain", "[null]", ""),
            request("formatViolationsPlain", r#"[{"no":1}]"#, ""),
            request("formatViolationsPlain", r#"[[{"rule":1}]]"#, ""),
            request("formatViolationsPlain", "[]", ""),
        ];
        for request in as_before.iter().chain(&refused) {
            assert!(
                kernel::plain_formatter_call(request).is_none(),
                "read straight: {request}"
            );
        }
        for request in &refused {
            let answer = parsed(&Kept::default().dispatch(request, None));
            assert_eq!(
                answer["declined"], "operation-not-read",
                "{request}: {answer}"
            );
            let detail = answer["detail"].as_str().unwrap_or_default();
            assert!(
                detail.starts_with("formatViolationsPlain: not a list of violations"),
                "{request}: {detail}"
            );
        }
        for request in read.iter().chain(&as_before).chain(&refused) {
            let straight = Kept::default().dispatch(request, None);
            let as_value = match Kept::read(request) {
                Read::Envelope(envelope, carried) => {
                    Kept::default().answer(envelope, carried, None, None)
                }
                Read::Answered(answer) => answer,
            };
            assert_eq!(straight, as_value, "{request}");
        }
    }

    #[test]
    fn a_request_in_a_format_not_read_is_declined_by_that_reason() {
        for request in [
            r#"{"version":"eess-plan/9","dialect":"eess-ts","op":"rule"}"#,
            r#"{"version":"eess-plan/0","dialect":"eess-ts","op":"rule"}"#,
            r#"{"dialect":"eess-ts","op":"rule"}"#,
        ] {
            let a = parsed(&judge(request));
            assert_eq!(a["declined"], "plan-version-not-read", "{a}");
            assert!(
                a["detail"]
                    .as_str()
                    .is_some_and(|d| d.contains("eess-plan/1")),
                "the detail names what is read: {a}"
            );
        }
    }

    #[test]
    fn text_that_is_not_a_request_is_declined() {
        assert_eq!(parsed(&judge("{"))["declined"], "not-a-request");
        assert_eq!(parsed(&judge("[1]"))["declined"], "not-a-request");
    }

    /// A finding the host hands over that holds half of a surrogate pair alone, as `JSON.stringify`
    /// writes it, is answered as stock answers it (`8f51f18aae58c28d`, finding 5401), and an
    /// answer that quotes one writes it back as `\udXXX`; a request elsewhere that holds one is
    /// declined by name, and so is one that also holds a stand-in's character.
    #[cfg(feature = "ts")]
    #[test]
    fn a_call_s_finding_with_half_of_a_surrogate_pair_is_answered() {
        // The call's own answer line: what `stdout` carries.
        let call = |function: &str, args: &str| -> Value {
            let answer = parsed(&judge(&format!(
                r#"{{"version":"eess-plan/1","dialect":"eess-ts","cwd":"/","op":"call","function":"{function}","args":{args}}}"#
            )));
            answer["stdout"].as_str().map_or(answer.clone(), parsed)
        };
        let finding = r#"{"rule":"r","element":"e","file":"/a.ts","line":1,"message":"m \ud800"}"#;
        let a = call("hashViolation", &format!(r#"[{finding},"/"]"#));
        assert_eq!(a["value"], "8f51f18aae58c28d", "{a}");
        // `filterNew` quotes the rule a finding is now reported under, half and all.
        let renamed =
            r#"{"rule":"now \ud800","element":"e","file":"/a.ts","line":1,"message":"m"}"#;
        let subject = call("hashSubject", &format!(r#"[{renamed},"/"]"#))["value"].clone();
        let baseline = json!({ "known": [], "root": "/", "hashVersion": 5, "subjects": [[subject, "old"]], "accepted": [] });
        let a = call("Baseline.filterNew", &format!("[{baseline},[{renamed}]]"))["value"].clone();
        assert_eq!(a["kept"], json!([0]), "{a}");
        let units: Vec<u16> =
            serde_json::from_value(a["meta"][0]["message"]["units"].clone()).unwrap();
        assert!(
            String::from_utf16_lossy(&units).ends_with("\n  was: old\n  now: now \u{FFFD}"),
            "{a}"
        );
        assert_eq!(units.last(), Some(&0xD800));
        // Elsewhere, and beside a stand-in's own character: declined by name.
        let a = parsed(&judge(
            r#"{"version":"eess-plan/1","dialect":"eess-ts","cwd":"/","op":"rule","plan":{"because":"\ud800"}}"#,
        ));
        assert_eq!(a["declined"], "operation-not-read", "{a}");
        assert!(
            a["detail"].as_str().is_some_and(|d| d.contains("5410")),
            "{a}"
        );
        let a = call("hashViolation", &format!("[{finding},\"\u{10D800}\"]"));
        assert_eq!(a["declined"], "not-a-request", "{a}");
        // A call to a function that carries none: declined by name.
        let a = call("createViolation", &format!("[{finding},1]"));
        assert_eq!(a["declined"], "operation-not-read", "{a}");
        assert!(
            a["detail"].as_str().is_some_and(|d| d.contains("5410")),
            "{a}"
        );
    }

    #[test]
    fn an_unknown_dialect_and_operation_are_declined() {
        let a = parsed(&judge(
            r#"{"version":"eess-plan/1","dialect":"eess-go","op":"x"}"#,
        ));
        assert_eq!(a["declined"], "dialect-not-in-this-binding", "{a}");
        let a = parsed(&judge(
            r#"{"version":"eess-plan/1","dialect":"eess-ts","op":"x"}"#,
        ));
        assert_eq!(a["declined"], "operation-not-read", "{a}");
    }

    #[test]
    fn an_operation_that_reads_files_needs_a_working_directory_that_exists() {
        for request in [
            r#"{"version":"eess-plan/1","cwd":"/nowhere-at-all","dialect":"eess-ts","op":"rule"}"#,
            r#"{"version":"eess-plan/1","dialect":"eess-ts","op":"check","plans":[]}"#,
        ] {
            let a = parsed(&judge(request));
            assert_eq!(a["declined"], "no-working-directory", "{a}");
        }
        let a = parsed(&judge(
            r#"{"version":"eess-plan/1","cwd":"here","dialect":"eess-ts","op":"rule"}"#,
        ));
        assert_eq!(a["declined"], "not-a-request", "{a}");
    }

    /// A handle may be moved to, and shared with, another thread: a host can judge off its main
    /// thread, and the Python handle can let the interpreter run meanwhile (finding 4154).
    #[test]
    fn a_handle_can_live_on_any_thread() {
        fn shared<T: Send + Sync>() {}
        shared::<Engine>();
    }

    /// A handle judges on the library's few threads unless it asks; it may ask for 1 to the
    /// machine's cores, and any other number is refused by what it was (finding 4286).
    #[test]
    fn a_handle_judges_on_two_threads_unless_it_asks_for_others() {
        let cores = std::thread::available_parallelism().map_or(1, NonZeroUsize::get);
        assert_eq!(Engine::new().threads(), cores.min(THREADS));
        let cores_i = i64::try_from(cores).unwrap();
        for n in [1, cores_i] {
            let engine = Engine::with_threads(n).unwrap();
            assert_eq!(i64::try_from(engine.threads()).unwrap(), n);
            let a =
                parsed(&engine.judge(r#"{"version":"eess-plan/1","dialect":"eess-go","op":"x"}"#));
            assert_eq!(a["declined"], "dialect-not-in-this-binding", "{a}");
        }
        for n in [0, -1, cores_i + 1, i64::from(u32::MAX)] {
            let refused = Engine::with_threads(n).err().unwrap();
            assert!(
                refused.starts_with(&format!("threads is {n}:")),
                "{refused}"
            );
        }
    }

    /// `describeRule()` of a builder eess-mermaid or eess-gherkin recorded is answered off the plan
    /// alone (finding 6053): with no working directory, and reading no file the plan names.
    #[cfg(all(feature = "mermaid", feature = "gherkin"))]
    #[test]
    fn a_recorded_rule_is_described_off_its_plan_with_no_working_directory() {
        let described = |dialect: &str, head: Value, steps: Value| -> Value {
            let mut chain = vec![head];
            chain.extend(steps.as_array().cloned().unwrap_or_default());
            let request = json!({ "version": "eess-plan/1", "dialect": dialect, "op": "rule", "plan": { "chain": chain }, "describe": true });
            let answer = parsed(&judge(&request.to_string()));
            parsed(answer["stdout"].as_str().unwrap_or_default())
        };
        let a = described(
            "eess-mermaid",
            json!({ "name": "classes", "from": "@nielspeter/eess-mermaid", "args": [{ "chain": [{ "name": "diagram", "args": ["/no/such.mmd"] }] }] }),
            json!([{ "name": "that", "args": [] }, { "name": "areAbstract", "args": [] }, { "name": "should", "args": [] }, { "name": "notExist", "args": [] }, { "name": "rule", "args": [{ "id": "m/x", "imperative": "MUST" }] }]),
        );
        assert_eq!(
            a,
            json!({ "judged": true, "described": { "rule": "that are abstract should not exist", "id": "m/x", "imperative": "MUST" } })
        );
        let a = described(
            "eess-gherkin",
            json!({ "name": "scenarios", "from": "@nielspeter/eess-gherkin", "args": [{ "chain": [{ "name": "features", "args": [{ "cwd": "/no/such", "roots": ["*.feature"] }] }] }] }),
            json!([{ "name": "should", "args": [] }, { "name": "haveUniqueTitles", "args": [] }, { "name": "because", "args": ["r"] }]),
        );
        assert_eq!(
            a,
            json!({ "judged": true, "described": { "rule": "should be unique by title", "because": "r" } })
        );
        let a = described(
            "eess-mermaid",
            json!({ "name": "classes", "from": "@nielspeter/eess-mermaid", "args": [] }),
            json!([{ "name": "nope", "args": [] }]),
        );
        assert_eq!(a["judged"], false, "{a}");
        assert!(
            a["reason"].as_str().is_some_and(|r| r.contains(".nope()")),
            "{a}"
        );
    }

    /// A request of a dialect that never judges in parallel is judged on the calling thread
    /// (finding 4597); any other, or one that names its dialect only past its start, in the pool.
    #[test]
    fn only_a_one_thread_dialect_named_at_the_start_skips_the_pool() {
        for (request, one) in [
            (
                r#"{"version":"eess-plan/1","dialect":"eess","op":"state"}"#,
                true,
            ),
            (
                r#"{"version":"eess-plan/1","dialect":"eess-gherkin","op":"rule"}"#,
                true,
            ),
            (
                r#"{"version":"eess-plan/1","dialect":"eess-mermaid","op":"rule"}"#,
                true,
            ),
            (
                r#"{"version":"eess-plan/1","dialect":"eess-md","op":"judge"}"#,
                false,
            ),
            (
                r#"{"version":"eess-plan/1","dialect":"eess-ts","op":"rule"}"#,
                false,
            ),
            (
                r#"{"version":"eess-plan/1","dialect":"eess-crossvalidate","op":"call"}"#,
                false,
            ),
        ] {
            assert_eq!(on_one_thread(request), one, "{request}");
        }
        let late = format!(
            r#"{{"version":"eess-plan/1","pad":"{}","dialect":"eess"}}"#,
            "x".repeat(100)
        );
        assert!(!on_one_thread(&late), "named past the start: the pool");
    }

    /// Whether `request`, read, is judged on the calling thread ([`on_one_thread_read`]).
    fn judged_here(request: &str) -> bool {
        match Kept::read(request) {
            Read::Envelope(envelope, _) => on_one_thread_read(&envelope),
            Read::Answered(answer) => panic!("not read: {answer}"),
        }
    }

    /// eess-ts's calls that read a file on one thread are judged on the calling thread, once
    /// read (finding 5686); any other call, operation or dialect in the pool.
    #[test]
    fn a_file_s_model_read_is_judged_on_the_calling_thread() {
        for function in READ_ON_ONE_THREAD {
            assert!(judged_here(&format!(
                r#"{{"version":"eess-plan/1","dialect":"eess-ts","cwd":"/","op":"call","function":"{function}","args":[]}}"#
            )));
        }
        for request in [
            r#"{"version":"eess-plan/1","dialect":"eess-ts","op":"call","function":"diskSet"}"#,
            r#"{"version":"eess-plan/1","dialect":"eess-ts","op":"rule","function":"collectCalls"}"#,
            r#"{"version":"eess-plan/1","dialect":"eess-md","op":"call","function":"collectCalls"}"#,
            r#"{"version":"eess-plan/1","dialect":"eess-ts","op":"call","args":[{"function":"collectCalls"}]}"#,
        ] {
            assert!(!judged_here(request), "{request}");
        }
    }

    /// eess-md's functions called outside a rule that read one document or text (`resolveLink`,
    /// finding 5946; the rest, finding 5992) are judged on the calling thread; one that reads the
    /// whole corpus, or a rule, in the pool.
    #[test]
    fn an_md_link_resolved_outside_a_rule_is_judged_on_the_calling_thread() {
        let call = |dialect: &str, kind: &str, name: &str| {
            format!(
                r#"{{"version":"eess-plan/1","dialect":"{dialect}","op":"judge","kind":"{kind}","plan":{{"chain":[{{"name":"{name}","from":"@nielspeter/eess-md","args":[]}}]}}}}"#
            )
        };
        for name in MD_CALLS_ON_ONE_THREAD {
            assert!(judged_here(&call("eess-md", "call", name)), "{name}");
        }
        // What a builder or a token says it is, or refuses at the call, reads its plan (finding
        // 5992); over `codeBlocks()`, a parse of the corpus.
        assert!(judged_here(&call("eess-md", "describe", "docs")));
        assert!(judged_here(&call("eess-md", "validate", "mentions")));
        for request in [
            call("eess-md", "call", "ledgerStats"),
            call("eess-md", "call", "vocabulary"),
            call("eess-md", "call", "parseCodeBlocks"),
            call("eess-md", "describe", "codeBlocks"),
            call("eess-md", "validate", "codeBlocks"),
            call("eess-md", "select", "docs"),
            call("eess-md", "rule", "resolveLink"),
            call("eess-ts", "call", "resolveLink"),
            r#"{"version":"eess-plan/1","dialect":"eess-md","op":"judge","kind":"call","plan":{"chain":[{"name":"resolveLink"},{"name":"resolveLink"}]}}"#.to_string(),
        ] {
            assert!(!judged_here(&request), "{request}");
        }
    }

    /// A request's texts handed beside it are read as if written where it names them (finding
    /// 5725): the same answer, byte for byte; one that names a text not handed is not a request.
    #[test]
    fn texts_handed_beside_a_request_are_read_where_it_names_them() {
        let engine = Engine::new();
        let texts = ["f(1); a.b(c)\n", "const é = g.h(`😀`)\n"];
        let request = |text: &dyn Fn(usize) -> Value| {
            let files: Vec<Value> = (0..texts.len())
                .map(|i| json!({"$node": {"file": format!("/t/{i}.ts"), "text": text(i), "kind": "SourceFile", "start": 0, "end": 1}}))
                .collect();
            json!({"version": "eess-plan/1", "dialect": "eess-ts", "cwd": "/", "op": "call",
                "function": "collectCallsOfFiles", "args": [files]})
            .to_string()
        };
        let inside = engine.judge(&request(&|i| json!(texts[i])));
        let handed: Vec<String> = texts.iter().map(|t| (*t).to_string()).collect();
        let beside = engine.judge_texts(&request(&|i| json!({"$text": i})), handed.clone());
        assert_eq!(beside, inside);
        assert!(
            parsed(&inside)["stdout"]
                .as_str()
                .unwrap()
                .contains("\"h\"")
        );
        let refused = engine.judge_texts(&request(&|i| json!({"$text": i + 1})), handed);
        assert_eq!(parsed(&refused)["declined"], "not-a-request", "{refused}");
        // A dialect judged on the calling thread reads its texts as well.
        let kernel = engine.judge_texts(
            r#"{"version":"eess-plan/1","dialect":"eess","op":"nope"}"#,
            vec![String::new()],
        );
        assert_eq!(
            kernel,
            engine.judge(r#"{"version":"eess-plan/1","dialect":"eess","op":"nope"}"#)
        );
    }

    /// A request of eess-ts is judged on the calling thread, its parallel parts asking the handle's
    /// pool for threads (findings 5691 and 6026), and placing it builds no pool; one of eess-md or
    /// eess-crossvalidate too until a part had work for the pool's threads, then in the pool, as
    /// before (finding 6036); any other dialect's request in the pool, as before.
    #[test]
    fn requests_with_parallel_parts_are_judged_here_asking_the_handle_s_pool() {
        let lone = || Engine {
            kept: Mutex::default(),
            own: Some(Box::leak(Box::new(Lazy {
                threads: 3,
                built: OnceLock::new(),
            }))),
        };
        let place = |engine: &Engine, request: &str| match Kept::read(request) {
            Read::Envelope(envelope, _) => match engine.place(&envelope) {
                Place::Here => "here",
                Place::HereAsking(pool) => {
                    let threads = eess_kernel::pool::judging_in(pool, eess_kernel::pool::threads);
                    assert_eq!(threads, 3, "the handle's pool");
                    "asking"
                }
                Place::Pool(_) => "pool",
            },
            Read::Answered(answer) => panic!("not read: {answer}"),
        };
        let of = |dialect: &str| {
            format!(r#"{{"version":"eess-plan/1","dialect":"{dialect}","cwd":"/","op":"rule"}}"#)
        };
        let engine = lone();
        assert_eq!(
            place(
                &engine,
                r#"{"version":"eess-plan/1","dialect":"eess-ts","cwd":"/","op":"elements","method":"test"}"#
            ),
            "asking"
        );
        for asking in ["eess-ts", "eess-md", "eess-crossvalidate"] {
            assert_eq!(place(&engine, &of(asking)), "asking", "{asking}");
        }
        assert_eq!(
            place(
                &engine,
                r#"{"version":"eess-plan/1","dialect":"eess-md","cwd":"/","op":"judge","kind":"call","plan":{"chain":[{"name":"testDocument","args":[]}]}}"#
            ),
            "asking",
            "read on one thread, naming the pool"
        );
        let judged = engine.judge(&of("eess-ts"));
        assert!(!judged.is_empty());
        assert!(engine.pool().built.get().is_none(), "no thread started");
        // An eess-md corpus and a rule over it: too few documents for two threads start none;
        // enough build the pool, which judges eess-md's and eess-crossvalidate's requests from then.
        let md = |n: usize| {
            let files: Vec<String> = (0..n).map(|i| format!("d{i}.md")).collect();
            let texts: Map<String, Value> = files
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    (
                        f.clone(),
                        json!(format!("# D{i}\n\n[next](d{}.md)\n", i + 1)),
                    )
                })
                .collect();
            let documents: Vec<Value> = files.iter().map(|f| json!([f, false, texts[f]])).collect();
            [
                json!({ "version": "eess-plan/1", "dialect": "eess-md", "cwd": "/", "op": "corpus",
                    "id": "c", "root": "/t", "documents": documents, "fileIndex": files,
                    "roots": files, "ignore": [], "texts": texts })
                .to_string(),
                json!({ "version": "eess-plan/1", "dialect": "eess-md", "cwd": "/", "op": "judge",
                    "kind": "rule", "plan": { "chain": [
                    { "name": "links", "args": [{ "corpus": "c" }] }, { "name": "should", "args": [] },
                    { "name": "resolve", "args": [] }, { "name": "rule", "args": [{ "id": "t/links" }] },
                ] } })
                .to_string(),
            ]
        };
        for (n, built) in [(2 * eess_kernel::pool::PER_THREAD - 1, false), (64, true)] {
            let engine = lone();
            for request in md(n) {
                let answer = parsed(&engine.judge(&request));
                assert!(answer.get("fault").is_none(), "{answer}");
                assert_eq!(answer["exit"], 0, "{n} documents: {answer}");
            }
            assert_eq!(engine.pool().built.get().is_some(), built, "{n} documents");
            let then = if built { "pool" } else { "asking" };
            for dialect in ["eess-md", "eess-crossvalidate"] {
                assert_eq!(
                    place(&engine, &of(dialect)),
                    then,
                    "{n} documents: {dialect}"
                );
            }
            assert_eq!(place(&engine, &of("eess-ts")), "asking", "{n} documents");
        }
        // eess-py's is handed to its own thread from here, and the engines that never judge in
        // parallel judge here: none starts the pool's threads.
        let engine = lone();
        for here in ["eess-py", "eess", "eess-gherkin", "eess-mermaid"] {
            assert_eq!(place(&engine, &of(here)), "here", "{here}");
        }
        assert!(engine.pool().built.get().is_none(), "no thread started");
    }

    #[test]
    fn version_names_the_formats_read() {
        let v = parsed(&version());
        assert_eq!(v["reads"], json!(["eess-plan/1"]));
        assert_eq!(v["env"], json!(ENV_READ));
        assert_eq!(v["unwinds"], true, "tests unwind");
    }

    /// A judged answer is written as `json!` wrote it, byte for byte; framed, it is its head, one
    /// line break and `stdout` as it is (finding 4546). Neither the unframed answer nor the head
    /// has a line break in it, whatever the streams hold.
    #[test]
    fn answers_are_written_as_before_and_framed_as_said() {
        let texts = [
            "",
            "{\"ok\":true,\"value\":\"a \\\"quoted\\\" line\\n\"}\n",
            "two\nlines\r\n\ttabbed \u{0} \u{1f} \u{7f} \u{2028} é 漢 🦀 \\ \"",
        ];
        for stdout in texts {
            for stderr in texts {
                for exit in [0, 1, 2, i32::MAX] {
                    let said = || Said::of(stdout.to_string(), stderr.to_string(), exit);
                    let whole = said().answer(false);
                    assert_eq!(
                        whole,
                        json!({ "stdout": stdout, "stderr": stderr, "exit": exit }).to_string()
                    );
                    assert!(!whole.contains('\n'), "{whole}");
                    let framed = said().answer(true);
                    let (head, rest) = framed.split_once('\n').unwrap();
                    assert_eq!(rest, stdout);
                    assert_eq!(parsed(head), json!({ "stderr": stderr, "exit": exit }));
                }
            }
        }
    }

    /// A working folder is resolved as `getcwd` answers it there, and resolved again where its text
    /// now names another directory: a link moved to another folder, or the folder gone (finding
    /// 6203: it is not resolved again while it names the same directory).
    #[cfg(unix)]
    #[test]
    fn a_working_folder_is_resolved_again_where_it_names_another_directory() {
        let base = std::env::temp_dir().join(format!("eess-seam-resolved-{}", std::process::id()));
        let (a, b, link) = (base.join("a"), base.join("b"), base.join("link"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let real = |p: &std::path::Path| {
            std::fs::canonicalize(p)
                .unwrap()
                .to_string_lossy()
                .into_owned()
        };
        std::os::unix::fs::symlink(&a, &link).unwrap();
        let cwd = link.to_string_lossy().into_owned();
        assert_eq!(resolved(&cwd), Some(real(&a)));
        assert_eq!(
            resolved(&cwd),
            Some(real(&a)),
            "the same directory, as before"
        );
        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink(&b, &link).unwrap();
        assert_eq!(
            resolved(&cwd),
            Some(real(&b)),
            "the link names another folder now"
        );
        std::fs::remove_file(&link).unwrap();
        assert_eq!(resolved(&cwd), None, "the folder it named is gone");
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_framed_that_is_not_true_or_false_is_not_a_request() {
        let a = parsed(&judge(
            r#"{"version":"eess-plan/1","dialect":"eess-md","op":"drop","id":"x","framed":"yes"}"#,
        ));
        assert_eq!(a["declined"], "not-a-request", "{a}");
        // `false` is no framing; `true` frames a judged answer, and a decline is one line either way.
        let plain = judge(r#"{"version":"eess-plan/1","dialect":"eess-md","op":"drop","id":"x"}"#);
        let unframed = judge(
            r#"{"version":"eess-plan/1","dialect":"eess-md","op":"drop","id":"x","framed":false}"#,
        );
        assert_eq!(plain, unframed);
        let framed = judge(
            r#"{"version":"eess-plan/1","dialect":"eess-md","op":"drop","id":"x","framed":true}"#,
        );
        assert_eq!(
            framed,
            format!(
                "{{\"stderr\":\"\",\"exit\":0}}\n{}",
                parsed(&plain)["stdout"].as_str().unwrap()
            )
        );
        let declined = r#"{"version":"eess-plan/1","dialect":"eess-go","op":"x","framed":true}"#;
        assert!(!judge(declined).contains('\n'));
    }

    /// A request's run keeps the variables an engine reads and no others (finding 4545); a value
    /// that is not text is still refused, read or not.
    #[test]
    fn a_run_keeps_only_the_variables_an_engine_reads() {
        let cwd = std::env::temp_dir().to_string_lossy().into_owned();
        let envelope = |env: Value| {
            json!({ "cwd": cwd, "env": env })
                .as_object()
                .unwrap()
                .clone()
        };
        let run = invocation(&envelope(
            json!({ "NO_COLOR": "1", "CI": "true", "PATH": "/bin", "HOME": "/h" }),
        ))
        .unwrap()
        .unwrap();
        assert_eq!(
            run.env.keys().map(String::as_str).collect::<Vec<_>>(),
            ["CI", "NO_COLOR"]
        );
        assert!(invocation(&envelope(json!({ "PATH": 1 }))).is_err());
        let mut sorted = ENV_READ.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted, ENV_READ, "named once each, in order");
    }
}
