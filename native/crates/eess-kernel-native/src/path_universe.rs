//! `path-universe.ts`: every path a project holds, under each name a glob may read it by, and the
//! views a glob of each kind is matched against.
use serde::Deserialize;

use crate::glob_site::GlobKind;

/// `PathUniverse`
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathUniverse {
    pub file_paths: Vec<String>,
    pub parent_dirs: Vec<String>,
    pub tsconfig_relative_file_paths: Vec<String>,
    pub tsconfig_relative_parent_dirs: Vec<String>,
    pub repo_relative_file_paths: Vec<String>,
    pub repo_relative_parent_dirs: Vec<String>,
}

/// `viewsFor(universe, kind, readsRepoRelative)`: a path glob is matched against the absolute and
/// the tsconfig-relative paths (and the repository-relative ones when the rule reads them); a glob of
/// any other kind against no path view.
pub fn views_for(
    universe: &PathUniverse,
    kind: GlobKind,
    reads_repo_relative: bool,
) -> Vec<&[String]> {
    let (absolute, tsconfig, repo) = match kind {
        GlobKind::FilePath => (
            &universe.file_paths,
            &universe.tsconfig_relative_file_paths,
            &universe.repo_relative_file_paths,
        ),
        GlobKind::ParentDir => (
            &universe.parent_dirs,
            &universe.tsconfig_relative_parent_dirs,
            &universe.repo_relative_parent_dirs,
        ),
        GlobKind::ImportTarget | GlobKind::Specifier | GlobKind::Literal => return Vec::new(),
    };
    let mut views: Vec<&[String]> = vec![absolute, tsconfig];
    if reads_repo_relative {
        views.push(repo);
    }
    views
}

/// The name of an import target a glob holds by ([`PathGlob::target`]), in `candidatesFor`'s
/// order: the resolved file as it is (or the specifier of one that resolves to nothing), the
/// specifier, the resolved file from the tsconfig's folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TargetName {
    Primary,
    Specifier,
    FromRoot,
}

/// `path` named from `root` for [`PathGlob::holds`]: the rest after `root/`, `""` for the root
/// itself (a path inside it, with no name from it), `None` for a path outside it (finding 6139).
pub fn name_under<'p>(root: &str, path: &'p str) -> Option<&'p str> {
    if path == root {
        return Some("");
    }
    let rest = path.strip_prefix(root)?;
    if root.ends_with('/') {
        Some(rest)
    } else {
        rest.strip_prefix('/')
    }
}

/// A path glob as it reads one path (finding 6138): the names of the path it is matched against,
/// and a leading `!` (an odd run of them, as picomatch reads it) negating the answer over all of
/// them, not each name's.
///
/// The names are eess-ts's (`core/project-relative.ts`, eess's `docs/core-concepts.md` "How a path
/// glob is matched"), read for the glob without its `!`: the absolute path; the path from the
/// tsconfig's folder, for a project-relative glob (`src/**`) or a `**/`-led one; the path from the
/// repository root, for a `**/`-led one (eess bugs 0339 and 0348: a verdict must not be decided by
/// where the repository sits on disk).
///
/// Stock (8595143) negated each name's answer and kept the path where any held: a negated glob held
/// wherever one name missed what it negates. `!src/**` held for every path (the absolute one is
/// never `src/…`), and `!**/deep/**` excluded nothing under a folder whose name starts with a dot
/// (`**` does not cross it, so the absolute name missed `deep`), and excluded `deep` elsewhere: the
/// same project answered by where it was checked out. Negated over all the names, the answer is the
/// positive glob's, which the names make the same wherever the checkout sits: the names from the
/// roots hold what the absolute one holds below a folder with a dot. The native release negates so
/// (finding 6075: copied stock bugs are fixed in it).
///
/// A glob with braces is what the globs that they make are, each by itself (eess bug 1225), and what
/// it is as written: `{/w/p/src/a/**,/w/p/src/b/**}` is asked of the absolute name, as each of the two
/// is, and not of what a `{` at the beginning would be read as. Three more things are read otherwise in
/// braces than in the glob by itself, and are right in the glob by itself: a `**/` that opens a half, a
/// `/**` that closes it, and a `../`, which picomatch takes for a range.
pub struct PathGlob {
    /// The glob as it is written; `None` where its braces would be read as a range for a `../` in them.
    written: Option<One>,
    /// Those that its braces make, each as it is by itself.
    made: Vec<One>,
    negated: bool,
}

/// A glob with no `!`, and by which names of a path it is asked.
struct One {
    glob: crate::glob::Glob,
    /// The glob without its closing `/**`, where it is asked of a folder and does not itself hold for
    /// the folder that names ([`PathGlob::folder`]).
    named: Option<crate::glob::Glob>,
    root: bool,
    repo: bool,
}

impl PathGlob {
    /// A glob asked of a file's path, as written, `!`s included; an error names a glob this reader
    /// cannot compile, or one whose braces make more globs than are read. One asked of the folder a file
    /// lies in is made by [`PathGlob::folder`].
    pub fn file(text: &str) -> Result<PathGlob, String> {
        PathGlob::read(text, One::of_a_file)
    }
    fn read(text: &str, one: impl Fn(&str) -> Result<One, String>) -> Result<PathGlob, String> {
        let (positive, negated) = crate::glob::negation(text);
        let made = crate::glob_syntax::globs_beside_the_braces(positive)?;
        let written = one(positive)?;
        Ok(PathGlob {
            written: (!crate::glob_syntax::braces_hold_a_step_up(positive)).then_some(written),
            made: made
                .iter()
                .map(|half| one(half))
                .collect::<Result<_, _>>()?,
            negated,
        })
    }
    /// A glob asked of a folder, and not of a file's path: `resideInFolder`'s, on every subject and in
    /// the presets, `strictBoundaries`' `folders`, and the `scope` of eess-crossvalidate's diagrams.
    ///
    /// `x/**` reads "everything under `x`", and a file directly in `x` lies in the folder `x`, so the
    /// glob holds for that folder as well as for those below it. picomatch lets a closing `/**` name
    /// the folder before it too, but not where that level ends in a star: `src/core/*/**` did not
    /// hold for `src/core/http`, and left the files directly in each folder out of what a rule judged,
    /// and of what an exclusion excluded (eess bug 1126, an intended difference from stock). It is
    /// asked of the folder that the glob names without its closing `/**`, never of the file's own
    /// path, which `src/core/!(text)/**` would take `src/core/root.ts` by.
    pub fn folder(text: &str) -> Result<PathGlob, String> {
        PathGlob::read(text, One::of_a_folder)
    }
    /// An import target's glob as written (`importTargetMatcher`: `dot: true`, eess bug 0349).
    pub fn import(text: &str) -> Result<PathGlob, String> {
        PathGlob::read(text, One::of_an_import)
    }
    /// The glob as written, and those that its braces make: what one of them holds for, it holds for.
    fn each(&self) -> impl Iterator<Item = &One> {
        self.written.iter().chain(&self.made)
    }
    /// Which name of an import target the glob holds by (`candidatesFor`, `matchedCandidate`),
    /// `None` where it does not hold (finding 6139). `resolved` is the file the import resolves to
    /// with its names from the roots ([`PathGlob::holds`]); `specifiers` the specifier where it is
    /// one of the target's names (not a relative path), and what else names the same module. The
    /// target's names are the resolved file's (the one from the tsconfig's folder read by every
    /// glob, as stock reads it) and the specifiers, or these alone for an import that resolves to
    /// nothing; a `!` negates over all of them, and a negated glob that holds holds by the primary
    /// name.
    pub fn target<'s>(
        &self,
        resolved: Option<(&str, Option<&str>, Option<&str>)>,
        specifiers: impl IntoIterator<Item = &'s str, IntoIter: Clone>,
    ) -> Option<TargetName> {
        let specifiers = specifiers.into_iter();
        let hits = self.each();
        let hits = hits.filter_map(|one| one.target(resolved, specifiers.clone()));
        match (hits.min(), self.negated) {
            (hit, false) => hit,
            (None, true) => Some(TargetName::Primary),
            (Some(_), true) => None,
        }
    }
    /// Whether the glob reads the path from the tsconfig's folder.
    pub fn reads_root(&self) -> bool {
        self.each().any(|one| one.root)
    }
    /// Whether the glob holds for a path by the names it reads (finding 6139). `from_root` and
    /// `from_repo` are the path's names from the tsconfig's folder and from the repository root
    /// (`""` for the root itself), each `None` where the path is not under that root, whatever the
    /// glob reads: a path under either is named from it, and its absolute name, which holds the
    /// folders the checkout sits under, is read only by a glob that reads neither root (an
    /// absolute one). A `**/`-led glob also reads the path from each root's parent, the root's own
    /// name first, so it can name the project's own folder (`**/clean/**` over
    /// `/clean/tsconfig.json`), but no folder above it.
    pub fn holds(&self, absolute: &str, from_root: Option<&str>, from_repo: Option<&str>) -> bool {
        let holds = |one: &One| one.hit(absolute, from_root, from_repo, one.root, one.repo);
        self.each().any(holds) != self.negated
    }
    /// [`PathGlob::holds`] for a path on disk, which eess-ts's disk set names from both roots for
    /// any glob that reads the tsconfig's folder.
    pub fn holds_named(
        &self,
        absolute: &str,
        from_root: Option<&str>,
        from_repo: Option<&str>,
    ) -> bool {
        let holds = |one: &One| {
            let repo = one.repo || one.root;
            one.hit(absolute, from_root, from_repo, one.root, repo)
        };
        self.each().any(holds) != self.negated
    }
    /// Whether the glob, negated over all of them, holds for this path by the names the dead-glob
    /// diagnosis reads (`viewsFor`): the one from the tsconfig's folder whatever the glob's
    /// spelling, the repository's where the glob reads it. One that braces make is asked by the names
    /// that it is read by: by itself it is not asked here where its text is at fault, and what it would
    /// match is no life of the glob's.
    pub fn holds_any(
        &self,
        absolute: &str,
        from_root: Option<&str>,
        from_repo: Option<&str>,
    ) -> bool {
        let hit = |one: &One, root| one.hit(absolute, from_root, from_repo, root, one.repo);
        let holds = self.written.iter().any(|one| hit(one, true))
            || self.made.iter().any(|one| hit(one, one.root));
        holds != self.negated
    }
}

impl One {
    fn of_a_file(positive: &str) -> Result<One, String> {
        let relative_segment = positive.starts_with("./")
            || positive.starts_with("../")
            || positive.contains("/./")
            || positive.contains("/../");
        let globstar_led = positive.starts_with("**/");
        let project_relative =
            !crate::glob_syntax::is_anchored(positive) && !positive.starts_with("*/");
        Ok(One {
            glob: crate::glob::Glob::new(positive, false)?,
            named: None,
            root: !relative_segment && (project_relative || globstar_led),
            repo: !relative_segment && globstar_led,
        })
    }
    fn of_a_folder(positive: &str) -> Result<One, String> {
        let mut one = One::of_a_file(positive)?;
        if crate::glob::final_globstar_needs_separator(positive)
            && let Some(named) = positive.strip_suffix("/**")
        {
            one.named = Some(crate::glob::Glob::new(named, false)?);
        }
        Ok(one)
    }
    fn of_an_import(positive: &str) -> Result<One, String> {
        Ok(One {
            glob: crate::glob::Glob::new(positive, true)?,
            ..One::of_a_file(positive)?
        })
    }
    /// Whether it matches one name of a path.
    fn is_match(&self, name: &str) -> bool {
        self.glob.is_match(name) || self.named.as_ref().is_some_and(|glob| glob.is_match(name))
    }
    /// [`PathGlob::target`], of this one alone.
    fn target<'s>(
        &self,
        resolved: Option<(&str, Option<&str>, Option<&str>)>,
        specifiers: impl IntoIterator<Item = &'s str>,
    ) -> Option<TargetName> {
        let named = |name: &str| !name.is_empty() && self.is_match(name);
        let written = || specifiers.into_iter().any(named);
        match resolved {
            None => written().then_some(TargetName::Primary),
            Some((absolute, from_root, from_repo)) => {
                let holds = ((!self.inside(from_root, from_repo) || self.reads_absolute())
                    && self.is_match(absolute))
                    || from_root.is_some_and(named)
                    || (self.repo && from_repo.is_some_and(named))
                    || self.own_hit(absolute, from_root)
                    || self.own_hit(absolute, from_repo);
                // Named as stock names it (its first candidate the glob matches) wherever the
                // target holds; the resolved file where only a name stock lacks holds.
                if holds && self.is_match(absolute) {
                    Some(TargetName::Primary)
                } else if written() {
                    Some(TargetName::Specifier)
                } else if holds && from_root.is_some_and(named) {
                    Some(TargetName::FromRoot)
                } else {
                    holds.then_some(TargetName::Primary)
                }
            }
        }
    }
    fn reads_absolute(&self) -> bool {
        !self.root && !self.repo
    }
    /// Whether the path is under a root the glob's spelling reads it from: there it is named from
    /// that root, and not by the folders the checkout sits under (finding 6139). A project-relative
    /// glob (`src/**`, `**`) still reads the absolute name of a path outside the tsconfig's folder,
    /// as stock does, for it has no other name of it.
    fn inside(&self, from_root: Option<&str>, from_repo: Option<&str>) -> bool {
        (self.root && from_root.is_some()) || (self.repo && from_repo.is_some())
    }
    fn hit(
        &self,
        absolute: &str,
        from_root: Option<&str>,
        from_repo: Option<&str>,
        root: bool,
        repo: bool,
    ) -> bool {
        let named = |name: &str| !name.is_empty() && self.is_match(name);
        ((!self.inside(from_root, from_repo) || self.reads_absolute()) && self.is_match(absolute))
            || (root && from_root.is_some_and(named))
            || (repo && from_repo.is_some_and(named))
            || self.own_hit(absolute, from_root)
            || self.own_hit(absolute, from_repo)
    }
    /// A `**/`-led glob over the path named from a root's parent: the suffix of `absolute` that
    /// starts with the root's own name.
    fn own_hit(&self, absolute: &str, from_root: Option<&str>) -> bool {
        let Some(from_root) = from_root.filter(|_| self.repo) else {
            return false;
        };
        let Some(head) = absolute
            .len()
            .checked_sub(from_root.len())
            .and_then(|at| absolute.get(..at))
        else {
            return false;
        };
        let folder = head.strip_suffix('/').unwrap_or(head);
        let start = folder.rfind('/').map_or(0, |at| at + 1);
        start < folder.len() && absolute.get(start..).is_some_and(|own| self.is_match(own))
    }
}

#[cfg(test)]
mod tests {
    use super::PathGlob;

    /// eess bug 1126: asked of a folder, a glob that closes in `/**` holds for the folder it names
    /// before that, whatever the level ends in, and its negation for no more than the rest.
    #[test]
    fn a_folder_glob_holds_for_the_folder_it_names() {
        let holds = |glob: &str, folder: &str| {
            let read = |glob: PathGlob| glob.holds(&format!("/w/p/{folder}"), Some(folder), None);
            let asked_of = |glob: &str| {
                let (folder, file) = (PathGlob::folder(glob), PathGlob::file(glob));
                (read(folder.unwrap()), read(file.unwrap()))
            };
            let (as_folder, as_file) = asked_of(glob);
            assert_ne!(
                asked_of(&format!("!{glob}")).0,
                as_folder,
                "!{glob} {folder}"
            );
            (as_folder, as_file)
        };
        // Held anew: the level before `/**` ends in a star.
        for (glob, folder) in [
            ("src/core/*/**", "src/core/http"),
            ("src/core/h*/**", "src/core/http"),
            ("src/*/*/**", "src/core/http"),
            ("**/h*/**", "src/core/http"),
        ] {
            assert_eq!(holds(glob, folder), (true, false), "{glob} {folder}");
        }
        // Held as before, and not held as before: below the folder, above it, one of another name,
        // one that opens with a dot, and a glob with no closing `/**`.
        for (glob, folder, held) in [
            ("src/core/*/**", "src/core/http/generated", true),
            ("src/core/http/**", "src/core/http", true),
            // By the root folder's own name, `p/src`.
            ("**/*/**", "src", true),
            ("src/core/*", "src/core/http", true),
            ("src/core/*/**", "src/core", false),
            ("src/core/h*/**", "src/core/db", false),
            ("src/core/*/**", "src/core/.cache", false),
            ("src/core/!(text)/**", "src/core", false),
            ("src/core/*", "src/core/http/generated", false),
            ("src/core/\\*/**", "src/core/http", false),
        ] {
            assert_eq!(holds(glob, folder), (held, held), "{glob} {folder}");
        }
    }

    /// The same project at a plain path and under a dot folder: `!**/deep/**` leaves `deep` out
    /// at both, where stock, negating each name alone, kept it under the dot folder (finding 6138).
    #[test]
    fn a_negated_glob_answers_the_same_wherever_the_project_sits() {
        let glob = PathGlob::file("!**/deep/**").unwrap();
        for checkout in ["/w/plain/repo", "/w/.cache/repo"] {
            let dir = format!("{checkout}/src/deep/nested");
            assert!(
                !glob.holds(&dir, Some("src/deep/nested"), Some("src/deep/nested")),
                "{checkout}"
            );
            let dir = format!("{checkout}/src/shallow");
            assert!(
                glob.holds(&dir, Some("src/shallow"), Some("src/shallow")),
                "{checkout}"
            );
        }
    }

    /// A negated project-relative glob leaves out what it names from the root; stock's absolute
    /// name, never `src/…`, kept every path.
    #[test]
    fn a_negated_project_relative_glob_leaves_out_what_it_names() {
        let glob = PathGlob::file("!src/**").unwrap();
        assert!(!glob.holds("/w/p/src/a", Some("src/a"), None));
        assert!(glob.holds("/w/p/test/a", Some("test/a"), None));
        assert!(glob.holds("/elsewhere/src/a", None, None));
    }

    /// A path inside the project is read by its names from the roots, not by the folders the
    /// checkout sits under (finding 6139): `**/test/**` names no file of a checkout at
    /// `/home/u/test/app`, and one at `/home/u/app/test/a.ts`; `**/app/**` names the project's own
    /// folder; a path outside both roots keeps its absolute name, and an absolute glob reads it.
    #[test]
    fn the_folders_above_the_checkout_are_no_name_of_its_files() {
        let test = PathGlob::file("**/test/**").unwrap();
        assert!(!test.holds(
            "/home/u/test/app/src/a.ts",
            Some("src/a.ts"),
            Some("src/a.ts")
        ));
        assert!(!test.holds("/home/u/test/app", Some(""), Some("")));
        assert!(test.holds(
            "/home/u/app/test/a.ts",
            Some("test/a.ts"),
            Some("test/a.ts")
        ));
        assert!(test.holds("/elsewhere/test/a.ts", None, None));
        let own = PathGlob::file("**/app/**").unwrap();
        assert!(own.holds(
            "/home/u/test/app/src/a.ts",
            Some("src/a.ts"),
            Some("src/a.ts")
        ));
        assert!(own.holds("/home/u/test/app", Some(""), Some("")));
        assert!(
            !PathGlob::file("app/**")
                .unwrap()
                .holds("/w/app/src/a", Some("src/a"), None)
        );
        let absolute = PathGlob::file("/home/u/test/**").unwrap();
        assert!(absolute.holds(
            "/home/u/test/app/src/a.ts",
            Some("src/a.ts"),
            Some("src/a.ts")
        ));
        let negated = PathGlob::file("!**/test/**").unwrap();
        assert!(negated.holds("/home/u/test/app/src/a.ts", Some("src/a.ts"), None));
        assert_eq!(super::name_under("/w/p", "/w/p"), Some(""));
        assert_eq!(super::name_under("/w/p", "/w/p/a"), Some("a"));
        assert_eq!(super::name_under("/w/p", "/w/pq/a"), None);
        assert_eq!(super::name_under("/", "/a"), Some("a"));
    }

    /// An import target is read as a path is (finding 6139): the resolved file by its names from
    /// the roots, the specifier, a `!` over all of them; the name a message names is
    /// `candidatesFor`'s first that holds, the primary for a negated glob.
    #[test]
    fn an_import_target_is_named_as_a_path_is() {
        use super::TargetName::{FromRoot, Primary, Specifier};
        let shared = PathGlob::import("**/shared/**").unwrap();
        let inside = Some((
            "/home/u/shared/app/src/a.ts",
            Some("src/a.ts"),
            Some("src/a.ts"),
        ));
        assert_eq!(shared.target(inside, None), None);
        let lib = Some((
            "/home/u/app/src/shared/a.ts",
            Some("src/shared/a.ts"),
            Some("src/shared/a.ts"),
        ));
        assert_eq!(shared.target(lib, None), Some(Primary));
        let pnpm = Some((
            "/r/node_modules/.pnpm/k/shared/i.js",
            None,
            Some("node_modules/.pnpm/k/shared/i.js"),
        ));
        assert_eq!(shared.target(pnpm, Some("k")), Some(Primary));
        assert_eq!(shared.target(None, Some("x/shared/y")), Some(Primary));
        let bare = PathGlob::import("fastify").unwrap();
        let types = Some((
            "/r/node_modules/@types/fastify/index.d.ts",
            None,
            Some("node_modules/@types/fastify/index.d.ts"),
        ));
        assert_eq!(bare.target(types, Some("fastify")), Some(Specifier));
        let relative = PathGlob::import("src/shared/**").unwrap();
        assert_eq!(relative.target(lib, None), Some(FromRoot));
        let not_x = PathGlob::import("!**/x/**").unwrap();
        let in_x = Some(("/w/p/src/x/a.ts", Some("src/x/a.ts"), Some("src/x/a.ts")));
        assert_eq!(not_x.target(in_x, Some("@p/x/a")), None);
        assert_eq!(not_x.target(lib, Some("@p/a")), Some(Primary));
        // A module of two names is found by either, and a `!` negates over both (bug 1240).
        let both = ["fs", "node:fs"];
        let node = |glob: &str| PathGlob::import(glob).unwrap().target(None, both);
        assert_eq!(node("node:*"), Some(Primary));
        assert_eq!(node("fs"), Some(Primary));
        assert_eq!(node("!node:*"), None);
        assert_eq!(bare.target(types, ["other", "fastify"]), Some(Specifier));
    }

    /// A `**/`-led glob names an import target by the root's own folder, from either root alone:
    /// `**/app/**` holds for a file of a project in `app` named from the tsconfig's folder only, and
    /// from the repository root only.
    #[test]
    fn an_import_target_is_named_by_either_root_s_own_folder() {
        use super::TargetName::Primary;
        let app = PathGlob::import("**/app/**").unwrap();
        let from_root = Some(("/home/u/test/app/src/a.ts", Some("src/a.ts"), None));
        assert_eq!(app.target(from_root, None), Some(Primary));
        let from_repo = Some(("/r/app/src/a.ts", None, Some("src/a.ts")));
        assert_eq!(app.target(from_repo, None), Some(Primary));
    }

    /// A project-relative glob reads a path inside the tsconfig's folder by its name from there,
    /// never by its absolute name, even where the glob could match that (`@(/w/p|x)/**`).
    #[test]
    fn a_project_relative_glob_never_reads_the_absolute_name_inside_the_root() {
        let glob = PathGlob::file("@(/w/p|x)/**").unwrap();
        assert!(glob.reads_root());
        assert!(!glob.holds("/w/p/a", Some("a"), None));
        assert!(glob.holds("/w/p/x/a", Some("x/a"), None));
        assert!(
            glob.holds("/w/p/a", None, None),
            "outside: the absolute name"
        );
        let import = PathGlob::import("@(/w/p|x)/**").unwrap();
        assert_eq!(import.target(Some(("/w/p/a", Some("a"), None)), None), None);
    }

    /// The paths that [`braces_hold_for_what_each_of_their_globs_holds_for`] asks, in a project at
    /// `/w/r/p` in the repository `/w/r`, and one outside it: files, and folders for a folder's glob.
    const PATHS: [&str; 13] = [
        "/w/r/p/src/a/x.ts",
        "/w/r/p/src/a",
        "/w/r/p/src/a/in",
        "/w/r/p/src/b/x.ts",
        "/w/r/p/src/b",
        "/w/r/p/a/x.ts",
        "/w/r/p/a",
        "/w/r/p/b/x.ts",
        "/w/r/p/src/c",
        "/w/r/p/p.ts",
        "/w/r/q/a/x.ts",
        "/w/r/q/a",
        "/elsewhere/a/x.ts",
    ];

    /// eess bug 1225: a glob with braces holds for what the globs that they make hold for, each by
    /// itself, asked in each way that a path glob is; with a `!`, for the rest. Of each there is a path
    /// that the glob as it is written does not hold for.
    #[test]
    fn braces_hold_for_what_each_of_their_globs_holds_for() {
        type Read = fn(&str) -> Result<PathGlob, String>;
        type Asked = fn(&PathGlob, &str) -> bool;
        const READS: [Read; 3] = [PathGlob::file, PathGlob::folder, PathGlob::import];
        fn names(path: &str) -> (Option<&str>, Option<&str>) {
            let under = super::name_under;
            (under("/w/r/p", path), under("/w/r", path))
        }
        const ASKED: [Asked; 3] = [
            |glob, path| glob.holds(path, names(path).0, names(path).1),
            |glob, path| glob.holds_named(path, names(path).0, names(path).1),
            |glob, path| {
                let target = Some((path, names(path).0, names(path).1));
                glob.target(target, None).is_some()
            },
        ];
        for (glob, made) in [
            // Another beginning than the brace's own, or two of them.
            (
                "{/w/r/p/src/a/**,/w/r/p/src/b/**}",
                &["/w/r/p/src/a/**", "/w/r/p/src/b/**"][..],
            ),
            ("{src/a/**,/w/r/p/src/b/*}", &["src/a/**", "/w/r/p/src/b/*"]),
            // A `**/` that opens a half, for a folder at the root and for one beside the project.
            ("{**/a/**,**/none/**}", &["**/a/**", "**/none/**"]),
            ("{**/a,**/b}/**", &["**/a/**", "**/b/**"]),
            // A `/**` that closes a half, for the folder itself.
            ("{src/a/**,src/b/**}", &["src/a/**", "src/b/**"]),
            ("src/{a/**,b/**}", &["src/a/**", "src/b/**"]),
            // A `../` in a half is no range over the rest.
            ("{src/a/**,../q/**}", &["src/a/**", "../q/**"]),
            // Braces in braces, and more than one of them.
            (
                "{/w/r/p/{src/a,b}/**,src/b/**}",
                &["/w/r/p/src/a/**", "/w/r/p/b/**", "src/b/**"],
            ),
            (
                "{**/a,**/b}/{*,x}.ts",
                &["**/a/*.ts", "**/a/x.ts", "**/b/*.ts", "**/b/x.ts"],
            ),
        ] {
            let mut more = 0;
            for read in READS {
                let (whole, negated) = (read(glob).unwrap(), read(&format!("!{glob}")).unwrap());
                let written = PathGlob {
                    made: Vec::new(),
                    ..read(glob).unwrap()
                };
                let made: Vec<PathGlob> = made.iter().map(|one| read(one).unwrap()).collect();
                for asked in ASKED {
                    for path in PATHS {
                        let by_itself = made.iter().any(|one| asked(one, path));
                        assert_eq!(asked(&whole, path), by_itself, "{glob} {path}");
                        assert_eq!(asked(&negated, path), !by_itself, "!{glob} {path}");
                        more += usize::from(by_itself && !asked(&written, path));
                    }
                }
            }
            assert!(more > 0, "{glob} holds for no more than it does as written");
        }
    }

    /// What a glob with braces holds for as it is written stays: a `*/` that opens a half is read from
    /// the project's folder there, and by itself from the top of the disk.
    #[test]
    fn braces_hold_for_what_they_do_as_written() {
        let glob = PathGlob::file("{*/a/**,none}").unwrap();
        assert!(glob.holds("/w/p/src/a/x", Some("src/a/x"), None));
        let by_itself = PathGlob::file("*/a/**").unwrap();
        assert!(!by_itself.holds("/w/p/src/a/x", Some("src/a/x"), None));
        // A `!` in the braces is a letter there, and leaves nothing out.
        let glob = PathGlob::file("{!src/a/**,src/b/**}").unwrap();
        assert!(!glob.holds("/w/p/src/c/x", Some("src/c/x"), None));
        assert!(glob.holds("/w/p/src/b/x", Some("src/b/x"), None));
    }

    /// Braces with a `../` in them are not read as written: picomatch makes a class of letters of them,
    /// which would find a package of one.
    #[test]
    fn braces_with_a_step_up_are_no_class_of_letters() {
        let finds = |glob: &str| {
            PathGlob::import(glob)
                .unwrap()
                .target(None, ["q"])
                .is_some()
        };
        assert!(!finds("{../q,b}") && finds("{../b,q}"));
        assert!(finds("{a..z}"));
    }

    /// An import that two halves name each by another name holds by the first of its names.
    #[test]
    fn an_import_holds_by_the_first_name_that_any_half_names() {
        use super::TargetName;
        let file = "/w/p/node_modules/zod/index.d.ts";
        let zod = Some((file, Some("node_modules/zod/index.d.ts"), None));
        for (glob, name) in [
            ("{zod,**/zod/*}", TargetName::Primary),
            ("{**/zod/*,zod}", TargetName::Primary),
            ("{none,zod}", TargetName::Specifier),
        ] {
            let found = PathGlob::import(glob).unwrap().target(zod, ["zod"]);
            assert_eq!(found, Some(name), "{glob}");
        }
    }

    /// The dead-glob diagnosis reads one that braces make by the names that it is read by: `*/a/**`
    /// and `./a/**` name nothing in a selection, and do not keep the glob alive.
    #[test]
    fn a_half_at_fault_keeps_no_glob_alive() {
        let any = |glob: &str| {
            let glob = PathGlob::file(glob).unwrap();
            glob.holds_any("/w/p/src/a/x", Some("src/a/x"), Some("src/a/x"))
        };
        assert!(any("./src/a/**") && any("*/a/**"));
        assert!(!any("{./src/a/**,none}") && !any("{./src/a/**,*/none/**}"));
        assert!(any("{**/a/**,none}") && any("{src/a/**,none}") && any("{/w/p/src/**,none}"));
    }

    /// A root at `/` has no folder of its own to name: `**//x/**` matches `/x/a` but not `x/a`,
    /// the name of `/x/a` from that root.
    #[test]
    fn a_root_at_the_top_has_no_own_folder_name() {
        let glob = PathGlob::file("**//x/**").unwrap();
        assert!(!glob.holds("/x/a", Some("x/a"), Some("x/a")));
        assert!(glob.holds("/x/a", None, None), "outside: the absolute name");
        // A root's own folder is named from its own name, not from the separator before it.
        let own = PathGlob::file("**//app/**").unwrap();
        assert!(!own.holds("/w/app/src/a", Some("src/a"), Some("src/a")));
    }

    /// The disk set names a path from both roots for a glob that reads the tsconfig's folder
    /// ([`PathGlob::holds_named`]); the dead-glob diagnosis reads the name from the tsconfig's
    /// folder whatever the spelling ([`PathGlob::holds_any`]).
    #[test]
    fn the_disk_set_and_the_dead_glob_diagnosis_read_their_own_names() {
        let project = PathGlob::file("apps/api/**").unwrap();
        assert!(!project.holds("/r/.w/apps/api/a", Some("a"), Some("apps/api/a")));
        assert!(project.holds_named("/r/.w/apps/api/a", Some("a"), Some("apps/api/a")));
        let segment = PathGlob::file("*/x/**").unwrap();
        assert!(!segment.holds("/abs/q/x/a", Some("q/x/a"), None));
        assert!(segment.holds_any("/abs/q/x/a", Some("q/x/a"), None));
    }

    /// Each spelling reads its own names: the absolute path always, the root's for a
    /// project-relative or `**/`-led glob, the repository's for a `**/`-led one only.
    #[test]
    fn each_spelling_reads_its_own_names() {
        let absolute = PathGlob::file("/w/p/src/**").unwrap();
        assert!(!absolute.reads_root());
        assert!(absolute.holds("/w/p/src/a", None, None));
        let project = PathGlob::file("apps/api/**").unwrap();
        assert!(project.reads_root());
        assert!(!project.holds("/r/.w/apps/api/a", Some("a"), Some("apps/api/a")));
        let anywhere = PathGlob::file("**/apps/api/**").unwrap();
        assert!(anywhere.holds("/r/.w/apps/api/a", Some("a"), Some("apps/api/a")));
        assert!(!PathGlob::file("*/x/**").unwrap().reads_root());
        assert!(!PathGlob::file("../x/**").unwrap().reads_root());
        assert!(PathGlob::file("!(x)/**").unwrap().reads_root());
    }
}
