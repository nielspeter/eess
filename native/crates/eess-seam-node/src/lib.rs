//! eess's native engines for Node. The whole surface is the seam's: `judge(request) -> answer`,
//! `version()`, and an `Engine` handle that keeps loaded projects and corpora between requests;
//! the handle's `judgeTexts(request, texts)` takes the texts of the files a request names beside
//! it (finding 5725). Strings cross the boundary; nothing here reads them (finding 4150). A request
//! a call only reads is taken as the JavaScript string and copied once into UTF-8 the call borrows
//! (napi takes no `&str`); one the call keeps is taken as a `String`.
//!
//! Each judging call has a synchronous form, which `.check()` needs, and an asynchronous one that
//! judges on libuv's thread pool and answers a Promise, so Node's event loop runs meanwhile
//! (finding 4162).
//!
//! What the engines hold for JavaScript (a corpus by its ticket, a handle's projects) is given back
//! when V8 collects what holds it, so V8 is told how much that is (`napi_adjust_external_memory`,
//! after every call): it then collects as the engines' memory grows, not only as its own heap does
//! (finding 4391).
//!
//! `count` and `countDeclined` keep the denominator a proof reads, when core is asked for it
//! (`counts`, finding 5956 step 14).
//!
//! `#[napi]` generates the N-API registration code, which is `unsafe` of napi-derive's, not ours.
pub mod counts;

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use napi::bindgen_prelude::{AsyncTask, Function, ObjectFinalize};
use napi::{Env, JsString, JsStringUtf8, JsValue, Task, ValueType};
use napi_derive::napi;

/// What the engines held when an isolate was last told (`eess_seam::held_bytes`).
static TOLD: AtomicI64 = AtomicI64::new(0);

thread_local! {
    /// What this thread's isolate has been told the engines hold for it: never below nothing.
    static CHARGED: Cell<i64> = const { Cell::new(0) };
}

/// Tells this thread's V8 isolate how much the engines' held memory changed since an isolate was
/// last told. The engines' corpora and projects are the process's, so a change is told to the
/// isolate whose call saw it: what all isolates were told adds up to what is held, except that no
/// isolate is told it holds less than nothing.
fn tell(env: &Env) {
    let now = i64::try_from(eess_seam::held_bytes()).unwrap_or(i64::MAX);
    let change = now - TOLD.swap(now, Ordering::Relaxed);
    let change = CHARGED.with(|charged| {
        let change = change.max(-charged.get());
        charged.set(charged.get() + change);
        change
    });
    if change != 0 {
        // A V8 that cannot be told judges as before; only its collector runs later.
        let _ = env.adjust_external_memory(change);
    }
}

/// A request's text, read once into UTF-8 the call borrows. A value that is not a string is refused
/// as napi refuses one handed for a `String` (`StringExpected`, "Failed to convert JavaScript value
/// `…` into rust type `String`"), the value named by its type, and a number's or a boolean's by
/// its text as well.
fn text_of(request: JsString<'_>) -> napi::Result<JsStringUtf8<'_>> {
    request.into_utf8().map_err(|refused| {
        let value = request.to_unknown();
        let described = match value.get_type() {
            Ok(kind @ (ValueType::Number | ValueType::Boolean)) => value
                .coerce_to_string()
                .and_then(JsString::into_utf8)
                .and_then(|text| Ok(format!("{kind} {} ", text.as_str()?)))
                .unwrap_or_else(|_| kind.to_string()),
            Ok(kind) => kind.to_string(),
            Err(_) => return refused,
        };
        napi::Error::new(
            refused.status,
            format!("Failed to convert JavaScript value `{described}` into rust type `String`"),
        )
    })
}

/// One request on a fresh engine: nothing is kept.
#[napi]
pub fn judge(env: Env, request: JsString<'_>) -> napi::Result<String> {
    let request = text_of(request)?;
    let answer = eess_seam::judge(request.as_str()?);
    tell(&env);
    Ok(answer)
}

/// `judge`, judged off Node's main thread: the answer comes as a Promise.
#[napi(ts_return_type = "Promise<string>")]
pub fn judge_async(request: String) -> AsyncTask<Judging> {
    AsyncTask::new(Judging {
        engine: None,
        request,
    })
}

/// A caller's combination compiled by the kernel for a door (ADR-025 amendment 3): `program` the
/// trees its `and()`, `or()` and `not()` made, `door` what is asked of them, `matcher` whether its
/// leaves are matchers. The answer is the body of `function (L, S, refuse, walks)` returning `run(E)`,
/// or for a partition `[walk, step]` (`undecided::javascript`): the kernel's instruction list as
/// JavaScript, built from numbers only, which core loads once per program and door
/// (`eess_seam::predicates` says the numbers). It reads no file and no
/// environment and holds nothing, so it takes no handle.
#[napi]
pub fn predicates_source(program: &[i32], door: i32, matcher: bool) -> napi::Result<String> {
    eess_seam::predicates::javascript(program, door, matcher)
        .map_err(|why| napi::Error::new(napi::Status::InvalidArg, why))
}

/// `{"binding", "reads", "dialects", "unwinds", "planted"}`: what this library is and which plan
/// formats it reads.
#[napi]
pub fn version() -> String {
    eess_seam::version()
}

/// One request judged on libuv's pool, on a handle or on a fresh engine.
pub struct Judging {
    engine: Option<Arc<eess_seam::Engine>>,
    request: String,
}

impl Task for Judging {
    type Output = String;
    type JsValue = String;

    fn compute(&mut self) -> napi::Result<String> {
        Ok(match &self.engine {
            Some(engine) => engine.judge(&self.request),
            None => eess_seam::judge(&self.request),
        })
    }

    fn resolve(&mut self, env: Env, answer: String) -> napi::Result<String> {
        tell(&env);
        Ok(answer)
    }
}

/// How a handle is made: `new Engine({ threads })`.
#[napi(object)]
pub struct EngineOptions {
    /// How many threads the handle judges on, in a pool of its own. Left out, it judges in the
    /// library's pool of at most two threads, shared by every handle (finding 4286).
    pub threads: Option<i64>,
}

/// A handle: projects and corpora stay loaded between its requests until `clear()` or collection.
/// One request at a time: a call made while another judges waits for it.
#[napi(custom_finalize)]
pub struct Engine {
    /// Shared with the asynchronous calls judging on libuv's pool.
    inner: Arc<eess_seam::Engine>,
}

#[napi]
impl Engine {
    /// `threads`, from 1 to the machine's cores, gives the handle a pool of its own; any other
    /// number throws.
    #[napi(constructor)]
    pub fn new(options: Option<EngineOptions>) -> napi::Result<Self> {
        let inner = match options.and_then(|o| o.threads) {
            None => eess_seam::Engine::new(),
            Some(n) => eess_seam::Engine::with_threads(n)
                .map_err(|why| napi::Error::new(napi::Status::InvalidArg, why))?,
        };
        Ok(Engine {
            inner: Arc::new(inner),
        })
    }

    /// How many threads the handle judges on.
    #[napi(getter)]
    pub fn threads(&self) -> u32 {
        u32::try_from(self.inner.threads()).unwrap_or(u32::MAX)
    }

    #[napi]
    pub fn judge(&self, env: Env, request: JsString<'_>) -> napi::Result<String> {
        let request = text_of(request)?;
        let answer = self.inner.judge(request.as_str()?);
        tell(&env);
        Ok(answer)
    }

    /// `judge`, with the texts of the files the request names handed beside it rather than
    /// written into it (finding 5725): a node's `text` written `{"$text": i}` is `texts[i]`. A text
    /// crosses as a string copied once, where inside the request it was written into the JSON and
    /// read back out. A text that holds half of a surrogate pair alone is written into the request
    /// instead: a string handed here is read as UTF-8, which has no such half.
    #[napi]
    pub fn judge_texts(
        &self,
        env: Env,
        request: JsString<'_>,
        texts: Vec<String>,
    ) -> napi::Result<String> {
        let request = text_of(request)?;
        let answer = self.inner.judge_texts(request.as_str()?, texts);
        tell(&env);
        Ok(answer)
    }

    /// `judge`, judged off Node's main thread: the answer comes as a Promise.
    #[napi(ts_return_type = "Promise<string>")]
    pub fn judge_async(&self, request: String) -> AsyncTask<Judging> {
        AsyncTask::new(Judging {
            engine: Some(Arc::clone(&self.inner)),
            request,
        })
    }

    /// `judge`, with `host(call: string): string` the engine calls back, on this thread, to
    /// evaluate a rule's hand-written functions (decision 4200 item 3). A host that throws is
    /// answered as one that could not answer. A call's text is made JavaScript's and freed before the
    /// host runs: a call carrying views is tens of megabytes (finding 4523).
    #[napi]
    pub fn judge_with(
        &self,
        env: Env,
        request: JsString<'_>,
        host: Function<'_, String, String>,
    ) -> napi::Result<String> {
        let request = text_of(request)?;
        let mut call = |text: String| host.call(text).map_err(|e| e.to_string());
        let answer = self.inner.judge_with(request.as_str()?, &mut call);
        tell(&env);
        Ok(answer)
    }

    /// `judgeWith`, with the texts of the files the request names handed beside it, as
    /// `judgeTexts` takes them (finding 5796): a rule over a project built by hand whose files'
    /// texts it sends, and whose hand-written functions are called back.
    #[napi]
    pub fn judge_texts_with(
        &self,
        env: Env,
        request: JsString<'_>,
        texts: Vec<String>,
        host: Function<'_, String, String>,
    ) -> napi::Result<String> {
        let request = text_of(request)?;
        // The host is the call's to keep while the request is judged.
        let mut call = move |text: String| host.call(text).map_err(|e| e.to_string());
        let answer = self
            .inner
            .judge_texts_with(request.as_str()?, texts, &mut call);
        tell(&env);
        Ok(answer)
    }

    /// Drops what the handle keeps. Throws, dropping nothing, when called by a host function of a
    /// request this handle is judging (finding 5048), where it would wait for itself.
    #[napi]
    pub fn clear(&self, env: Env) -> napi::Result<()> {
        let cleared = self.inner.clear();
        tell(&env);
        cleared.map_err(|why| napi::Error::new(napi::Status::GenericFailure, why))
    }
}

/// A handle V8 collected: what it held goes (unless a call judging on libuv's pool still holds
/// it), and V8 is told.
impl ObjectFinalize for Engine {
    fn finalize(self, env: Env) -> napi::Result<()> {
        drop(self.inner);
        tell(&env);
        Ok(())
    }
}

impl Default for Engine {
    fn default() -> Self {
        Engine {
            inner: Arc::new(eess_seam::Engine::new()),
        }
    }
}
