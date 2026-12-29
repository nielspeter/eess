//! A source file of a project that cannot be read (bug 0910): the project is refused, as one whose
//! tsconfig cannot be read is, by the file, what the system says of it and what to do. Read as a file
//! with no code, every rule passed over it. So is one the parser gives up on (bugs 1163 and 1164), by the
//! line and what the parser met there: its text is read, and what is in it nobody knows.
//!
//! It is any file the project holds, whether a tsconfig takes it in, by `files` or by `include`, or only
//! an import or a reference reaches it (bug 0945). TypeScript's compiler fails on the first (TS6053) and
//! can accept the second (`import './x.js'` alone), but it never claims to have checked `x`, and a rule
//! over the project does. A package's file in `node_modules` is not the project's: no read of it comes
//! here (bug 0952).
use std::io::{Error, ErrorKind};
use std::path::Path;

use eess_kernel::apply_fixes::FsError;

use super::{ReadModule, parent};
use crate::disk::Door;
use crate::reader;
use crate::tsconfig::Config;

/// The reason such a refusal is named by, of the closed list (ADR-025 clause 5). A refusal is one text
/// here, as every reason a project is refused by is, so it opens with it, `source-file-not-read: …`,
/// and the kernel's host reads it there.
pub const SOURCE_FILE_NOT_READ: &str = "source-file-not-read";

/// A source file of the project, and what reading it answered.
pub(super) struct Unread {
    path: String,
    why: Why,
}

enum Why {
    /// The system's answer.
    System(Error),
    /// The parser's: the line, and what it met there.
    Parser(usize, String),
}

impl Unread {
    pub(super) fn new(path: &str, error: Error) -> Unread {
        Unread {
            path: path.to_string(),
            why: Why::System(error),
        }
    }
}

/// A file the parser gave up on, the line, and what it met there.
type GivenUpOn = (String, usize, String);

/// The files of a project the parser gave up on.
pub(super) type GivenUp = Vec<GivenUpOn>;

/// The facts of a file as read, or that the parser gave up on it. Of the files only an import leads to, one
/// of a kind TypeScript reads: a stylesheet can be such a file, which no rule looks into. One the project
/// itself takes in (`taken_in`) is a source file whatever it is called: `files` can name `X.TS` or `bin/cli`.
fn parsed(
    facts: reader::Facts,
    taken_in: impl FnOnce(&str) -> bool,
) -> Result<reader::Facts, GivenUpOn> {
    match &facts.gave_up {
        Some(gave_up) if reader::json::is_source(&facts.file) || taken_in(&facts.file) => {
            let (line, said) = (gave_up.line(&facts.source), gave_up.said.clone());
            Err((facts.file, line, said))
        }
        _ => Ok(facts),
    }
}

/// [`parsed`], of a file of the project of `configs`, read from disk.
pub(super) fn whole(facts: reader::Facts, configs: &[Config]) -> Result<reader::Facts, Unread> {
    let taken_in = |path: &str| configs.iter().any(|c| c.files.iter().any(|f| f == path));
    parsed(facts, taken_in).map_err(|(path, line, said)| Unread {
        path,
        why: Why::Parser(line, said),
    })
}

/// How many files the parser gave up on are named; the rest are counted.
const NAMED: usize = 10;

/// Why a project is refused that holds `files` the parser gave up on, all in one, so that nobody mends them
/// one run at a time. `left_out`: how a file is left out of such a project.
fn not_parsed(files: &[GivenUpOn], left_out: &str) -> String {
    let mut named: Vec<String> = files
        .iter()
        .take(NAMED)
        .map(|(path, line, said)| format!("  {path}:{line}: {said}"))
        .collect();
    if files.len() > NAMED {
        named.push(format!("  and {} more", files.len() - NAMED));
    }
    let (these, them) = match files.len() {
        1 => ("a source file".to_string(), "it"),
        n => (format!("{n} source files"), "them"),
    };
    format!(
        "this project holds {these} that eess-ts could not parse. No rule was judged, since what a rule forbids may stand in {them}:\n{}\nFix: mend what stands there. TypeScript's compiler names the same place where it is an error to it. Where it finds none, do what the line says; where that says nothing to do, this is a limit of eess, so please report it with this message. To have the rules judged without {them}, {left_out}",
        named.join("\n")
    )
}

/// The files of a project the host holds, or why it is refused: the parser gave up on some.
pub(crate) fn held_parsed(read: Vec<reader::Facts>) -> Result<Vec<reader::Facts>, String> {
    let mut whole = Vec::with_capacity(read.len());
    let mut given_up = Vec::new();
    for facts in read {
        // What a caller put in by hand and what an import led to look alike here.
        match parsed(facts, |_| false) {
            Ok(facts) => whole.push(facts),
            Err(gave_up) => given_up.push(gave_up),
        }
    }
    if given_up.is_empty() {
        return Ok(whole);
    }
    let left_out = "remove each from the ts-morph project the rules are given (`project.removeSourceFile(…)`).";
    Err(format!(
        "{SOURCE_FILE_NOT_READ}: {}",
        not_parsed(&given_up, left_out)
    ))
}

/// Why the project of `configs` is refused, where the parser gave up on some of its files: all of them, those
/// only an import reaches too.
pub(super) fn all_parsed(given_up: &[GivenUpOn], configs: &[Config]) -> Result<(), String> {
    let Some((path, ..)) = given_up.first() else {
        return Ok(());
    };
    let taken_in = configs.iter().find(|c| c.files.contains(path));
    let config = &taken_in.unwrap_or(&configs[0]).path;
    let them = if given_up.len() == 1 { "it" } else { "them" };
    // `exclude` takes nothing out of what `files` names.
    let named = |path: &String| {
        let mut listed = configs.iter().flat_map(|c| &c.files[..c.listed]);
        listed.any(|file| file == path)
    };
    let how = match given_up.iter().filter(|(path, ..)| named(path)).count() {
        0 => format!("by `exclude` in {config}"),
        n if n == given_up.len() => {
            format!("by taking {them} out of `files` in {config}, or in a tsconfig it extends")
        }
        _ => {
            format!("by `exclude` in {config}, or out of `files` where a tsconfig names them there")
        }
    };
    let left_out = format!(
        "leave {them} out of the project: {how}, and by importing {them} from no file that stays in it."
    );
    Err(format!(
        "{SOURCE_FILE_NOT_READ}: {config}: {}",
        not_parsed(given_up, &left_out)
    ))
}

/// The modules of `read`, or why the project of `configs` is refused: its reason's name, the first of its
/// files that could not be read, how many more there are, and what to do about the first, on a line of
/// its own. One the parser gave up on is kept in `given_up`, for [`all_parsed`].
///
/// One that is not there refuses only where a tsconfig takes it in. An import leads to a file that was
/// there when it was resolved, so one gone since is an import of nothing, which the next read sees.
pub(super) fn all_read(
    read: Vec<Result<ReadModule, Unread>>,
    configs: &[Config],
    door: Door,
    given_up: &mut GivenUp,
) -> Result<Vec<ReadModule>, String> {
    let mut modules = Vec::with_capacity(read.len());
    let mut unread = Vec::new();
    for module in read {
        let (path, error) = match module {
            Ok(module) => {
                modules.push(module);
                continue;
            }
            Err(Unread {
                path,
                why: Why::Parser(line, said),
            }) => {
                given_up.push((path, line, said));
                continue;
            }
            Err(Unread {
                path,
                why: Why::System(error),
            }) => (path, error),
        };
        match configs.iter().find(|c| c.files.contains(&path)) {
            None if error.kind() == ErrorKind::NotFound => {
                modules.push((reader::unread(&path), Vec::new(), Vec::new(), None));
            }
            taken_in => unread.push((taken_in, path, error)),
        }
    }
    let more = match unread.len() {
        0 | 1 => String::new(),
        n => format!(" (and {} more)", n - 1),
    };
    let Some((taken_in, path, error)) = unread.into_iter().next() else {
        return Ok(modules);
    };
    let config = taken_in.unwrap_or(&configs[0]);
    let fix = remedy(&path, &error, config, door);
    let folder = error.kind() == ErrorKind::IsADirectory;
    let (_, _, reason) = FsError {
        error,
        syscall: if folder { "read" } else { "open" },
        path: Some(path),
    }
    .node();
    Err(format!(
        "{SOURCE_FILE_NOT_READ}: {}: this project holds a source file that cannot be read, so no rule can judge the project: {reason}{more}\nFix: {fix}",
        config.path
    ))
}

/// What to do about the file at `path`, of the project of `config`, which reading answered with `error`.
fn remedy(path: &str, error: &Error, config: &Config, door: Door) -> String {
    let kind = error.kind();
    if kind == ErrorKind::PermissionDenied {
        return "give the user who runs eess-ts permission to read the file and to enter its folder. If no rule should judge it, take it out of the project instead: in the tsconfig, and by importing it from no file of the project.".to_string();
    }
    if kind == ErrorKind::NotFound && not_utf8(path, door) {
        return "rename the file. Its name is not UTF-8 (each byte that does not decode is shown as \u{fffd}), so neither eess-ts nor TypeScript's compiler can open it.".to_string();
    }
    let named = config.files.iter().take(config.listed).any(|f| f == path);
    match (named, kind) {
        (true, ErrorKind::NotFound | ErrorKind::NotADirectory) => format!(
            "correct the name or take it out: `files` in {}, or in a tsconfig it extends, names this file, and it is not there. If a build step generates the file, run that step first.",
            config.path
        ),
        (true, ErrorKind::IsADirectory) => format!(
            "name the folder's files, or move the folder to `include`: `files` in {}, or in a tsconfig it extends, names a folder.",
            config.path
        ),
        (false, ErrorKind::NotFound) => "run the check again. The file was there when the project's files were listed and gone when it was read: something changed them in between.".to_string(),
        _ => "clear what the system reports, then run the check again.".to_string(),
    }
}

/// Whether the folder of `path` holds an entry that is written so only because its name is not UTF-8.
fn not_utf8(path: &str, door: Door) -> bool {
    path.contains('\u{fffd}')
        && door
            .read_dir(Path::new(&parent(path)))
            .is_ok_and(|entries| {
                entries
                    .iter()
                    .any(|entry| entry.to_str().is_none() && entry.to_string_lossy() == path)
            })
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use super::{ErrorKind, SOURCE_FILE_NOT_READ, Unread, all_read};
    use crate::disk::plain;
    use crate::project::{Project, load};
    use crate::reader::Matchers;
    use crate::tsconfig;

    /// A project folder of its own, made with `src/good.ts` and removed at the end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str, tsconfig: &str) -> Folder {
            let dir = std::env::temp_dir().join(format!("eess-0910-{name}-{}", std::process::id()));
            std::fs::create_dir_all(dir.join("src")).unwrap();
            let folder = Folder(std::fs::canonicalize(dir).unwrap());
            folder.write("tsconfig.json", tsconfig);
            folder.write("src/good.ts", "export const good = 1\n");
            folder
        }
        fn write(&self, path: &str, text: &str) {
            std::fs::write(self.0.join(path), text).unwrap();
        }
        fn mode(&self, path: &str, mode: u32) {
            let permissions = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(self.0.join(path), permissions).unwrap();
        }
        fn path(&self, path: &str) -> String {
            self.0.join(path).to_string_lossy().into_owned()
        }
        fn load(&self) -> Result<Project, String> {
            let config = tsconfig::read(&self.path("tsconfig.json")).unwrap();
            load(&[config], false, &Matchers::none())
        }
        /// Why the project is refused, after the reason's name: what it says and its remedy.
        fn refused(&self) -> (String, String) {
            let said = self.load().err().expect("a refusal");
            let (name, said) = said.split_once(": ").expect("a reason's name");
            assert_eq!(name, SOURCE_FILE_NOT_READ, "{said}");
            let (reason, fix) = said.split_once("\nFix: ").expect("a remedy");
            (reason.to_string(), fix.to_string())
        }
        /// The project's files, by their names.
        fn files(&self) -> Vec<String> {
            let project = self.load().unwrap();
            let name = |path: &str| path.rsplit('/').next().unwrap().to_string();
            project.files.iter().map(|f| name(&f.path)).collect()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const SRC: &str = r#"{ "include": ["src"] }"#;

    /// Whether `path` can be read all the same: whoever runs as root reads any file, so a test of a
    /// file that may not be read has nothing to say there, and says so.
    fn reads_all_the_same(folder: &Folder, path: &str) -> bool {
        let reads = std::fs::read(folder.0.join(path)).is_ok();
        if reads {
            eprintln!("not tested: this user reads a file of mode 000 (root)");
        }
        reads
    }

    #[test]
    fn a_project_with_a_file_that_may_not_be_read_is_refused_by_its_name() {
        let folder = Folder::new("denied", SRC);
        for file in ["src/a.ts", "src/b.ts", "src/c.ts"] {
            folder.write(file, "eval('1')\n");
            folder.mode(file, 0o000);
        }
        if reads_all_the_same(&folder, "src/a.ts") {
            return;
        }
        let (reason, fix) = folder.refused();
        let (tsconfig, file) = (folder.path("tsconfig.json"), folder.path("src/a.ts"));
        assert!(reason.starts_with(&format!("{tsconfig}: ")), "{reason}");
        assert!(
            reason.ends_with(&format!(
                "EACCES: permission denied, open '{file}' (and 2 more)"
            )),
            "{reason}"
        );
        assert!(
            fix.contains("permission to read the file and to enter its folder"),
            "{fix}"
        );
        for file in ["src/a.ts", "src/b.ts", "src/c.ts"] {
            folder.mode(file, 0o644);
        }
        assert_eq!(folder.files(), ["a.ts", "b.ts", "c.ts", "good.ts"]);
    }

    /// A folder that may be listed and not entered: its files are the project's, and none can be read
    /// (TypeScript's compiler says so too, TS6053). A link whose target may not be asked about is one
    /// the compiler passes over.
    #[test]
    fn a_file_in_a_folder_that_may_not_be_entered_refuses_and_a_link_into_one_does_not() {
        let folder = Folder::new("not-entered", SRC);
        std::fs::create_dir_all(folder.0.join("src/sub")).unwrap();
        std::fs::create_dir_all(folder.0.join("other")).unwrap();
        folder.write("src/sub/a.ts", "eval('1')\n");
        folder.write("other/real.ts", "export const real = 1\n");
        std::os::unix::fs::symlink("../other/real.ts", folder.0.join("src/link.ts")).unwrap();
        folder.mode("src/sub", 0o444);
        folder.mode("other", 0o000);
        if reads_all_the_same(&folder, "src/sub/a.ts") {
            return;
        }
        let refused = folder.refused();
        folder.mode("src/sub", 0o755);
        let files = folder.files();
        folder.mode("other", 0o755);
        let file = folder.path("src/sub/a.ts");
        assert!(
            refused.0.ends_with(&format!("open '{file}'")),
            "{refused:?}"
        );
        assert_eq!(files, ["good.ts", "a.ts"]);
    }

    #[test]
    fn a_project_with_a_file_whose_name_is_not_utf8_is_refused_by_its_name() {
        let folder = Folder::new("not-utf8", SRC);
        let name = folder.0.join("src").join(OsStr::from_bytes(b"caf\xe9.ts"));
        if let Err(refused) = std::fs::write(&name, "eval('1')\n") {
            // macOS takes no such name, so there is no such file to pass over.
            eprintln!("not tested: this file system takes no name that is not UTF-8 ({refused})");
            return;
        }
        let (reason, fix) = folder.refused();
        let shown = folder.path("src/caf\u{fffd}.ts");
        assert!(
            reason.ends_with(&format!(
                "ENOENT: no such file or directory, open '{shown}'"
            )),
            "{reason}"
        );
        assert!(
            fix.starts_with("rename the file. Its name is not UTF-8"),
            "{fix}"
        );
    }

    /// What `files` names and the disk does not hold, as the compiler refuses it (TS6053), and a
    /// folder it names; the tsconfig that names it is said.
    #[test]
    fn a_project_whose_files_names_what_is_no_file_is_refused() {
        let folder = Folder::new(
            "listed",
            r#"{ "include": ["src"], "files": ["src/gone.ts"] }"#,
        );
        let tsconfig = folder.path("tsconfig.json");
        let (reason, fix) = folder.refused();
        assert!(
            reason.contains("ENOENT: no such file or directory"),
            "{reason}"
        );
        assert!(
            fix.contains(&format!(
                "`files` in {tsconfig}, or in a tsconfig it extends, names this file"
            )),
            "{fix}"
        );
        std::fs::create_dir_all(folder.0.join("src/gone.ts")).unwrap();
        let (reason, fix) = folder.refused();
        let path = folder.path("src/gone.ts");
        assert!(
            reason.ends_with(&format!(
                "EISDIR: illegal operation on a directory, read '{path}'"
            )),
            "{reason}"
        );
        assert!(fix.ends_with("names a folder."), "{fix}");
        // What no other remedy is for: a link to itself.
        std::fs::remove_dir(folder.0.join("src/gone.ts")).unwrap();
        std::os::unix::fs::symlink("gone.ts", folder.0.join("src/gone.ts")).unwrap();
        let (reason, fix) = folder.refused();
        assert!(
            reason.ends_with(&format!(
                "ELOOP: too many symbolic links encountered, open '{path}'"
            )),
            "{reason}"
        );
        assert!(fix.starts_with("clear what the system reports"), "{fix}");
    }

    /// Of a workspace's tsconfigs, the one that holds the file is named.
    #[test]
    fn a_workspace_is_refused_by_the_tsconfig_that_holds_the_file() {
        let good = Folder::new("workspace-good", SRC);
        let bad = Folder::new("workspace-bad", r#"{ "files": ["src/gone.ts"] }"#);
        let paths = [good.path("tsconfig.json"), bad.path("tsconfig.json")];
        let configs = paths.each_ref().map(|path| tsconfig::read(path).unwrap());
        let said = load(&configs, true, &Matchers::none()).err().unwrap();
        assert!(
            said.starts_with(&format!("{SOURCE_FILE_NOT_READ}: {}: ", paths[1])),
            "{said}"
        );
    }

    /// A name in `files` with no extension is the file with one added, as the compiler finds it.
    #[test]
    fn a_name_in_files_with_no_extension_is_the_file_with_one() {
        let folder = Folder::new("no-extension", r#"{ "files": ["src/good", "types"] }"#);
        folder.write("types.d.ts", "declare const t: number\n");
        let mut files = folder.files();
        files.sort();
        assert_eq!(files, ["good.ts", "types.d.ts"]);
    }

    /// A file gone between the listing and the read: the project changed while it was read, so this
    /// read of it is refused, and the next one lists the files anew.
    #[test]
    fn a_file_gone_before_it_is_read_refuses_that_read_alone() {
        let folder = Folder::new("gone", SRC);
        folder.write("src/late.ts", "export const late = 1\n");
        let config = tsconfig::read(&folder.path("tsconfig.json")).unwrap();
        std::fs::remove_file(folder.0.join("src/late.ts")).unwrap();
        let said = load(&[config], false, &Matchers::none()).err().unwrap();
        assert!(said.contains("\nFix: run the check again."), "{said}");
        assert_eq!(folder.files(), ["good.ts"]);
    }

    /// Bug 0945: a file no tsconfig takes in, that an import, a reference or a type root reaches, is the
    /// project's, and a rule can be asked of it. It counts once, however many files import it.
    #[test]
    fn a_file_only_reached_that_may_not_be_read_refuses_and_counts_once() {
        let folder = Folder::new(
            "reached",
            r#"{ "include": ["src"], "compilerOptions": { "resolveJsonModule": true, "types": ["t"], "typeRoots": ["types"] } }"#,
        );
        for dir in ["lib", "types/t"] {
            std::fs::create_dir_all(folder.0.join(dir)).unwrap();
        }
        let reached = [
            ("lib/a.ts", "eval('1')\n"),
            ("lib/data.json", "{}\n"),
            ("lib/ref.d.ts", "declare const r: number\n"),
            ("types/t/index.d.ts", "declare const t: number\n"),
        ];
        for (file, text) in reached {
            folder.write(file, text);
        }
        for importer in ["src/one.ts", "src/two.ts", "src/three.ts"] {
            folder.write(importer, "import '../lib/a.js'\n");
        }
        folder.write(
            "src/good.ts",
            "/// <reference path=\"../lib/ref.d.ts\" />\nimport data from '../lib/data.json'\n",
        );
        for (file, _) in reached {
            folder.mode(file, 0o000);
            if reads_all_the_same(&folder, file) {
                return;
            }
            let (reason, _) = folder.refused();
            let path = folder.path(file);
            assert!(
                reason.ends_with(&format!("EACCES: permission denied, open '{path}'")),
                "{reason}"
            );
            folder.mode(file, 0o644);
        }
        for file in ["lib/a.ts", "lib/data.json"] {
            folder.mode(file, 0o000);
        }
        let (reason, _) = folder.refused();
        assert!(reason.ends_with(" (and 1 more)"), "{reason}");
    }

    /// Only a file that is there: an import of nothing is no file of the project, nor is one whose file
    /// went between its resolution and the read.
    #[expect(
        clippy::disallowed_methods,
        reason = "a read that answered is made up here, so there is no project's read to ask through"
    )]
    #[test]
    fn an_import_of_a_file_that_is_not_there_refuses_nothing() {
        let folder = Folder::new("absent", SRC);
        folder.write("src/good.ts", "import '../lib/gone.js'\n");
        assert_eq!(folder.files(), ["good.ts"]);
        let config = tsconfig::read(&folder.path("tsconfig.json")).unwrap();
        let answered = |kind: std::io::ErrorKind| {
            let gone = Unread::new(&folder.path("lib/gone.ts"), kind.into());
            all_read(
                vec![Err(gone)],
                std::slice::from_ref(&config),
                plain(),
                &mut Vec::new(),
            )
            .map(|m| m.len())
        };
        assert_eq!(answered(ErrorKind::NotFound), Ok(1));
        assert!(answered(ErrorKind::PermissionDenied).is_err());
    }

    /// Only a file a rule can be asked of: a package's in `node_modules` is none of the project's (what
    /// is lost where one cannot be read is bug 0952).
    #[test]
    fn a_packages_file_that_may_not_be_read_refuses_nothing() {
        let folder = Folder::new("package", SRC);
        std::fs::create_dir_all(folder.0.join("node_modules/dep")).unwrap();
        folder.write(
            "node_modules/dep/package.json",
            r#"{ "name": "dep", "version": "1.0.0", "types": "./index.d.ts" }"#,
        );
        folder.write("node_modules/dep/index.d.ts", "export declare const d: 1\n");
        folder.write(
            "src/good.ts",
            "import { d } from 'dep'\nexport const e = d\n",
        );
        folder.mode("node_modules/dep/index.d.ts", 0o000);
        if reads_all_the_same(&folder, "node_modules/dep/index.d.ts") {
            return;
        }
        assert_eq!(folder.files(), ["good.ts"]);
    }

    /// What the compiler passes over is not a file of the project: a link that leads nowhere or to
    /// itself, a pipe, a socket, a folder named like a file, a file the tsconfig excludes.
    #[test]
    fn what_the_compiler_passes_over_refuses_nothing() {
        let folder = Folder::new(
            "over",
            r#"{ "include": ["src"], "exclude": ["src/excluded.ts"] }"#,
        );
        let at = |name: &str| folder.0.join("src").join(name);
        std::os::unix::fs::symlink("nowhere.ts", at("broken.ts")).unwrap();
        std::os::unix::fs::symlink("loop.ts", at("loop.ts")).unwrap();
        std::fs::create_dir_all(at("folder.ts")).unwrap();
        let _socket = std::os::unix::net::UnixListener::bind(at("s.ts")).unwrap();
        assert!(
            std::process::Command::new("mkfifo")
                .arg(at("pipe.ts"))
                .status()
                .is_ok_and(|s| s.success())
        );
        folder.write("src/excluded.ts", "eval('1')\n");
        folder.mode("src/excluded.ts", 0o000);
        // The list first: a pipe in it would be read, and no one writes to it, so that never ends.
        let listed = tsconfig::read(&folder.path("tsconfig.json")).unwrap().files;
        assert_eq!(listed, [folder.path("src/good.ts")]);
        assert_eq!(folder.files(), ["good.ts"]);
    }

    /// Bug 1163: the files the parser gives up on are named all at once, ten of them, each by its line, and
    /// among them the one only an import reaches, with the way to have the rules judged without them.
    #[test]
    fn a_project_with_files_the_parser_gives_up_on_is_refused_by_all_of_them() {
        let folder = Folder::new("given-up", r#"{ "include": ["src"], "exclude": ["out"] }"#);
        std::fs::create_dir_all(folder.0.join("out")).unwrap();
        folder.write("out/far.ts", "\n\nconst = 1\n");
        folder.write("src/good.ts", "import '../out/far'\n");
        let (reason, fix) = folder.refused();
        let (tsconfig, far) = (folder.path("tsconfig.json"), folder.path("out/far.ts"));
        assert!(
            reason.starts_with(&format!(
                "{tsconfig}: this project holds a source file that eess-ts could not parse."
            )),
            "{reason}"
        );
        assert!(reason.contains(&format!("\n  {far}:3: ")), "{reason}");
        assert!(
            fix.ends_with(&format!(
                "leave it out of the project: by `exclude` in {tsconfig}, and by importing it from no file that stays in it."
            )),
            "{fix}"
        );

        for n in 10..21 {
            folder.write(&format!("src/b{n}.ts"), "const = 1\n");
        }
        let (reason, _) = folder.refused();
        assert!(reason.contains("holds 12 source files"), "{reason}");
        let named: Vec<&str> = reason.lines().skip(1).collect();
        assert_eq!(named.len(), 11, "{reason}");
        for (line, n) in named.iter().zip(10..20) {
            let file = folder.path(&format!("src/b{n}.ts"));
            assert!(line.starts_with(&format!("  {file}:1: ")), "{line}");
        }
        assert_eq!(named[10], "  and 2 more");
    }

    /// Bug 1163: a package's file is none of the project's, and of a stylesheet the parser's word says
    /// nothing.
    #[test]
    fn a_file_given_up_on_that_is_no_source_file_of_the_project_refuses_nothing() {
        let folder = Folder::new("given-up-package", SRC);
        std::fs::create_dir_all(folder.0.join("node_modules/dep")).unwrap();
        folder.write(
            "node_modules/dep/package.json",
            r#"{ "name": "dep", "version": "1.0.0", "types": "./index.d.ts" }"#,
        );
        folder.write("node_modules/dep/index.d.ts", "const = 1\n");
        folder.write(
            "src/good.ts",
            "import { d } from 'dep'\nexport const e = d\n",
        );
        assert_eq!(folder.files(), ["good.ts"]);

        let read = |file: &str| {
            let facts =
                crate::reader::read_held(file, ".a { color: red }".to_string(), &Matchers::none());
            super::held_parsed(vec![facts]).map(|files| files.len())
        };
        assert_eq!(read("/p/a.css"), Ok(1));
        let refused = read("/p/a.ts").unwrap_err();
        assert!(refused.contains("/p/a.ts:1: "), "{refused}");
        assert!(refused.contains("removeSourceFile"), "{refused}");
    }
}
