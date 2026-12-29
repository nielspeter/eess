//! A rule's project, read from its project key in a run's working directory: what `serve`, `check`
//! and `doctor` share (finding 4152). A relative tsconfig path is read from the run's working
//! directory, never the process's (finding 4153). Every path a project's read touches is asked
//! through its door ([`crate::disk`], bug 0716).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError, Weak};

use serde_json::Value;

use crate::disk::Fingerprint;
use crate::{project, reader, tsconfig, unused};

/// A project's unused exports, by file: each `(name, line)`.
pub type Unused = HashMap<String, Vec<(String, u32)>>;

/// `path` read from the working directory `cwd`: itself when absolute.
pub fn absolute(cwd: &str, path: &str) -> String {
    std::path::Path::new(cwd)
        .join(path)
        .to_string_lossy()
        .into_owned()
}

/// The tsconfigs a rule's key names, read from `cwd`, and whether it is a `workspace([…])`;
/// `None` for a rule that reads no project.
fn configs_of(key: &Value, cwd: &str) -> Result<Option<(Vec<tsconfig::Config>, bool)>, String> {
    let Some((paths, workspace)) = tsconfigs_of(key, cwd)? else {
        return Ok(None);
    };
    let configs: Vec<tsconfig::Config> = paths
        .iter()
        .map(|p| {
            #[expect(
                clippy::disallowed_methods,
                reason = "a project a rule reads for its matchers, which nothing keeps after the rule"
            )]
            tsconfig::read(p)
        })
        .collect::<Result<_, _>>()?;
    Ok(Some((configs, workspace)))
}

/// The paths of the tsconfigs a rule's key names, from `cwd` (a workspace's sorted), and whether
/// it is a `workspace([…])`, none of them read; `None` for a rule that reads no project.
pub fn tsconfigs_of(key: &Value, cwd: &str) -> Result<Option<(Vec<String>, bool)>, String> {
    if key.is_null() {
        return Ok(None);
    }
    let step = &key["chain"][0];
    let workspace = step["name"] == "workspace";
    let mut paths: Vec<String> = if workspace {
        step["args"][0]
            .as_array()
            .ok_or("a workspace() call with no list of tsconfig paths")?
            .iter()
            .filter_map(|v| v.as_str())
            .map(|p| absolute(cwd, p))
            .collect()
    } else {
        vec![absolute(
            cwd,
            step["args"][0]
                .as_str()
                .ok_or("a project() call with no tsconfig path")?,
        )]
    };
    // eess-ts's `workspace()` throws on a list with no tsconfig path (`ArchConfigError`); a
    // project is read from its first tsconfig, so none is refused by name (finding 5021).
    if paths.is_empty() {
        return Err("a workspace() call with no tsconfig path".to_string());
    }
    if workspace {
        paths.sort();
    }
    Ok(Some((paths, workspace)))
}

/// The project a rule's key names (`project(…)` or `workspace([…])`), read for what `matchers`
/// match, its tsconfig paths read from `cwd`.
pub fn load(
    key: &Value,
    matchers: &reader::Matchers,
    cwd: &str,
) -> Result<project::Project, String> {
    if let Some(held) = key.get("held") {
        return crate::held::load(held);
    }
    match configs_of(key, cwd)? {
        // A rule that reads no project (`schemaFromSDL()`, key `null`) is judged against none.
        None => Ok(crate::graphql::no_project()),
        #[expect(
            clippy::disallowed_methods,
            reason = "a project a rule reads for its matchers, which nothing keeps after the rule"
        )]
        Some((configs, workspace)) => project::load(&configs, workspace, matchers),
    }
}

/// [`load`], with what its read depended on: `None` for a project the host holds (its texts never
/// change) or none at all. A handle that keeps it across requests uses it only while it holds
/// ([`Holding`], bug 0720).
pub fn load_held(
    key: &Value,
    matchers: &reader::Matchers,
    cwd: &str,
) -> Result<Holding<project::Project>, String> {
    if key.get("held").is_some() {
        return load(key, matchers, cwd).map(Holding::unchanging);
    }
    match tsconfigs_of(key, cwd)? {
        None => Ok(Holding::unchanging(crate::graphql::no_project())),
        Some((tsconfigs, workspace)) => {
            let (read, fingerprint) = read(&tsconfigs, workspace, matchers)?;
            Ok(Holding::read(read, fingerprint))
        }
    }
}

/// [`shared`], with what its read depended on ([`load_held`]).
pub fn shared_held(key: &Value, cwd: &str) -> Result<Holding<Arc<project::Project>>, String> {
    if key.get("held").is_some() {
        return shared(key, cwd).map(Holding::unchanging);
    }
    match tsconfigs_of(key, cwd)? {
        None => Ok(Holding::unchanging(Arc::new(crate::graphql::no_project()))),
        Some((tsconfigs, workspace)) => {
            let (read, fingerprint) = shared_read(tsconfigs, workspace)?;
            Ok(Holding::read(read, fingerprint))
        }
    }
}

/// A read a handle keeps across requests (a link's projects, a preset's discovery, a check run's
/// projects, eess-crossvalidate's), with what it depended on: handed out again only while it holds,
/// otherwise read again (bug 0720).
pub struct Holding<T> {
    pub read: T,
    fingerprint: Option<Arc<Fingerprint>>,
}

impl<T> Holding<T> {
    /// A read of the disk, kept while `fingerprint` holds.
    pub fn read(read: T, fingerprint: Arc<Fingerprint>) -> Holding<T> {
        Holding {
            read,
            fingerprint: Some(fingerprint),
        }
    }

    /// A read of texts that never change (a project the host holds), or of nothing.
    pub fn unchanging(read: T) -> Holding<T> {
        Holding {
            read,
            fingerprint: None,
        }
    }

    /// Whether the read still holds.
    pub fn holds(&self) -> bool {
        self.fingerprint.as_ref().is_none_or(|f| f.holds())
    }

    /// The read, and what it depended on apart: for a handle whose map keeps the read itself.
    pub fn split(self) -> (T, Holding<()>) {
        (
            self.read,
            Holding {
                read: (),
                fingerprint: self.fingerprint,
            },
        )
    }
}

/// The project a rule with no matcher reads, as [`load`] reads it, shared by every link of the
/// process that reads it while one holds it (finding 4375): a test runner's worker threads each
/// judge on a handle of their own, and each held the same project before. A project is shared
/// while its read holds: every path the read touched, its tsconfigs and the folders their include
/// walk listed among them, has the stamp it had, and each one it found absent is still absent
/// ([`crate::disk::Fingerprint`], bugs 0716 and 0717); otherwise it is read again, its tsconfigs
/// too. A link that asks while the project is being read waits for that read instead of reading it
/// too.
///
/// A host library's request, judged on the calling thread, reads it there, its parts asking the
/// handle's pool for threads by their work ([`crate::pool::map`], finding 6026): no thread of a
/// pool ever waits for a read then, so the read's parts find the pool's threads free. Asked on a
/// pool's thread (a command line's, a request judged in a pool), the read runs in a pool of its
/// own ([`read_pool`]), and the project is shared, and the waiters woken, at the end of that pool's
/// job. A waiter may be a judging thread that rayon gave the request while it waited inside
/// another request, even inside the request that started the read: what it waits for then needs
/// nothing of its thread or of any judging thread, so it ends (finding 4375).
pub fn shared(key: &Value, cwd: &str) -> Result<Arc<project::Project>, String> {
    // A project the host holds is its texts: the link keeps it by them, and no other link reads it.
    if let Some(held) = key.get("held") {
        return crate::held::load(held).map(Arc::new);
    }
    let Some((tsconfigs, workspace)) = tsconfigs_of(key, cwd)? else {
        return Ok(Arc::new(crate::graphql::no_project()));
    };
    shared_of(tsconfigs, workspace)
}

/// The project of the tsconfigs at `tsconfigs` (a `workspace()`'s when `workspace`, sorted), read
/// with no matcher and shared as [`shared`] shares it: a predicate or a condition a caller asks of
/// elements of a project some link holds is judged on that link's read (finding 5531).
pub fn shared_of(tsconfigs: Vec<String>, workspace: bool) -> Result<Arc<project::Project>, String> {
    Ok(shared_read(tsconfigs, workspace)?.0)
}

/// [`shared_of`], with what its read depended on.
fn shared_read(
    tsconfigs: Vec<String>,
    workspace: bool,
) -> Result<(Arc<project::Project>, Arc<Fingerprint>), String> {
    let id = shared_id(tsconfigs.iter().map(String::as_str), workspace);
    let (lock, ready) = registry();
    let mut registry = lock.lock().unwrap_or_else(PoisonError::into_inner);
    loop {
        let slot = registry.slots.entry(id.clone()).or_default();
        if let Some(project) = slot.held.upgrade()
            && let Some(fingerprint) = &slot.fingerprint
            && fingerprint.holds()
        {
            return Ok((project, Arc::clone(fingerprint)));
        }
        if !slot.loading {
            slot.loading = true;
            break;
        }
        registry = ready.wait(registry).unwrap_or_else(PoisonError::into_inner);
    }
    drop(registry);
    let read = move || {
        // Whatever happens while reading, the slot is open again after, and every waiter woken.
        let reading = Loading { id: &id };
        // A project refused (finding 3850) is refused to this caller; the slot is open again.
        let (project, fingerprint) = read_through(&tsconfigs, workspace, &reader::Matchers::none());
        let mut registry = lock.lock().unwrap_or_else(PoisonError::into_inner);
        let project = Arc::new(project?);
        let fingerprint = Arc::new(fingerprint);
        let slots = &mut registry.slots;
        slots.retain(|_, s| s.loading || s.held.strong_count() > 0);
        let bytes = project
            .files
            .iter()
            .map(|f| f.facts.source.len() as u64)
            .sum();
        slots.insert(
            id.clone(),
            Slot {
                held: Arc::downgrade(&project),
                fingerprint: Some(Arc::clone(&fingerprint)),
                loading: true,
                bytes,
            },
        );
        drop(registry);
        drop(reading);
        Ok((project, fingerprint))
    };
    if crate::pool::named() {
        return read();
    }
    match read_pool(crate::pool::threads()) {
        Some(pool) => pool.install(read),
        None => read(),
    }
}

/// The project of the tsconfigs at `tsconfigs` (a workspace's sorted), read for what `matchers`
/// match, its tsconfigs and its files through one door, with what the read depended on: refused, or
/// read, its fingerprint is what it touched. Every read of the registry's is this one, so it is
/// numbered here ([`project::Project::read`], [`READS`]), whatever keeps it after.
fn read_through(
    tsconfigs: &[String],
    workspace: bool,
    matchers: &reader::Matchers,
) -> (Result<project::Project, String>, Fingerprint) {
    let number = READS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    #[expect(
        clippy::disallowed_methods,
        reason = "the registry's read: its fingerprint is what the registry keeps it by"
    )]
    let disk = crate::disk::Reading::new();
    let read = tsconfigs
        .iter()
        .map(|p| tsconfig::read_through(p, disk.door()))
        .collect::<Result<Vec<_>, _>>()
        .and_then(|configs| {
            if configs.is_empty() {
                return Err("a workspace() call with no tsconfig path".to_string());
            }
            let mut project = project::load_through(&configs, workspace, matchers, disk.door())?;
            project.read = number;
            // Named by its content, for every answer about its files (spike 0726).
            project::name_by_content(&mut project, configs.iter().map(|c| c.options_key));
            Ok(project)
        });
    (read, disk.fingerprint())
}

/// A project read for a rule's matchers, outside the registry (a view's read kept by a handle,
/// `elements_only`), with what it depended on: the handle uses it only while it holds.
pub fn read(
    tsconfigs: &[String],
    workspace: bool,
    matchers: &reader::Matchers,
) -> Result<(project::Project, Arc<Fingerprint>), String> {
    let (read, fingerprint) = read_through(tsconfigs, workspace, matchers);
    Ok((read?, Arc::new(fingerprint)))
}

/// The files of the project of the tsconfigs at `tsconfigs` (a workspace's sorted), in its order,
/// as [`shared_of`] reads it, kept while its read holds (bug 0705): a later call answers from the
/// list kept, with no read, while every path the read touched is as it was. The list is checked by
/// the very fingerprint that decides whether the shared read is handed to a rule, so a rule and its
/// caller list the same files. Each of the last [`LISTS_AT_MOST`] projects listed is kept.
pub fn listed(tsconfigs: Vec<String>, workspace: bool) -> Result<List, String> {
    let id = shared_id(tsconfigs.iter().map(String::as_str), workspace);
    let (lock, _) = registry();
    let kept = {
        let mut registry = lock.lock().unwrap_or_else(PoisonError::into_inner);
        registry.clock += 1;
        let now = registry.clock;
        registry.lists.get_mut(&id).map(|list| {
            list.used = now;
            (Arc::clone(&list.fingerprint), list.list.clone())
        })
    };
    if let Some((fingerprint, list)) = kept
        && fingerprint.holds()
    {
        return Ok(list);
    }
    let (project, fingerprint) = shared_read(tsconfigs, workspace)?;
    let list = List {
        paths: project.files.iter().map(|f| f.path.clone()).collect(),
        read: project.read,
        content: project.content.clone(),
        unviewed: project.unviewed().cloned(),
    };
    let mut registry = lock.lock().unwrap_or_else(PoisonError::into_inner);
    registry.clock += 1;
    let used = registry.clock;
    let lists = &mut registry.lists;
    lists.insert(
        id,
        Listed {
            fingerprint,
            list: list.clone(),
            used,
        },
    );
    while lists.len() > LISTS_AT_MOST {
        let Some(oldest) = lists
            .iter()
            .min_by_key(|(_, list)| list.used)
            .map(|(id, _)| id.clone())
        else {
            break;
        };
        lists.remove(&oldest);
    }
    Ok(list)
}

/// A project's files as [`listed`] answers them: in its order, with the number of the read they
/// came from ([`project::Project::read`]), its content ([`project::Project::content`]) and the file
/// whose tree is not built, which has the host hand every file from its own ts-morph project.
#[derive(Clone)]
pub struct List {
    pub paths: Arc<[String]>,
    pub read: u64,
    pub content: String,
    /// The file of the project no view is built of, if there is one ([`project::Project::unviewed`]).
    pub unviewed: Option<project::Unviewed>,
}

/// How many projects' lists [`listed`] keeps: as many as a handle keeps projects
/// (`PROJECTS_AT_MOST`, `eess-seam`).
pub const LISTS_AT_MOST: usize = 32;

/// How many lists the registry keeps now, and about how many bytes they and their fingerprints hold.
pub fn lists_kept() -> (usize, usize) {
    let (lock, _) = registry();
    let registry = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let bytes = registry
        .lists
        .values()
        .map(|list| {
            list.fingerprint.bytes()
                + list
                    .list
                    .paths
                    .iter()
                    .map(|p| p.len() + std::mem::size_of::<String>())
                    .sum::<usize>()
        })
        .sum();
    (registry.lists.len(), bytes)
}

/// A shared project's name in the registry: its tsconfig paths, as read (a workspace's sorted).
fn shared_id<'a>(paths: impl Iterator<Item = &'a str>, workspace: bool) -> String {
    format!(
        "{workspace}\u{0}{}",
        paths.collect::<Vec<_>>().join("\u{0}")
    )
}

/// The project of these tsconfig paths (a workspace's sorted) that some link holds now, as
/// [`shared_of`] read it, its tsconfigs not read again; `None` when none holds one, one is being
/// read, or, asked to `check`, it no longer holds (finding 5646, [`crate::disk::Fingerprint`]). What a rule's call back is handed is a view of the read the rule
/// judges (decision record 4340), so a predicate or a condition the caller asks of those views is
/// judged on that read, as eess-ts judges it on the ts-morph project the rule ran on (finding 5531).
pub fn held_read(
    tsconfigs: &[String],
    workspace: bool,
    check: bool,
) -> Option<Arc<project::Project>> {
    let id = shared_id(tsconfigs.iter().map(String::as_str), workspace);
    let (lock, _) = registry();
    let registry = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let slot = registry.slots.get(&id)?;
    if slot.loading {
        return None;
    }
    let project = slot.held.upgrade()?;
    // With `check`, a read that no longer holds is not handed out, so it is read again
    // (`shared_of`), as a rule's own read is: judged by its fingerprint, as the registry judges it
    // (finding 5646, bug 0716).
    (!check || slot.fingerprint.as_ref().is_some_and(|f| f.holds())).then_some(project)
}

/// The pool [`shared`] reads projects in for a caller judging on a pool's thread, `threads` of
/// them: as many threads, named `eess-read-<n>`, one pool per number asked for, kept while the
/// library is loaded. A request judged in a host library's pool reads on as many threads as that
/// pool has and no more (finding 4522); a command line judges in rayon's global pool, its own.
/// `None` when it cannot be built: a read then runs where it was asked.
fn read_pool(threads: usize) -> Option<Arc<rayon::ThreadPool>> {
    /// Each read pool, by its number of threads.
    type ByThreads = Vec<(usize, Arc<rayon::ThreadPool>)>;
    static POOLS: Mutex<ByThreads> = Mutex::new(Vec::new());
    let mut pools = POOLS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, pool)) = pools.iter().find(|(n, _)| *n == threads) {
        return Some(Arc::clone(pool));
    }
    let pool = Arc::new(eess_kernel::pool::kept("eess-read", threads)?);
    pools.push((threads, Arc::clone(&pool)));
    Some(pool)
}

/// A project of [`shared`]'s: the one some link holds, what its read depended on, and whether it
/// is being read now.
#[derive(Default)]
struct Slot {
    held: Weak<project::Project>,
    fingerprint: Option<Arc<Fingerprint>>,
    loading: bool,
    /// Its files' bytes.
    bytes: u64,
}

/// A project's list [`listed`] keeps: its files, what the read they came from depended on, and when
/// it was last asked for (the registry's clock).
struct Listed {
    fingerprint: Arc<Fingerprint>,
    list: List,
    used: u64,
}

/// What a held project weighs per byte of its files: the adopter's api project (1,140 files, 13.0 MB)
/// held three times added 87, 80 and 80 MB (`examples/project_memory.rs`, finding 4391).
const HELD_PER_FILE_BYTE: u64 = 7;

/// What the projects some link holds weigh, for a host that tells its collector (finding 4391):
/// each project's files' bytes times [`HELD_PER_FILE_BYTE`], each project once however many links
/// hold it.
pub fn held_bytes() -> usize {
    let (lock, _) = registry();
    let registry = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let bytes: u64 = registry
        .slots
        .values()
        .filter(|s| s.held.strong_count() > 0)
        .map(|s| s.bytes.saturating_mul(HELD_PER_FILE_BYTE))
        .sum();
    usize::try_from(bytes).unwrap_or(usize::MAX)
}

/// How many reads of a project's disk the process has made ([`read_through`]): each read's number
/// ([`project::Project::read`]) is this count when it began, never reset, so two answers of one
/// number come from one read, whatever projects were read between them (bug 0705).
static READS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The process's shared projects, by their tsconfig paths.
#[derive(Default)]
struct Registry {
    slots: HashMap<String, Slot>,
    /// The lists [`listed`] keeps, by the project's name.
    lists: HashMap<String, Listed>,
    /// Counts each ask of [`listed`]: the list asked for longest ago is let go first.
    clock: u64,
}

/// The process's shared projects, and the signal that a read ended.
fn registry() -> &'static (Mutex<Registry>, Condvar) {
    static SHARED: OnceLock<(Mutex<Registry>, Condvar)> = OnceLock::new();
    SHARED.get_or_init(Default::default)
}

/// A read of [`shared`]'s in progress: ended, its slot is open again and the waiters are woken,
/// also when the read unwinds.
struct Loading<'a> {
    id: &'a str,
}

impl Drop for Loading<'_> {
    fn drop(&mut self) {
        let (lock, ready) = registry();
        let mut registry = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(slot) = registry.slots.get_mut(self.id) {
            slot.loading = false;
        }
        drop(registry);
        ready.notify_all();
    }
}

/// A project key is a JSON value written out by `eval::project_key`: it reads back.
pub fn key_value(key: &str) -> Value {
    #[expect(
        clippy::expect_used,
        reason = "the key is a serde_json Value written out as text, which parses back"
    )]
    serde_json::from_str(key).expect("project key")
}

/// The exports of `project` no other file uses, by file.
pub fn unused_by_file(project: &project::Project) -> Unused {
    let mut by_file: Unused = HashMap::new();
    for verdict in &unused::of(project).verdicts {
        if verdict.used == Some(false) {
            by_file
                .entry(verdict.file.clone())
                .or_default()
                .push((verdict.name.clone(), verdict.line));
        }
    }
    by_file
}

#[cfg(test)]
mod tests {
    use super::*;
    use rayon::prelude::*;

    /// A fixture project of `files` files under `dir/<name>`, each importing the one before.
    fn fixture(dir: &std::path::Path, name: &str, files: usize) -> String {
        let src = dir.join(name).join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            dir.join(name).join("tsconfig.json"),
            r#"{ "include": ["src"] }"#,
        )
        .unwrap();
        for i in 0..files {
            let import = if i == 0 {
                String::new()
            } else {
                format!("import {{ x{} }} from './f{}'\n", i - 1, i - 1)
            };
            std::fs::write(
                src.join(format!("f{i}.ts")),
                format!("{import}export const x{i} = {i}\n"),
            )
            .unwrap();
        }
        std::fs::canonicalize(dir.join(name))
            .unwrap()
            .to_string_lossy()
            .into_owned()
    }

    fn key() -> Value {
        serde_json::json!({ "chain": [{ "name": "project", "args": ["tsconfig.json"] }] })
    }

    /// `workspace([])` names no tsconfig: refused by name. Before finding 5021 the project loader
    /// indexed the first of none and aborted the process (`serve` with it).
    #[test]
    fn a_workspace_of_no_tsconfig_is_refused_by_name() {
        for list in [serde_json::json!([]), serde_json::json!([1])] {
            let key = serde_json::json!({ "chain": [{ "name": "workspace", "args": [list] }] });
            let refused = load(&key, &reader::Matchers::none(), "/").err();
            assert_eq!(
                refused.as_deref(),
                Some("a workspace() call with no tsconfig path")
            );
            let shared = shared(&key, "/").err();
            assert_eq!(
                shared.as_deref(),
                Some("a workspace() call with no tsconfig path")
            );
        }
    }

    /// Two links that read one project while one holds it hold one copy; a file of it that changed
    /// is read again, and a project no link holds any more is read again (finding 4375).
    #[test]
    fn a_project_is_shared_while_held_and_read_again_when_a_file_changed() {
        let dir = std::env::temp_dir().join(format!("eess-ts-shared-{}", std::process::id()));
        let cwd = fixture(&dir, "a", 3);
        // A read of files written less than two seconds before is never kept (bug 0716).
        crate::disk::settle();
        let first = shared(&key(), &cwd).unwrap();
        let second = shared(&key(), &cwd).unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(first.files.len(), 3);
        std::fs::write(format!("{cwd}/src/f2.ts"), "export const x2 = 22222222\n").unwrap();
        // Settled again, so the next step is judged by the fingerprint, not by the read's being new.
        crate::disk::settle();
        let changed = shared(&key(), &cwd).unwrap();
        assert!(Arc::ptr_eq(&changed, &shared(&key(), &cwd).unwrap()));
        assert!(!Arc::ptr_eq(&first, &changed));
        let fresh = load(&key(), &reader::Matchers::none(), &cwd).unwrap();
        let texts = |p: &project::Project| {
            p.files
                .iter()
                .map(|f| (f.path.clone(), f.facts.source.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(texts(&changed), texts(&fresh));
        std::fs::write(format!("{cwd}/src/f3.ts"), "export const x3 = 3\n").unwrap();
        assert_eq!(shared(&key(), &cwd).unwrap().files.len(), 4);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Bugs 0716, 0705 and 0717: a project's list is kept while every path its read touched is as it
    /// was, and read again when one is not. A file created where resolution probed and found
    /// nothing (`lib/e.ts` before `lib/e/index.ts`) is a change; so is a same-length edit with its
    /// time of modification put back; a read of files changed less than two seconds before is never
    /// kept.
    #[test]
    fn a_projects_list_is_kept_while_its_read_holds() {
        let dir = std::env::temp_dir().join(format!("eess-ts-holds-{}", std::process::id()));
        let at = |rel: &str| dir.join(rel);
        std::fs::create_dir_all(at("src")).unwrap();
        std::fs::create_dir_all(at("lib/e")).unwrap();
        std::fs::write(at("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        let a =
            "import { e } from '../lib/e'\nimport { b } from '../lib/b'\nexport const a = e + b\n";
        std::fs::write(at("src/a.ts"), a).unwrap();
        std::fs::write(at("lib/b.ts"), "export const b = 1\n").unwrap();
        std::fs::write(at("lib/x.ts"), "export const b = 2\n").unwrap();
        std::fs::write(at("lib/e/index.ts"), "export const e = 3\n").unwrap();
        let tsconfigs = vec![at("tsconfig.json").to_string_lossy().into_owned()];
        let names = |paths: &[String]| -> Vec<String> {
            let root = dir.to_string_lossy().into_owned();
            paths.iter().map(|p| p.replacen(&root, "", 1)).collect()
        };
        // Sorted: the project's order is the compiler's directory cache's, not what is asked here.
        // With it, the number of the read the list came from (bug 0705).
        let list = || {
            let crate::loading::List { paths, read, .. } =
                listed(tsconfigs.clone(), false).unwrap();
            let mut paths = names(&paths);
            paths.sort();
            (paths, read)
        };
        // Too new to keep: each call reads.
        let (files, first) = list();
        assert_eq!(files, ["/lib/b.ts", "/lib/e/index.ts", "/src/a.ts"]);
        assert_ne!(list().1, first, "a read of files just written is kept");
        crate::disk::settle();
        let settled = list().1;
        let (files, read) = list();
        assert_eq!(files, ["/lib/b.ts", "/lib/e/index.ts", "/src/a.ts"]);
        assert_eq!(
            read, settled,
            "a second list of an unchanged project read it again"
        );
        // Bug 0716: only resolution sees it.
        std::fs::write(at("lib/e.ts"), "export const e = 4\n").unwrap();
        assert_eq!(list().0, ["/lib/b.ts", "/lib/e.ts", "/src/a.ts"]);
        crate::disk::settle();
        let again = list().1;
        // Bug 0717: the same length, the time of modification put back.
        let file = at("src/a.ts");
        let modified = std::fs::metadata(&file).unwrap().modified().unwrap();
        std::fs::write(&file, a.replace("lib/b'", "lib/x'")).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        assert_eq!(std::fs::metadata(&file).unwrap().len(), a.len() as u64);
        let (files, read) = list();
        assert_eq!(files, ["/lib/e.ts", "/lib/x.ts", "/src/a.ts"]);
        assert_ne!(read, again);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Spike 0714 finding 1: a read's fingerprint sees each input module resolution reads outside the
    /// project's own files: a package's `exports`, a link in `node_modules` retargeted, an `@types`
    /// package added (an automatic type directive).
    #[cfg(unix)]
    #[test]
    fn a_reads_fingerprint_sees_what_resolution_read_outside_the_project() {
        let dir = std::env::temp_dir().join(format!("eess-ts-inputs-{}", std::process::id()));
        let project = |name: &str| -> (std::path::PathBuf, Vec<String>) {
            let at = dir.join(name);
            let write = |rel: &str, text: &str| {
                let file = at.join(rel);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, text).unwrap();
            };
            write("tsconfig.json", r#"{ "include": ["src"] }"#);
            write(
                "src/a.ts",
                "import { p } from 'pkg'\nimport { l } from 'linked'\nexport const a = p + l\n",
            );
            write(
                "node_modules/pkg/package.json",
                r#"{ "name": "pkg", "exports": { ".": { "types": "./one.d.ts" } } }"#,
            );
            write("node_modules/pkg/one.d.ts", "export declare const p: 1\n");
            write("node_modules/pkg/two.d.ts", "export declare const p: 2\n");
            write("packages/l1/index.d.ts", "export declare const l: 1\n");
            write("packages/l2/index.d.ts", "export declare const l: 2\n");
            std::fs::create_dir_all(at.join("node_modules/@types")).unwrap();
            std::os::unix::fs::symlink("../packages/l1", at.join("node_modules/linked")).unwrap();
            (
                at.clone(),
                vec![at.join("tsconfig.json").to_string_lossy().into_owned()],
            )
        };
        let projects = [project("exports"), project("link"), project("types")];
        crate::disk::settle();
        let fingerprints: Vec<Fingerprint> = projects
            .iter()
            .map(|(_, tsconfigs)| {
                let (read, fingerprint) = read_through(tsconfigs, false, &reader::Matchers::none());
                assert!(read.is_ok());
                assert!(fingerprint.holds());
                fingerprint
            })
            .collect();
        let [(exports, _), (link, _), (types, _)] = &projects;
        std::fs::write(
            exports.join("node_modules/pkg/package.json"),
            r#"{ "name": "pkg", "exports": { ".": { "types": "./two.d.ts" } } }"#,
        )
        .unwrap();
        std::fs::remove_file(link.join("node_modules/linked")).unwrap();
        std::os::unix::fs::symlink("../packages/l2", link.join("node_modules/linked")).unwrap();
        std::fs::create_dir_all(types.join("node_modules/@types/node")).unwrap();
        std::fs::write(
            types.join("node_modules/@types/node/index.d.ts"),
            "declare const n: 1\n",
        )
        .unwrap();
        for (fingerprint, change) in fingerprints.iter().zip(["exports", "link", "@types"]) {
            assert!(!fingerprint.holds(), "{change}: the read still holds");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Bug 0705: the registry keeps the lists of the last [`LISTS_AT_MOST`] projects listed, no more,
    /// the one asked for longest ago let go first.
    #[test]
    fn the_kept_lists_are_bounded() {
        let dir = std::env::temp_dir().join(format!("eess-ts-lists-{}", std::process::id()));
        let tsconfigs: Vec<Vec<String>> = (0..LISTS_AT_MOST + 3)
            .map(|i| {
                vec![format!(
                    "{}/tsconfig.json",
                    fixture(&dir, &format!("p{i}"), 1)
                )]
            })
            .collect();
        crate::disk::settle();
        let mut numbers = Vec::new();
        for tsconfig in &tsconfigs {
            numbers.push(listed(tsconfig.clone(), false).unwrap().read);
            assert!(
                lists_kept().0 <= LISTS_AT_MOST,
                "{} lists kept",
                lists_kept().0
            );
        }
        assert!(lists_kept().1 > 0);
        // The last listed is kept; the first, asked for longest ago, was let go.
        let (first, last) = (&tsconfigs[0], &tsconfigs[LISTS_AT_MOST + 2]);
        let read = |tsconfig: &Vec<String>| listed(tsconfig.clone(), false).unwrap().read;
        assert_eq!(
            read(last),
            numbers[LISTS_AT_MOST + 2],
            "the last list was let go"
        );
        assert_ne!(read(first), numbers[0], "the first list was kept");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A held project whose texts a plan carries is read from those texts, never from a copy kept
    /// since an earlier one. (The host names a version it sent once instead, which the link keeps,
    /// and the version it names is the population eess-ts froze: `serve.rs`
    /// `a_held_project_is_read_once_per_version_and_judged_over_the_version_named`, finding 4745.)
    #[test]
    fn a_held_project_is_read_from_the_texts_each_request_sends() {
        let held = |files: &[(&str, &str)]| {
            serde_json::json!({ "held": {
                "tsConfigPath": "/tsconfig.json",
                "options": {},
                "files": files.iter().map(|(p, t)| serde_json::json!({ "path": p, "text": t })).collect::<Vec<_>>(),
            } })
        };
        let one = shared(&held(&[("/one.ts", "export class One {}")]), "/").unwrap();
        assert_eq!(one.files.len(), 1);
        let two = shared(
            &held(&[
                ("/one.ts", "export class One {}"),
                ("/two.ts", "export class Two {}"),
            ]),
            "/",
        )
        .unwrap();
        let paths: Vec<&str> = two.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["/one.ts", "/two.ts"]);
        assert_eq!(one.files.len(), 1);
    }

    /// A rule's matchers read over a project read with none (finding 4377) match what a whole read
    /// with them matches, file by file: eess-ts's matcher functions on `modules()` and the body
    /// matchers of `functions()`, comment and expression matchers among them; every other fact is
    /// the shared project's own.
    #[test]
    fn matchers_read_over_a_shared_project_match_what_a_whole_read_matches() {
        let dir = std::env::temp_dir().join(format!("eess-ts-matched-{}", std::process::id()));
        let src = dir.join("m").join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(dir.join("m/tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        std::fs::write(
            src.join("a.ts"),
            "import { b } from './b'\n// TODO: one\nexport function f(x: number) {\n  // TODO: two\n  fetch('/a'); return x + 1\n}\nexport const g = () => { /* TODO */ return b(x => fetch(String(x + 1))) }\nclass C { m() { new Date(); return process.env.A } }\n",
        )
        .unwrap();
        std::fs::write(
            src.join("b.ts"),
            "/** TODO: doc */\nexport function b(cb: (x: number) => unknown) { return cb(1) }\n",
        )
        .unwrap();
        let cwd = std::fs::canonicalize(dir.join("m"))
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let project = serde_json::json!({ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] }] });
        let m = |name: &str, arg: Value| serde_json::json!({ "chain": [{ "name": name, "from": "@nielspeter/eess-ts", "args": [arg] }] });
        let matchers = [
            m("call", "fetch".into()),
            m("comment", "TODO".into()),
            m("expression", "x + 1".into()),
            m("access", serde_json::json!({ "regex": "env", "flags": "" })),
            m("newExpr", "Date".into()),
        ];
        let plans = [
            serde_json::json!({ "chain": [
                { "name": "functions", "from": "@nielspeter/eess-ts", "args": [project] },
                { "name": "should", "args": [] },
                { "name": "notContain", "args": [matchers[0]] },
                { "name": "andShould", "args": [] },
                { "name": "notContain", "args": [matchers[1]] },
                { "name": "andShould", "args": [] },
                { "name": "notContain", "args": [matchers[2]] },
                { "name": "andShould", "args": [] },
                { "name": "notContain", "args": [matchers[3]] },
            ] }),
            serde_json::json!({ "chain": [
                { "name": "modules", "from": "@nielspeter/eess-ts", "args": [project] },
                { "name": "should", "args": [] },
                { "name": "notContain", "args": [matchers[0]] },
                { "name": "andShould", "args": [] },
                { "name": "notContain", "args": [matchers[1]] },
                { "name": "andShould", "args": [] },
                { "name": "notContain", "args": [matchers[2]] },
                { "name": "andShould", "args": [] },
                { "name": "notContain", "args": [matchers[4]] },
            ] }),
        ];
        let shared = load(&key(), &reader::Matchers::none(), &cwd).unwrap();
        let text = |f: &project::File| {
            let matches: Vec<String> = f
                .matches()
                .iter()
                .map(|m| format!("{}{:?}", serde_json::json!(m), m.node))
                .collect();
            serde_json::json!({
                "path": f.path, "edges": f.edges, "source": f.facts.source, "matches": matches,
                "fnHits": f.fn_hits(), "functions": f.functions(), "callbacks": f.callbacks(),
            })
        };
        for plan in plans {
            let matchers = || {
                let mut registry = crate::eval::Registry::new(0);
                crate::eval::rule_of("t/r", &plan, &HashMap::new(), &mut registry).unwrap();
                assert!(!registry.builtins.is_empty() || !registry.functions.list.is_empty());
                let mut m = reader::Matchers::builtins(registry.builtins);
                m.2 = registry.functions.list;
                m
            };
            let whole = load(&key(), &matchers(), &cwd).unwrap();
            let over = project::with_matchers(&shared, matchers());
            let found: usize = over
                .files
                .iter()
                .map(|f| f.matches().len() + f.fn_hits().len())
                .sum();
            assert!(found >= 4, "{found} matches");
            assert_eq!(whole.files.len(), over.files.len());
            for (w, o) in whole.files.iter().zip(&over.files) {
                assert_eq!(text(w), text(o));
                assert!(Arc::ptr_eq(
                    &o.facts,
                    &shared
                        .files
                        .iter()
                        .find(|f| f.path == o.path)
                        .unwrap()
                        .facts
                ));
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A rule with a matcher over one folder reads no other folder's files again for its matchers
    /// (finding 4542), and judges as a whole read with its matchers judges: the files its path
    /// predicates keep are read before it is judged, any other only if the rule asks.
    #[test]
    fn a_rule_over_one_folder_reads_only_that_folders_files_for_its_matchers() {
        let dir = std::env::temp_dir().join(format!("eess-ts-matched-in-{}", std::process::id()));
        let src = dir.join("m").join("src");
        for folder in ["a", "b"] {
            std::fs::create_dir_all(src.join(folder)).unwrap();
            std::fs::write(
                src.join(folder).join("x.ts"),
                "export function f() {\n  // TODO: later\n  return 1\n}\n",
            )
            .unwrap();
        }
        std::fs::write(dir.join("m/tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        let cwd = std::fs::canonicalize(dir.join("m"))
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let project = serde_json::json!({ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] }] });
        let plan = serde_json::json!({ "chain": [
            { "name": "functions", "from": "@nielspeter/eess-ts", "args": [project] },
            { "name": "that", "args": [] },
            { "name": "resideInFolder", "args": ["**/src/a/**"] },
            { "name": "should", "args": [] },
            { "name": "notContain", "args": [{ "chain": [{ "name": "comment", "from": "@nielspeter/eess-ts", "args": ["TODO"] }] }] },
        ] });
        let rule_and_matchers = || {
            let mut registry = crate::eval::Registry::new(0);
            let rule = crate::eval::rule_of("t/r", &plan, &HashMap::new(), &mut registry).unwrap();
            let mut m = reader::Matchers::builtins(registry.builtins);
            m.2 = registry.functions.list;
            (rule, m)
        };
        let judged = |rule: &crate::eval::Rule, project: &project::Project, ahead: bool| {
            let world = crate::rest::World::new(project);
            if ahead {
                crate::eval::read_matched(rule, project, &world);
            }
            let mut session = eess_kernel::Session::new(String::new());
            crate::eval::evaluate(rule, project, &world, &HashMap::new(), &mut session)
                .receipt
                .flat_json()
        };
        let (rule, matchers) = rule_and_matchers();
        let whole = judged(&rule, &load(&key(), &matchers, &cwd).unwrap(), false);
        assert_eq!(whole["violations"].as_array().unwrap().len(), 1, "{whole}");
        let shared = load(&key(), &reader::Matchers::none(), &cwd).unwrap();
        let read = |p: &project::Project| -> Vec<bool> {
            p.files.iter().map(project::File::matched_read).collect()
        };
        for ahead in [true, false] {
            let (rule, matchers) = rule_and_matchers();
            let over = project::with_matchers(&shared, matchers);
            assert_eq!(read(&over), [false, false]);
            assert_eq!(judged(&rule, &over, ahead), whole);
            let in_a: Vec<bool> = over.files.iter().map(|f| f.path.contains("/a/")).collect();
            assert_eq!(read(&over), in_a, "ahead: {ahead}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A host's request in a working directory: the files of the project it read, and what it
    /// judged.
    type Request = dyn Fn(&str) -> (usize, usize) + Send + Sync;

    /// 12 hosts' threads, 20 requests each, each `request(cwd)` reading one of three projects of
    /// 300 to 302 files (dropped and read again as the hosts take turns) and judging 2,000 items in
    /// parallel: every request ends, with the project a fresh read gives.
    fn hosts_read_and_judge(name: &str, request: Arc<Request>) {
        let dir = std::env::temp_dir().join(format!("eess-ts-{name}-{}", std::process::id()));
        let cwds: Vec<String> = (0..3)
            .map(|i| fixture(&dir, &format!("p{i}"), 300 + i))
            .collect();
        let (done, ended) = std::sync::mpsc::channel();
        for host in 0..12 {
            let request = Arc::clone(&request);
            let cwds = cwds.clone();
            let done = done.clone();
            std::thread::spawn(move || {
                for round in 0..20 {
                    done.send(request(&cwds[(host + round) % 3])).unwrap();
                }
            });
        }
        drop(done);
        for _ in 0..12 * 20 {
            let (files, judged) = ended
                .recv_timeout(std::time::Duration::from_secs(120))
                .expect("a request never ended");
            assert!((300..303).contains(&files), "{files}");
            assert_eq!(judged, (0..2000_usize).map(|i| i % 7).sum::<usize>());
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Many hosts' threads judging in one two-thread pool, each request reading its project and
    /// then judging in parallel: a wait inside the judging pool for a read that needed that pool's
    /// threads never ended (the first adopter's suite hung, finding 4375).
    #[test]
    fn hosts_judging_in_one_pool_while_projects_are_read_never_wait_forever() {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .build()
            .unwrap();
        hosts_read_and_judge(
            "shared-pool",
            Arc::new(move |cwd| {
                pool.install(|| {
                    let project = shared(&key(), cwd).unwrap();
                    let judged: usize = (0..2000_usize).into_par_iter().map(|i| i % 7).sum();
                    (project.files.len(), judged)
                })
            }),
        );
    }

    /// Many hosts' threads each judging on its own thread, naming one two-thread pool its parts
    /// ask for threads (finding 6026), each request reading its project there, its parts in that
    /// pool, and then judging in parallel: no thread of the pool waits for a read (finding 4375's
    /// deadlock).
    #[test]
    fn hosts_reading_projects_on_their_own_threads_never_wait_forever() {
        struct Two(std::sync::OnceLock<Option<rayon::ThreadPool>>);
        impl crate::pool::Lazy for Two {
            fn threads(&self) -> usize {
                2
            }
            fn pool(&self) -> Option<&rayon::ThreadPool> {
                self.0
                    .get_or_init(|| rayon::ThreadPoolBuilder::new().num_threads(2).build().ok())
                    .as_ref()
            }
        }
        let pool: &'static Two = Box::leak(Box::new(Two(std::sync::OnceLock::new())));
        hosts_read_and_judge(
            "here-pool",
            Arc::new(move |cwd| {
                crate::pool::judging_in(pool, || {
                    assert!(crate::pool::named());
                    let project = shared(&key(), cwd).unwrap();
                    let items: Vec<usize> = (0..2000).collect();
                    let judged: usize = crate::pool::map(&items, |i| i % 7).iter().sum();
                    (project.files.len(), judged)
                })
            }),
        );
    }
}
