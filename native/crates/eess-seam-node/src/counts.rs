//! The denominator, counted in the library (finding 5956, step 14, decision D1): core calls
//! `count(kind, what)` and `countDeclined(dialect, reason, detail)` only when `EESS_NATIVE_COUNTS=1`
//! (read at its environment boundary: the library reads no environment), so a run that does not ask
//! calls neither. Each count rewrites the count file in place (finding 4597: opened once, so the last
//! count is never lost): `node_modules/.eess-native/<pid>-<thread>.json` under the working
//! directory, `thread` being `worker_threads`' `threadId` (finding 4880 names its readers). Each
//! JavaScript thread has its own isolate on its own OS thread, so its counts are this thread's.
//!
//! The first count of any kind but `host` also has the file written once more when the process
//! exits (`process.on('exit')`), as core's did: a run that counted where its working directory could
//! hold no `node_modules` (the md host replay counts in `/`) writes it there, back in its own.
//!
//! A count file that cannot be written is a measurement lost, never a reason to stop the run: the
//! write's errors are dropped, as core's were.
use std::cell::RefCell;
use std::fs::{self, File};
use std::io::{Seek, SeekFrom, Write};

use eess_seam::counts::{Counts, Kind, Units};
use napi::bindgen_prelude::{Array, FnArgs, Function, JsObjectValue, Object, Unknown};
use napi::{Env, JsString, JsValue, ValueType};
use napi_derive::napi;

/// This thread's counts, and its count file once it is open.
#[derive(Default)]
struct Counted {
    counts: Counts,
    file: Option<(File, i64)>,
    /// Whether the file is written again at exit.
    armed: bool,
}

thread_local! {
    /// Mutable per-thread state behind a shared `thread_local`: a `RefCell`, borrowed only inside
    /// one count, which calls no JavaScript while it holds it.
    static COUNTED: RefCell<Counted> = RefCell::new(Counted::default());
}

/// A value's text, as JavaScript's template literal makes it (`ToString`), in UTF-16 units: napi's
/// units end with the NUL it writes after them, which is not the text's.
fn units(value: Unknown<'_>) -> napi::Result<Units> {
    let text = value.coerce_to_string()?.into_utf16()?;
    let units = text.as_slice();
    Ok(units.split_last().map_or(units, |(_, text)| text).to_vec())
}

/// One more of `what`, of `kind` (`judged`: a rule its dialect's tally judged; `javascript`, `host`,
/// `reported`).
#[napi]
pub fn count(env: Env, kind: JsString<'_>, what: Unknown<'_>) -> napi::Result<()> {
    let kind = kind.into_utf8()?;
    let kind = kind.as_str()?;
    let kind = Kind::named(kind)
        .ok_or_else(|| napi::Error::new(napi::Status::InvalidArg, format!("no count {kind}")))?;
    let what = units(what)?;
    COUNTED.with(|c| c.borrow_mut().counts.count(kind, &what));
    written(&env, kind != Kind::Host);
    Ok(())
}

/// A rule `dialect`'s tally declined, by `reason` and the first line of `detail`.
#[napi]
pub fn count_declined(
    env: Env,
    dialect: Unknown<'_>,
    reason: Unknown<'_>,
    detail: Unknown<'_>,
) -> napi::Result<()> {
    let (dialect, reason, detail) = (units(dialect)?, units(reason)?, units(detail)?);
    COUNTED.with(|c| c.borrow_mut().counts.declined(&dialect, &reason, &detail));
    written(&env, true);
    Ok(())
}

/// The count file brought up to date, and with `arm`, written again at exit; what it could not write
/// is dropped.
fn written(env: &Env, arm: bool) {
    let Ok(process) = env
        .get_global()
        .and_then(|g| g.get_named_property::<Object<'_>>("process"))
    else {
        return;
    };
    if arm && !COUNTED.with(|c| c.borrow().armed) && at_exit(env, &process).is_ok() {
        COUNTED.with(|c| c.borrow_mut().armed = true);
    }
    let argv = argv(&process).unwrap_or_default();
    let opened = COUNTED.with(|c| c.borrow().file.is_some());
    let thread = if opened { 0 } else { thread_id(&process) };
    COUNTED.with(|c| {
        let mut c = c.borrow_mut();
        let Counted { counts, file, .. } = &mut *c;
        if file.is_none() {
            *file = open(thread).ok().map(|f| (f, thread));
        }
        if let Some((f, thread)) = file.as_mut() {
            let text = counts.written(std::process::id(), *thread, &argv);
            let _ = rewrite(f, text.as_bytes());
        }
    });
}

/// `process.on('exit', …)`: the count file written once more when the process exits.
fn at_exit(env: &Env, process: &Object<'_>) -> napi::Result<()> {
    let listener = env.create_function_from_closure::<(), (), _>("eessNativeCounts", |ctx| {
        written(ctx.env, false);
        Ok(())
    })?;
    // Bound, then called: a call clears what JavaScript threw, so a count never throws into eess.
    let on = process
        .get_named_property::<Function<'_, FnArgs<(String, Function<'_, (), ()>)>, Unknown<'_>>>(
            "on",
        )?;
    on.bind(process)?
        .call(FnArgs::from(("exit".to_owned(), listener)))?;
    Ok(())
}

/// `process.argv.slice(1)`.
fn argv(process: &Object<'_>) -> napi::Result<Vec<Units>> {
    let argv = process.get_named_property::<Array<'_>>("argv")?;
    (1..argv.len())
        .filter_map(|i| argv.get::<Unknown<'_>>(i).transpose())
        .map(|v| v.and_then(units))
        .collect()
}

/// `worker_threads`' `threadId`, read through `process.getBuiltinModule` (no module is loaded by a
/// process that counts nothing, finding 5161); 0 where it cannot be read.
fn thread_id(process: &Object<'_>) -> i64 {
    let read = || -> napi::Result<i64> {
        let get =
            process.get_named_property::<Function<'_, String, Object<'_>>>("getBuiltinModule")?;
        let id = get
            .call("node:worker_threads".to_owned())?
            .get_named_property::<Unknown<'_>>("threadId")?;
        if id.get_type()? == ValueType::Number {
            id.coerce_to_number()?.get_int64()
        } else {
            Ok(0)
        }
    };
    read().unwrap_or(0)
}

/// The count file, made with its folder: `<cwd>/node_modules/.eess-native/<pid>-<thread>.json`.
fn open(thread: i64) -> std::io::Result<File> {
    let dir = std::env::current_dir()?
        .join("node_modules")
        .join(".eess-native");
    fs::create_dir_all(&dir)?;
    File::create(dir.join(format!("{}-{thread}.json", std::process::id())))
}

/// The file's whole text replaced by `text`, in place.
fn rewrite(file: &mut File, text: &[u8]) -> std::io::Result<()> {
    file.seek(SeekFrom::Start(0))?;
    file.write_all(text)?;
    file.set_len(u64::try_from(text.len()).unwrap_or(u64::MAX))
}
