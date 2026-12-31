//! `glob-syntax.ts`: the one owner of the glob-text rules (eess plan 0456). A fault here is
//! decidable from a glob's text alone, with nothing to compare against. eess-ts narrows it for its
//! three bases (`absolute`, `tsconfig-relative`, `normalized`); eess-md calls it with
//! `repo-relative`, for a dialect that matches a glob against a repository-relative POSIX path.
use std::ops::Range;

/// `TextBase`: the root `GlobBase`s and `repo-relative`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextBase {
    Absolute,
    TsconfigRelative,
    Normalized,
    RepoRelative,
}

impl TextBase {
    /// The base by its name in eess; `None` for a name eess does not have.
    pub fn parse(name: &str) -> Option<TextBase> {
        match name {
            "absolute" => Some(TextBase::Absolute),
            "tsconfig-relative" => Some(TextBase::TsconfigRelative),
            "normalized" => Some(TextBase::Normalized),
            "repo-relative" => Some(TextBase::RepoRelative),
            _ => None,
        }
    }
}

/// `GlobTextFault`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobTextFault {
    DotSegment,
    Unanchored,
    Anchored,
    ParentSegment,
}

impl GlobTextFault {
    pub fn as_str(self) -> &'static str {
        match self {
            GlobTextFault::DotSegment => "dot-segment",
            GlobTextFault::Unanchored => "unanchored",
            GlobTextFault::Anchored => "anchored",
            GlobTextFault::ParentSegment => "parent-segment",
        }
    }
    pub fn parse(name: &str) -> Option<GlobTextFault> {
        match name {
            "dot-segment" => Some(GlobTextFault::DotSegment),
            "unanchored" => Some(GlobTextFault::Unanchored),
            "anchored" => Some(GlobTextFault::Anchored),
            "parent-segment" => Some(GlobTextFault::ParentSegment),
            _ => None,
        }
    }
}

/// `isAnchored` (project-relative.ts): `**/x`, `/x`, or a drive-absolute `C:/x`.
pub fn is_anchored(glob: &str) -> bool {
    let b = glob.as_bytes();
    glob.starts_with("**/")
        || glob.starts_with('/')
        || (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'/')
}

/// `/(?:^|\/)\.\//`: a `./` segment anywhere.
fn has_dot_segment(glob: &str) -> bool {
    glob.starts_with("./") || glob.contains("/./")
}

/// `globTextFault(glob, kind, base)`. `kind` is the `GlobKind` by name (`file-path`, `parent-dir`,
/// or another kind, which is not a path).
pub fn glob_text_fault(glob: &str, kind: &str, base: TextBase) -> Option<GlobTextFault> {
    if base == TextBase::RepoRelative {
        return repo_relative_fault(glob);
    }
    // A './' anywhere makes the glob unmatchable against an absolute path.
    if has_dot_segment(glob) {
        return Some(GlobTextFault::DotSegment);
    }
    let is_path_kind = kind == "file-path" || kind == "parent-dir";
    (is_path_kind && base == TextBase::Absolute && !is_anchored(glob))
        .then_some(GlobTextFault::Unanchored)
}

/// For `repo-relative` (picomatch 4.0.4, measured by eess): a leading `./` is stripped and matches,
/// so it is no fault; a leading `/`, a `../` segment anywhere, and a `./` segment after the first
/// can never match. A backslash is never a text fault.
fn repo_relative_fault(glob: &str) -> Option<GlobTextFault> {
    if glob.starts_with('/') {
        return Some(GlobTextFault::Anchored);
    }
    if glob.starts_with("../") || glob.contains("/../") {
        return Some(GlobTextFault::ParentSegment);
    }
    if glob.contains("/./") {
        return Some(GlobTextFault::DotSegment);
    }
    None
}

/// `repoRelativeCorrection(glob, fault)`: the corrected glob where one is unique: the leading `/`
/// removed (`/^\/+/`), or every `./` segment after the first removed (`/\/(?:\.\/)+/g` to `/`).
/// A `../` has none.
pub fn repo_relative_correction(glob: &str, fault: GlobTextFault) -> Option<String> {
    match fault {
        GlobTextFault::Anchored => Some(glob.trim_start_matches('/').to_string()),
        GlobTextFault::DotSegment => {
            let mut out = String::with_capacity(glob.len());
            let mut rest = glob;
            while let Some(i) = rest.find('/') {
                out.push_str(&rest[..i]);
                // A '/' and every './' right after it become one '/'; the scan goes on after them.
                let mut after = &rest[i + 1..];
                while let Some(next) = after.strip_prefix("./") {
                    after = next;
                }
                out.push('/');
                rest = after;
            }
            out.push_str(rest);
            Some(out)
        }
        _ => None,
    }
}

/// Why a glob can never match a repository-relative path, from its text alone, and its corrected
/// form where one is unique (`repoRelativeTextProblem`, eess-md's): one owner for every dialect that
/// matches a glob against a path from a root (eess-md's corpus, eess-py's project; plan 0686, task
/// 100), each naming its root as its users know it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextProblem {
    /// Why it matches nothing, as a clause with no stop.
    pub cause: String,
    /// The glob written so that it can match ([`repo_relative_correction`]).
    pub correction: Option<String>,
}

/// The text fault of `glob` for a dialect that matches it against a path from `root`, which is
/// named as the dialect names it (eess-md: ``the corpus's `cwd` ``); `None` for a glob whose text
/// has no fault.
pub fn repo_relative_text_problem(glob: &str, root: &str) -> Option<TextProblem> {
    let fault = glob_text_fault(glob, "file-path", TextBase::RepoRelative)?;
    let cause = match fault {
        GlobTextFault::Anchored => {
            format!("a leading `/` can never match a path relative to {root}")
        }
        GlobTextFault::ParentSegment => {
            format!("a `../` segment can never match a path under {root}")
        }
        GlobTextFault::DotSegment => {
            "a `./` segment after the first can never match a path".to_string()
        }
        GlobTextFault::Unanchored => return None,
    };
    Some(TextProblem {
        cause,
        correction: repo_relative_correction(glob, fault),
    })
}

/// What a `\` may stand before as an escape, in a glob: before any other character an author meant a separator.
const ESCAPED: &str = "[](){}!@+|\\ -^";

/// What a glob that is written with `\` for the separator says of itself, in every dialect that matches a glob against a
/// path written with `/` (eess-md's selector fault, eess-py's dead glob; plan 0686, task 94).
pub const BACKSLASH_IS_AN_ESCAPE: &str = "a `\\` is an escape in a glob, not a path separator";

/// `asSeparators` (eess-md's): `glob` with each `\` that escapes nothing a glob reads written as `/`, and whether one of
/// them stood before a `*` or a `?`, which an author may have meant literally. `None` where it holds no such `\`. Whether
/// the glob so written selects anything is its caller's to ask: only then is the `\` why the one as written selects nothing.
pub fn backslashes_as_separators(glob: &str) -> Option<(String, bool)> {
    let chars: Vec<char> = glob.chars().collect();
    let mut replaced = String::new();
    let (mut any, mut before_wildcard) = (false, false);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match next {
            Some(n) if c == '\\' => {
                if ESCAPED.contains(n) {
                    replaced.push(c);
                    replaced.push(n);
                    i += 1;
                } else {
                    replaced.push('/');
                    any = true;
                    if n == '*' || n == '?' {
                        before_wildcard = true;
                    }
                }
            }
            _ => replaced.push(c),
        }
        i += 1;
    }
    any.then_some((replaced, before_wildcard))
}

/// One half of a brace in a glob: the glob with the half in the brace's place, and where in it the half stands.
struct Half {
    glob: String,
    within: Range<usize>,
}

/// Where the brace or the group that opens at `at` closes: those inside it are counted, and what a `\` stands before is passed over.
fn closing(glob: &[u8], at: usize) -> Option<usize> {
    let opens = glob[at];
    let closes = if opens == b'{' { b'}' } else { b')' };
    let (mut depth, mut i) = (0usize, at);
    while i < glob.len() {
        if glob[i] == b'\\' {
            i += 1;
        } else if glob[i] == opens {
            depth += 1;
        } else if glob[i] == closes {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

/// `glob[inside]`, what a brace holds, split at each comma that no brace and no group in it holds.
fn halves(glob: &str, inside: Range<usize>) -> Vec<&str> {
    let bytes = glob.as_bytes();
    let (mut out, mut from, mut i) = (Vec::new(), inside.start, inside.start);
    while i < inside.end {
        match bytes[i] {
            b'\\' => i += 1,
            b'{' | b'(' => i = closing(bytes, i).unwrap_or(i),
            b',' => {
                out.push(&glob[from..i]);
                from = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(&glob[from..inside.end]);
    out
}

/// The braces with a comma in `glob[within]`, each by its halves: but for one inside another, and one that is no list of names to
/// this reader: in a group or a class, or before a `+`, which repeats it.
fn braces(glob: &str, within: Range<usize>) -> Vec<Vec<Half>> {
    let bytes = glob.as_bytes();
    let (mut out, mut i) = (Vec::new(), within.start);
    while i < within.end {
        match bytes[i] {
            b'\\' => i += 1,
            b'[' => {
                i = bytes[i..]
                    .iter()
                    .position(|&b| b == b']')
                    .map_or(i, |at| i + at)
            }
            b'(' => i = closing(bytes, i).unwrap_or(i),
            b'{' => {
                if let Some(end) = closing(bytes, i) {
                    let halves = halves(glob, i + 1..end);
                    let repeated =
                        bytes.get(end + 1) == Some(&b'+') && bytes.get(end + 2) != Some(&b'(');
                    if halves.len() > 1 {
                        if !repeated {
                            let made = halves.iter().map(|half| Half {
                                glob: format!("{}{half}{}", &glob[..i], &glob[end + 1..]),
                                within: i..i + half.len(),
                            });
                            out.push(made.collect());
                        }
                        i = end;
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// A glob but for the ending of its files: up to the last dot of its last name, where that has one.
fn but_for_ending(glob: &str) -> &str {
    let name = glob.rfind('/').map_or(0, |at| at + 1);
    glob[name..]
        .rfind('.')
        .map_or(glob, |dot| &glob[..=name + dot])
}

/// The globs that the halves of `glob`'s braces make and that match nothing, as `lives` answers of each, for a glob that matches
/// something: a brace is as many globs as it has halves, and one that matches nothing is a slip that the others hide (bug 1241).
/// Each half is asked with the other braces as they are, so of `{a,b}/{x,y}` one is dead that is nowhere, and not one of the four
/// pairs; and of a half that lives, the braces in it. A half that is a live one but for the ending of its files (`*.{ts,tsx}`) is
/// not told: such braces mean whichever there is. The halves of a group (`@(a|b)`) are not asked.
pub fn dead_halves(
    glob: &str,
    lives: &impl Fn(&str) -> Result<bool, String>,
) -> Result<Vec<String>, String> {
    let mut dead = Vec::new();
    ask_halves(glob, 0..glob.len(), lives, &mut dead)?;
    Ok(dead)
}

fn ask_halves(
    glob: &str,
    within: Range<usize>,
    lives: &impl Fn(&str) -> Result<bool, String>,
    dead: &mut Vec<String>,
) -> Result<(), String> {
    for halves in braces(glob, within) {
        let live = halves
            .iter()
            .map(|half| lives(&half.glob))
            .collect::<Result<Vec<_>, _>>()?;
        let endings: Vec<&str> = halves
            .iter()
            .zip(&live)
            .filter(|(_, lives)| **lives)
            .map(|(half, _)| but_for_ending(&half.glob))
            .collect();
        for (half, live) in halves.iter().zip(&live) {
            if *live {
                ask_halves(&half.glob, half.within.clone(), lives, dead)?;
            } else if !endings.contains(&but_for_ending(&half.glob)) && !dead.contains(&half.glob) {
                dead.push(half.glob.clone());
            }
        }
    }
    Ok(())
}

/// The globs that the first braces of `glob` make, where they are in its first name, which is another in each: `src/a/**` and
/// `knex/**` of `{src/a,knex}/**`. None where its first name has no braces.
pub fn halves_of_the_first_name(glob: &str) -> Vec<FirstHalf> {
    let first = braces(glob, 0..glob.len()).into_iter().next();
    let first = first.filter(|halves| {
        let before = halves.first().map_or("", |half| &glob[..half.within.start]);
        !before.contains('/')
    });
    let halves = first.into_iter().flatten();
    let halves = halves.map(|Half { glob, within }| {
        let (before, after) = (&glob[..within.start], &glob[within.end..]);
        let half = &glob[within.start..within.end];
        FirstHalf {
            in_braces: format!("{before}{{{half},{half}}}{after}"),
            glob,
        }
    });
    halves.collect()
}

/// One of the globs that [`halves_of_the_first_name`] makes.
#[derive(Debug, PartialEq, Eq)]
pub struct FirstHalf {
    /// The glob with the half in the place of the braces.
    pub glob: String,
    /// The braces with this half and no other, for what it finds there: a closing `/**` is read otherwise after a star than after
    /// braces, and `{n*,fs}/**` finds `node` where `n*/**` does not.
    pub in_braces: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glob::Glob;

    #[test]
    fn the_first_name_is_as_many_as_its_braces_make() {
        for (glob, made) in [
            ("{src/a,knex}/**", &["src/a/**", "knex/**"][..]),
            ("x-{a,b}/{c,d}", &["x-a/{c,d}", "x-b/{c,d}"]),
            ("{a,b}{c,d}/x", &["a{c,d}/x", "b{c,d}/x"]),
            ("{knex,pg}", &["knex", "pg"]),
            ("src/{a,b}/**", &[]),
            ("{a}/x", &[]),
            ("src/**", &[]),
            ("", &[]),
        ] {
            let halves = halves_of_the_first_name(glob);
            let halves: Vec<&str> = halves.iter().map(|half| half.glob.as_str()).collect();
            assert_eq!(halves, made, "{glob}");
        }
    }

    /// A half finds in braces of its own what it finds in those that it was written in.
    #[test]
    fn a_half_in_its_braces_finds_what_it_does_among_the_others() {
        let halves = halves_of_the_first_name("x{n*,fs}/**");
        let in_braces: Vec<&str> = halves.iter().map(|half| half.in_braces.as_str()).collect();
        assert_eq!(in_braces, ["x{n*,n*}/**", "x{fs,fs}/**"]);
        let finds = |glob: &str| Glob::new(glob, true).unwrap().is_match("xno");
        assert!(finds("x{n*,fs}/**") && finds(in_braces[0]) && !finds(&halves[0].glob));
    }

    /// The dead halves of a glob over `files`, each asked of the glob's reader.
    fn dead_over(glob: &str, files: &[&str]) -> Vec<String> {
        let lives = |glob: &str| {
            let glob = Glob::new(glob, false)?;
            Ok(files.iter().any(|file| glob.is_match(file)))
        };
        assert_eq!(lives(glob), Ok(true), "{glob} matches none of the files");
        dead_halves(glob, &lives).unwrap()
    }

    /// Each half of a glob's braces is asked by itself, and what is no list of names is left as it is.
    #[test]
    fn a_half_that_matches_nothing_is_told() {
        let files = [
            "app/a/x.py",
            "app/a/y.py",
            "app/b/x.py",
            "app/db.py",
            "app/v1.py",
            "app/v1.2/x.py",
            "app/{a,b}.py",
            "app/a,b.py",
            "app/a}.py",
            "app/,a.py",
            "app/aa.py",
        ];
        for (glob, dead) in [
            ("app/{a,b}/**", &[][..]),
            ("app/{a,c}/**", &["app/c/**"]),
            ("app/{c,a,d,c}/**", &["app/c/**", "app/d/**"]),
            ("app/{db,bd}.py", &["app/bd.py"]),
            // No pair is asked, but each half with the other brace as it is.
            ("app/{a,b}/{x,y}.py", &[]),
            ("app/{a,b}/{x,z}.py", &["app/{a,b}/z.py"]),
            // The halves of a half that lives, and not of one that is dead.
            ("app/{a/{x,z},b/x}.py", &["app/a/z.py"]),
            ("app/{a,{c,d}}/**", &["app/{c,d}/**"]),
            ("{app/{a,c},app/b}/{x,y}.py", &["app/c/{x,y}.py"]),
            // The ending of a file is whichever there is; a name with a dot in it is a name.
            ("app/*.{py,pyi}", &[]),
            ("app/*{.py,.pyi}", &[]),
            ("app/{a,c}/*.{py,pyi}", &["app/c/*.{py,pyi}"]),
            ("app/{db.py,dbs.py}", &["app/dbs.py"]),
            ("app/{db.py,db}", &["app/db"]),
            ("app/{a,a.b}/**", &["app/a.b/**"]),
            ("app/{v1.2,v1.3}/**", &["app/v1.3/**"]),
            // An empty half is the glob without the brace.
            ("app/{,a/}*.py", &[]),
            ("app/{,c/}*.py", &["app/c/*.py"]),
            ("{,app/}db.py", &["db.py"]),
            // No list of names: a backslash, no comma, a class, a group, and a brace that a `+` repeats.
            ("app/\\{a\\,b\\}.py", &[]),
            ("app/\\{a,b}.py", &[]),
            ("app/{a\\,b,c}.py", &["app/c.py"]),
            ("app/v{1..3}.py", &[]),
            ("app/[{,z}]a.py", &[]),
            ("app/{a\\},c}.py", &["app/c.py"]),
            ("app/@(a|{c,d})/**", &[]),
            ("app/@({a,c})/**", &[]),
            ("app/{@(a|c),b}/**", &[]),
            ("app/{a,c}+.py", &[]),
            ("app/{a,c", &[]),
        ] {
            let files: Vec<&str> = files
                .iter()
                .copied()
                .chain((glob == "app/{a,c").then_some(glob))
                .collect();
            assert_eq!(dead_over(glob, &files), dead, "{glob}");
        }
    }

    /// A glob that cannot be asked is the caller's to hear of, not a half that lives.
    #[test]
    fn what_cannot_be_asked_is_told() {
        let refuses = |glob: &str| {
            if glob == "b" {
                Err("no".to_string())
            } else {
                Ok(true)
            }
        };
        assert_eq!(dead_halves("{a,b}", &refuses), Err("no".into()));
        assert_eq!(dead_halves("{a,{c,b}}", &refuses), Err("no".into()));
    }

    /// A `\` that escapes nothing is read as the separator its author meant, one that escapes is kept, and a glob with
    /// none has no such reading.
    #[test]
    fn a_backslash_that_escapes_nothing_is_written_as_a_separator() {
        let read = backslashes_as_separators;
        assert_eq!(
            read("app\\domain\\**"),
            Some(("app/domain/**".into(), true))
        );
        assert_eq!(
            read("app\\domain\\a.py"),
            Some(("app/domain/a.py".into(), false))
        );
        assert_eq!(read("app\\?.py"), Some(("app/?.py".into(), true)));
        assert_eq!(read("app/\\[x\\].py"), None);
        assert_eq!(
            read("app/\\(a\\)\\b"),
            Some(("app/\\(a\\)/b".into(), false))
        );
        assert_eq!(read("app/domain/**"), None);
        assert_eq!(read("app\\"), None);
        assert!(BACKSLASH_IS_AN_ESCAPE.starts_with("a `\\` is an escape"));
    }

    /// eess's answers (`tests/eess_pool/record.mjs`): `isAnchored`, and `globTextFault` for each
    /// glob, kind and base, drive letters and their near misses among them.
    #[test]
    fn faults_are_eess_s() {
        let doc: serde_json::Value =
            serde_json::from_str(include_str!("../tests/eess_pool/glob_syntax.json")).unwrap();
        assert_eq!(doc["schema"], "eess-pool-answers/1");
        for case in doc["anchored"].as_array().unwrap() {
            let glob = case[0].as_str().unwrap();
            assert_eq!(is_anchored(glob), case[1] == true, "{glob}");
        }
        let faults = doc["faults"].as_array().unwrap();
        assert!(faults.len() > 250);
        for case in faults {
            let (glob, kind) = (case[0].as_str().unwrap(), case[1].as_str().unwrap());
            let base = TextBase::parse(case[2].as_str().unwrap()).unwrap();
            let fault = case[3].as_str().map(|f| GlobTextFault::parse(f).unwrap());
            assert_eq!(glob_text_fault(glob, kind, base), fault, "{case}");
        }
    }

    /// Each base and fault by its name in eess, and no other name.
    #[test]
    fn names_are_read_back() {
        for (name, base) in [
            ("absolute", TextBase::Absolute),
            ("tsconfig-relative", TextBase::TsconfigRelative),
            ("normalized", TextBase::Normalized),
            ("repo-relative", TextBase::RepoRelative),
        ] {
            assert_eq!(TextBase::parse(name), Some(base));
        }
        for fault in [
            GlobTextFault::DotSegment,
            GlobTextFault::Unanchored,
            GlobTextFault::Anchored,
            GlobTextFault::ParentSegment,
        ] {
            assert_eq!(GlobTextFault::parse(fault.as_str()), Some(fault));
        }
        assert_eq!(TextBase::parse("Absolute"), None);
        assert_eq!(GlobTextFault::parse(""), None);
    }

    #[test]
    fn faults() {
        assert_eq!(
            glob_text_fault("/guides/**", "file-path", TextBase::RepoRelative),
            Some(GlobTextFault::Anchored)
        );
        assert_eq!(
            glob_text_fault("./guides/**", "file-path", TextBase::RepoRelative),
            None
        );
        assert_eq!(
            glob_text_fault("src/**", "file-path", TextBase::Absolute),
            Some(GlobTextFault::Unanchored)
        );
        assert_eq!(
            glob_text_fault("fastify", "specifier", TextBase::Absolute),
            None
        );
        assert_eq!(
            repo_relative_correction("a/././b/./c", GlobTextFault::DotSegment).as_deref(),
            Some("a/b/c")
        );
        assert_eq!(
            repo_relative_correction("//x", GlobTextFault::Anchored).as_deref(),
            Some("x")
        );
    }

    /// A text fault's cause names the dialect's root, and it has the corrected glob but for a `../`,
    /// which has none.
    #[test]
    fn a_text_problem_says_its_cause_and_its_correction() {
        let of = |glob: &str| repo_relative_text_problem(glob, "the corpus's `cwd`");
        let anchored = of("/guides/**").unwrap();
        assert_eq!(
            anchored.cause,
            "a leading `/` can never match a path relative to the corpus's `cwd`"
        );
        assert_eq!(anchored.correction.as_deref(), Some("guides/**"));
        let parent = of("a/../b/**").unwrap();
        assert_eq!(
            parent.cause,
            "a `../` segment can never match a path under the corpus's `cwd`"
        );
        assert_eq!(parent.correction, None);
        let dot = of("a/./b").unwrap();
        assert_eq!(
            dot.cause,
            "a `./` segment after the first can never match a path"
        );
        assert_eq!(dot.correction.as_deref(), Some("a/b"));
        assert_eq!(of("./guides/**"), None);
        assert_eq!(of("guides/**"), None);
    }
}
