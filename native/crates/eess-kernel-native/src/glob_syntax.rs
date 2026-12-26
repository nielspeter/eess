//! `glob-syntax.ts`: the one owner of the glob-text rules (eess plan 0456). A fault here is
//! decidable from a glob's text alone, with nothing to compare against. eess-ts narrows it for its
//! three bases (`absolute`, `tsconfig-relative`, `normalized`); eess-md calls it with
//! `repo-relative`, for a dialect that matches a glob against a repository-relative POSIX path.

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

#[cfg(test)]
mod tests {
    use super::*;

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
