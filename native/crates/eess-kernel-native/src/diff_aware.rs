//! `diff-aware.ts`: report only the findings in files changed since a base branch.
use std::collections::HashSet;

use crate::paths;
use crate::session::Session;
use crate::violation::Violation;

/// `DiffFilter`. `changed: None` is git having failed: every violation is reported.
pub struct DiffFilter {
    changed: Option<HashSet<String>>,
    pub base_branch: String,
}

impl DiffFilter {
    pub fn new(changed: Option<HashSet<String>>, base_branch: &str) -> Self {
        Self {
            changed,
            base_branch: base_branch.to_string(),
        }
    }

    /// `filterToChanged`: a configuration finding is kept wherever it is. A `file` the host holds
    /// is never one of the changed files (`files.has(v.file)` reads no member of it, finding 5873).
    /// Whether [`DiffFilter::filter_to_changed`] keeps the finding, read where it lies (finding
    /// 6184).
    pub fn keeps(&self, v: crate::rows::Shown<'_>) -> bool {
        let Some(files) = &self.changed else {
            return true;
        };
        v.bypass_filters()
            || (v.held("file").is_none() && files.contains(v.file()))
            || v.related_files()
                .is_some_and(|r| r.iter().any(|f| files.contains(f)))
    }

    pub fn filter_to_changed(&self, violations: Vec<Violation>) -> Vec<Violation> {
        let Some(files) = &self.changed else {
            return violations;
        };
        violations
            .into_iter()
            .filter(|v| {
                v.bypass_filters
                    || (v.held("file").is_none() && files.contains(&v.file))
                    || v.related_files
                        .as_ref()
                        .is_some_and(|r| r.iter().any(|f| files.contains(f)))
            })
            .collect()
    }

    /// A `DiffFilter` a host made (`diffAware(base)`), as it hands it over:
    /// `{"changed": [<absolute path>…] | null, "baseBranch": "<branch>"}`.
    /// Either given whole or held (`{"$held": <id>}`, [`crate::held`]).
    pub fn from_host(given: &serde_json::Value) -> Result<Self, String> {
        crate::held::reading(given, Self::from_data)?
    }

    fn from_data(given: &serde_json::Value) -> Result<Self, String> {
        let changed = match &given["changed"] {
            serde_json::Value::Null => None,
            serde_json::Value::Array(files) => Some(
                files
                    .iter()
                    .map(|f| f.as_str().map(str::to_string))
                    .collect::<Option<HashSet<String>>>()
                    .ok_or("a diff whose changed files are not all text")?,
            ),
            _ => return Err("a diff with no changed list".to_string()),
        };
        let base = given["baseBranch"]
            .as_str()
            .ok_or("a diff with no baseBranch")?;
        Ok(Self::new(changed, base))
    }

    /// What the filter holds, as a host keeps it between calls ([`DiffFilter::from_host`] reads it
    /// back): `{"changed": [<absolute path>…] | null, "baseBranch"}`, the files in their order.
    pub fn to_host(&self) -> serde_json::Value {
        let changed = self.changed.as_ref().map(|c| {
            let mut files: Vec<&String> = c.iter().collect();
            files.sort();
            files
        });
        serde_json::json!({ "changed": changed, "baseBranch": self.base_branch })
    }

    /// `size`: how many files changed, `-1` when git could not say.
    pub fn size(&self) -> i64 {
        self.changed
            .as_ref()
            .map_or(-1, |c| i64::try_from(c.len()).unwrap_or(i64::MAX))
    }
}

/// `diffAware(baseBranch)`: `git diff --name-only <base>...HEAD` in the working directory. git
/// names each file from the top level of the work tree wherever it runs, so the names are read from
/// there ([`top_level`], bug 0811); stock read them from the working directory. The diff is asked
/// with `diff.relative` off: set in the user's configuration it names files from the working
/// directory and leaves out the rest. The names are asked with `-z` ([`changed_names`], bug 0812);
/// stock read lines, where git quotes a name that holds a byte outside ASCII, a `"`, a `\` or a
/// control character.
pub fn diff_aware(session: &mut Session, base_branch: &str) -> DiffFilter {
    diff_aware_located(session, base_branch, &Located::of_process())
}

/// Where git is told the repository and its work tree are (`GIT_DIR`, `GIT_WORK_TREE`), as each
/// git command here is given them: git sets `GIT_DIR`, and no `GIT_WORK_TREE`, for every hook in a
/// linked worktree.
#[derive(Default)]
pub struct Located {
    pub git_dir: Option<std::ffi::OsString>,
    pub work_tree: Option<std::ffi::OsString>,
}

impl Located {
    /// As the process holds them.
    pub fn of_process() -> Self {
        Self {
            git_dir: std::env::var_os("GIT_DIR"),
            work_tree: std::env::var_os("GIT_WORK_TREE"),
        }
    }

    /// `git <args>` in `cwd`, told where the repository is as `self` says.
    fn git(&self, cwd: &str, args: &[&str]) -> std::process::Command {
        let mut git = std::process::Command::new("git");
        git.args(args)
            .current_dir(cwd)
            .stdin(std::process::Stdio::piped());
        for (name, value) in [
            ("GIT_DIR", &self.git_dir),
            ("GIT_WORK_TREE", &self.work_tree),
        ] {
            match value {
                Some(value) => git.env(name, value),
                None => git.env_remove(name),
            };
        }
        git
    }

    /// What that command printed and how it ended, or why it could not start.
    fn ran(&self, cwd: &str, args: &[&str]) -> Result<std::process::Output, String> {
        self.git(cwd, args)
            .output()
            .map_err(|error| could_not_start(&error))
    }
}

/// [`diff_aware`], git told where the repository is as `located` says.
pub fn diff_aware_located(
    session: &mut Session,
    base_branch: &str,
    located: &Located,
) -> DiffFilter {
    let range = format!("{base_branch}...HEAD");
    let args = [
        "-c",
        "diff.relative=false",
        "diff",
        "--name-only",
        "-z",
        &range,
    ];
    let ran = match located.ran(&session.cwd, &args) {
        Err(failure) => return could_not_say(session, base_branch, &failure),
        Ok(output) if !output.status.success() => {
            let failure = format!("Command failed: git diff --name-only {range}");
            return could_not_say(session, base_branch, &failure);
        }
        Ok(output) => output,
    };
    let names = changed_names(&ran.stdout);
    if names.is_empty() {
        return DiffFilter::new(Some(HashSet::new()), base_branch);
    }
    let top = match top_level(&session.cwd, located) {
        Ok(top) => top,
        Err(failure) => {
            session.write_stderr(&format!("[eess] Could not read git's changed names against '{base_branch}' ({failure}). All violations will be reported."));
            return DiffFilter::new(None, base_branch);
        }
    };
    DiffFilter::new(
        Some(
            names
                .iter()
                .map(|relative| paths::resolve(&top, relative))
                .collect(),
        ),
        base_branch,
    )
}

/// The names `git diff --name-only -z` wrote: each as git holds it and ended by a NUL, never quoted,
/// whatever `core.quotePath` says, so no byte of a name is git's own (bug 0812). A name that is not
/// UTF-8 is decoded as the paths the engines list are (a byte that does not decode is U+FFFD, finding
/// 6075): a finding carries that text, so its file is one of the changed ones.
fn changed_names(written: &[u8]) -> Vec<String> {
    written
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty())
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect()
}

/// A filter that filters nothing, git having not said what changed, and the line that says so.
fn could_not_say(session: &mut Session, base_branch: &str, failure: &str) -> DiffFilter {
    session.write_stderr(&format!("[eess] Could not run git diff against '{base_branch}' ({failure}). All violations will be reported."));
    DiffFilter::new(None, base_branch)
}

/// The first line of Node's error message for a command that could not start: named by libuv's
/// code (`spawnSync git ENOENT`, `ENOTDIR`, …).
fn could_not_start(error: &std::io::Error) -> String {
    let code = error
        .raw_os_error()
        .and_then(crate::js::uv)
        .map_or("UNKNOWN", |(code, _)| code);
    format!("spawnSync git {code}")
}

/// The top level of the work tree that holds `cwd`, written from `cwd`: `cwd` and git's way up from
/// it (`--show-cdup`), so a folder reached through a link keeps its spelling, as the project's paths
/// do (`--show-toplevel` answers with links resolved). `Err` where git cannot say, and where no work
/// tree holds `cwd` (inside `.git`, where git still diffs and `--show-cdup` answers nothing).
///
/// Told the repository (`GIT_DIR`) and not its work tree, git reads `cwd` as the top level: so does
/// every hook of a linked worktree, which git gives `GIT_DIR` alone, once it leaves the worktree's
/// top. There the way up is found again from `cwd` without them, and taken only where it finds the
/// same repository; elsewhere the top cannot be told (bug 0811).
fn top_level(cwd: &str, located: &Located) -> Result<String, String> {
    let (repository, mut way_up) = way_up(cwd, located)?;
    if located.git_dir.is_some() && located.work_tree.is_none() {
        let found = way_up_found(cwd)
            .ok()
            .filter(|(found, _)| same_folder(found, &repository));
        let Some((_, found_way_up)) = found else {
            return Err(
                "GIT_DIR is set without GIT_WORK_TREE, so git reads the working directory as the top level, and the repository found from it is not GIT_DIR's"
                    .to_string(),
            );
        };
        way_up = found_way_up;
    }
    Ok(paths::resolve(cwd, &way_up))
}

/// The repository git reads from `cwd` (its absolute git folder) and the way up from `cwd` to the
/// top level of its work tree, told where the repository is as `located` says.
fn way_up(cwd: &str, located: &Located) -> Result<(String, String), String> {
    let args = [
        "rev-parse",
        "--absolute-git-dir",
        "--is-inside-work-tree",
        "--show-cdup",
    ];
    let ran = located.ran(cwd, &args)?;
    if !ran.status.success() {
        return Err(format!("Command failed: git {}", args.join(" ")));
    }
    let answer = String::from_utf8_lossy(&ran.stdout);
    let mut lines = answer.lines();
    let repository = lines.next().unwrap_or_default().to_string();
    if lines.next() != Some("true") {
        return Err("the working directory is not inside a work tree".to_string());
    }
    Ok((repository, lines.next().unwrap_or_default().to_string()))
}

/// [`way_up`] as git finds the repository from `cwd` itself, told nothing of where it is.
fn way_up_found(cwd: &str) -> Result<(String, String), String> {
    way_up(cwd, &Located::default())
}

/// Whether two folders git named are one: the same path, or the same once links are resolved.
fn same_folder(a: &str, b: &str) -> bool {
    a == b
        || std::fs::canonicalize(a)
            .ok()
            .is_some_and(|a| std::fs::canonicalize(b).is_ok_and(|b| a == b))
}

#[cfg(test)]
mod tests {
    use super::{DiffFilter, Located, diff_aware, diff_aware_located};
    use crate::session::Session;
    use serde_json::json;
    use std::path::{Path, PathBuf};

    /// `git <args>` in `dir`, with a committer of its own; the test stops where git fails.
    fn git(dir: &Path, args: &[&str]) {
        let ran = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=eess",
                "-c",
                "user.email=eess@example.invalid",
            ])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(ran.status.success(), "git {args:?}: {ran:?}");
    }

    /// A workspace repository in a folder of its own: `main` holds `packages/app/src/a.ts`, and
    /// `feature`, checked out, adds `packages/app/src/b.ts`.
    fn a_workspace(name: &str) -> PathBuf {
        let top = std::fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("eess-diff-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        std::fs::create_dir_all(top.join("packages/app/src")).unwrap();
        git(&top, &["init", "-q", "-b", "main"]);
        std::fs::write(top.join("packages/app/src/a.ts"), "export {}\n").unwrap();
        git(&top, &["add", "-A"]);
        git(&top, &["commit", "-q", "-m", "main"]);
        git(&top, &["checkout", "-q", "-b", "feature"]);
        std::fs::write(top.join("packages/app/src/b.ts"), "export {}\n").unwrap();
        git(&top, &["add", "-A"]);
        git(&top, &["commit", "-q", "-m", "feature"]);
        top
    }

    /// The changed files `diffAware('main')` names from `cwd`, and what it wrote.
    fn changed_from(cwd: &Path) -> (serde_json::Value, Vec<String>) {
        let mut session = Session::new(cwd.to_string_lossy().into_owned());
        let filter = diff_aware(&mut session, "main");
        (
            filter.to_host()["changed"].clone(),
            session.stderr_writes().to_vec(),
        )
    }

    /// A linked worktree of `top`'s `feature`, on a branch of its own, beside `top`.
    fn a_linked_worktree(top: &Path) -> PathBuf {
        let tree = top.with_extension("tree");
        let _ = std::fs::remove_dir_all(&tree);
        git(top, &["branch", "-q", "other", "feature"]);
        git(
            top,
            &["worktree", "add", "-q", &tree.to_string_lossy(), "other"],
        );
        tree
    }

    /// The path of the file `feature` changed, in the work tree at `top`.
    fn changed_file(top: &Path) -> String {
        top.join("packages/app/src/b.ts")
            .to_string_lossy()
            .into_owned()
    }

    /// The filter filtered nothing and said why, once: `cause`, and that every finding is reported.
    fn assert_refused((changed, said): (serde_json::Value, Vec<String>), cause: &str) {
        assert_eq!(changed, json!(null));
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].contains("All violations will be reported"),
            "{said:?}"
        );
        assert!(said[0].contains(cause), "{said:?}");
    }

    /// [`changed_from`], git told where the repository is as `located` says.
    fn changed_located(cwd: &Path, located: &Located) -> (serde_json::Value, Vec<String>) {
        let mut session = Session::new(cwd.to_string_lossy().into_owned());
        let filter = diff_aware_located(&mut session, "main", located);
        (
            filter.to_host()["changed"].clone(),
            session.stderr_writes().to_vec(),
        )
    }

    /// What `git <args>` prints in `dir`, its last newline left off.
    fn git_says(dir: &Path, args: &[&str]) -> String {
        let ran = std::process::Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(ran.status.success(), "git {args:?}: {ran:?}");
        String::from_utf8(ran.stdout)
            .unwrap()
            .trim_end()
            .to_string()
    }

    /// `diff.relative`, set in the repository's configuration, makes git name each file from the
    /// working directory and leave out every file outside it. The names the filter reads do not
    /// depend on it: from a folder below the top as from the top, it holds every changed file by
    /// its own path, the one outside the folder too (bug 0811).
    #[test]
    fn a_relative_diff_configuration_does_not_move_the_names() {
        let top = a_workspace("relative");
        std::fs::create_dir_all(top.join("packages/lib")).unwrap();
        std::fs::write(top.join("packages/lib/c.ts"), "export {}\n").unwrap();
        git(&top, &["add", "-A"]);
        git(&top, &["commit", "-q", "-m", "lib"]);
        git(&top, &["config", "diff.relative", "true"]);
        let changed: Vec<String> = ["packages/app/src/b.ts", "packages/lib/c.ts"]
            .iter()
            .map(|f| top.join(f).to_string_lossy().into_owned())
            .collect();
        for cwd in [top.clone(), top.join("packages/app")] {
            assert_eq!(
                changed_from(&cwd),
                (json!(changed), vec![]),
                "from {}",
                cwd.display()
            );
        }
        std::fs::remove_dir_all(&top).unwrap();
    }

    /// A hook in a linked worktree is given `GIT_DIR` and no `GIT_WORK_TREE`, and git then reads the
    /// working directory as the top level. From a folder below the worktree's top the filter still
    /// holds the file's own path; where `GIT_DIR` names a repository the working directory is not
    /// in, the top cannot be told, and the filter filters nothing and says why (bug 0811).
    #[test]
    fn a_hook_s_git_dir_does_not_make_the_working_directory_the_top_level() {
        let top = a_workspace("hook");
        let tree = a_linked_worktree(&top);
        let hook = Located {
            git_dir: Some(git_says(&tree, &["rev-parse", "--absolute-git-dir"]).into()),
            work_tree: None,
        };
        let b = changed_file(&tree);
        for cwd in [tree.clone(), tree.join("packages/app")] {
            assert_eq!(
                changed_located(&cwd, &hook),
                (json!([b]), vec![]),
                "from {}",
                cwd.display()
            );
        }

        let elsewhere = top.with_extension("elsewhere");
        let _ = std::fs::remove_dir_all(&elsewhere);
        std::fs::create_dir_all(&elsewhere).unwrap();
        assert_refused(changed_located(&elsewhere, &hook), "GIT_DIR");

        for dir in [&elsewhere, &tree, &top] {
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    /// git names a changed file from the repository's top level wherever it runs (bug 0811): from
    /// a folder below it, as from the top, the filter holds the file's own path.
    #[test]
    fn a_changed_file_is_named_from_the_top_level_wherever_git_runs() {
        let top = a_workspace("below");
        let b = changed_file(&top);
        for cwd in [
            top.clone(),
            top.join("packages/app"),
            top.join("packages/app/src"),
        ] {
            assert_eq!(
                changed_from(&cwd),
                (json!([b]), vec![]),
                "from {}",
                cwd.display()
            );
        }
        std::fs::remove_dir_all(&top).unwrap();
    }

    /// Every name git writes otherwise than the disk has it under its default configuration
    /// (`core.quotePath`, set here so that a developer's own setting hides nothing), and one that
    /// starts and ends with a space, is held as the disk has it (bug 0812).
    #[cfg(unix)]
    #[test]
    fn a_changed_file_whose_name_git_quotes_is_held_by_its_own_name() {
        let top = a_workspace("quoted");
        git(&top, &["config", "core.quotePath", "true"]);
        let src = top.join("packages/app/src");
        let named = [
            " spaced ",
            "a\"b.ts",
            "a\\b.ts",
            "café.ts",
            "new\nline.ts",
            "tab\t.ts",
            "日本.ts",
        ];
        for name in named {
            std::fs::write(src.join(name), "export {}\n").unwrap();
        }
        git(&top, &["add", "-A"]);
        git(&top, &["commit", "-q", "-m", "quoted"]);
        let mut changed: Vec<String> = named
            .iter()
            .map(|name| src.join(name).to_string_lossy().into_owned())
            .chain([changed_file(&top)])
            .collect();
        changed.sort();
        for cwd in [&top, &src] {
            assert_eq!(
                changed_from(cwd),
                (json!(changed), vec![]),
                "from {}",
                cwd.display()
            );
        }
        std::fs::remove_dir_all(&top).unwrap();
    }

    /// A changed file whose name is not UTF-8 is held under the name the engines' own walk lists it
    /// by, so a finding in it is kept and never dropped without a word (bug 0812). macOS holds no
    /// such name.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_changed_file_whose_name_is_not_utf_8_is_held_as_the_walk_names_it() {
        use std::os::unix::ffi::OsStrExt;
        let top = a_workspace("bytes");
        let src = top.join("packages/app/src");
        std::fs::write(
            src.join(std::ffi::OsStr::from_bytes(b"caf\xe9.ts")),
            "export {}\n",
        )
        .unwrap();
        git(&top, &["add", "-A"]);
        git(&top, &["commit", "-q", "-m", "bytes"]);
        let root = top.to_string_lossy();
        let walked: Vec<String> =
            crate::file_walk::walk_files(&root, &root, &root, &|d| d == ".git")
                .into_iter()
                .filter(|f| !f.ends_with("/a.ts"))
                .map(|f| format!("{root}/{f}"))
                .collect();
        assert!(walked.iter().any(|f| f.ends_with("/caf\u{fffd}.ts")));
        assert_eq!(changed_from(&top), (json!(walked), vec![]));
        std::fs::remove_dir_all(&top).unwrap();
    }

    /// A linked worktree and a submodule are each their own top level.
    #[test]
    fn a_worktree_and_a_submodule_are_each_their_own_top_level() {
        let top = a_workspace("trees");
        let tree = a_linked_worktree(&top);
        let b = changed_file(&tree);
        assert_eq!(
            changed_from(&tree.join("packages/app")),
            (json!([b]), vec![])
        );

        let outer = top.with_extension("outer");
        let _ = std::fs::remove_dir_all(&outer);
        std::fs::create_dir_all(&outer).unwrap();
        git(&outer, &["init", "-q", "-b", "main"]);
        git(&outer, &["commit", "-q", "--allow-empty", "-m", "outer"]);
        let from = top.to_string_lossy().into_owned();
        git(
            &outer,
            &[
                "-c",
                "protocol.file.allow=always",
                "submodule",
                "add",
                "-q",
                &from,
                "sm",
            ],
        );
        let sm = outer.join("sm");
        git(&sm, &["branch", "-q", "main", "origin/main"]);
        git(&sm, &["checkout", "-q", "origin/feature"]);
        let b = changed_file(&sm);
        assert_eq!(changed_from(&sm.join("packages/app")), (json!([b]), vec![]));

        for dir in [&outer, &tree, &top] {
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    /// `GIT_DIR` of another repository, with no `GIT_WORK_TREE`: what changed there says nothing of the working directory, so the
    /// filter filters nothing and says why.
    #[test]
    fn a_git_dir_of_another_repository_filters_nothing_and_says_why() {
        let (top, other) = (a_workspace("own"), a_workspace("other"));
        let located = Located {
            git_dir: Some(other.join(".git").into()),
            work_tree: None,
        };
        assert_refused(
            changed_located(&top.join("packages/app"), &located),
            "the repository found from it is not GIT_DIR's",
        );
        for dir in [&top, &other] {
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    /// Where git diffs but no work tree holds the working directory (inside `.git`), git's names
    /// have no place to be read from: the filter filters nothing and says why, as where git fails.
    #[test]
    fn a_folder_no_work_tree_holds_filters_nothing_and_says_why() {
        let top = a_workspace("gitdir");
        assert_refused(changed_from(&top.join(".git")), "not inside a work tree");
        std::fs::remove_dir_all(&top).unwrap();
    }

    /// A filter a host hands over: no changed list (git could not say), a list, or neither of
    /// those, refused.
    #[test]
    fn a_host_s_filter_is_read_or_refused() {
        let read = |v| DiffFilter::from_host(&v).map(|f| f.size());
        assert_eq!(
            read(json!({ "changed": null, "baseBranch": "main" })),
            Ok(-1)
        );
        assert_eq!(
            read(json!({ "changed": ["/a", "/b"], "baseBranch": "main" })),
            Ok(2)
        );
        assert!(read(json!({ "changed": [1], "baseBranch": "main" })).is_err());
        assert!(read(json!({ "changed": "x", "baseBranch": "main" })).is_err());
        assert!(read(json!({ "changed": [] })).is_err());
    }
}
