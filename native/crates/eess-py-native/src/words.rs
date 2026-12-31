//! The words of eess-py's own findings (plan 0686, task 43): a cause's, said in two parts, why the rule cannot judge and what to
//! do about it, so that its `Fix:` begins with what to do. What an answer of eess-py's says is said in its host's words where it is built
//! (`eess_kernel::words`), so nothing here turns a text after it was said.
use eess_kernel::undecided::Undecided;
use eess_kernel::words::Words;

/// What parts a cause's words: `<why it is not known>; <what to do>`, each reason written so where it is known, by whichever
/// module knows it.
const PARTS: &str = "; ";

/// `said`, a cause's words, as why and what to do; `None` where they say nothing to do. A `; ` in a name the words quote (a path,
/// a line of a `.pth` file, between backticks) parts nothing.
pub(crate) fn parted(said: &str) -> (&str, Option<&str>) {
    let mut places = said.match_indices(PARTS).map(|(at, _)| at);
    let outside = |at: &usize| said[..*at].matches('`').count().is_multiple_of(2);
    match places.find(outside) {
        Some(at) => (&said[..at], Some(&said[at + PARTS.len()..])),
        None => (said, None),
    }
}

/// `said` with another thing to do, beside what it says to do where it says any.
pub(crate) fn or_else(said: &str, other: &str) -> String {
    let parts = parted(said).1.map_or(PARTS, |_| ", or ");
    format!("{said}{parts}{other}")
}

/// `said` of a name the rule asks for that may be nobody's: beside what it says to do, that `declared` may declare it so.
pub(crate) fn or_declared(said: &str, declared: Option<&str>) -> String {
    let is_said = parted(said).1.is_some();
    match declared {
        Some(declared) => {
            let correct = if is_said { "" } else { "correct the name, or " };
            or_else(said, &format!("{correct}declare it with .{declared}"))
        }
        None if is_said => said.to_owned(),
        None => or_else(said, "correct the name"),
    }
}

/// `fix`, and to write `declared` where `that` is so; `None` for a name that no rule can declare missing.
pub(crate) fn declared_where(fix: String, that: &str, declared: Option<&str>) -> String {
    match declared {
        Some(declared) => format!("{fix} Where {that}, declare it with .{declared}."),
        None => fix,
    }
}

/// The option that makes `folder` one that modules are imported from: the one that adds a folder to those the project's own
/// configuration gives. `project(root=…)` is no such option: it is the folder that is judged.
pub(crate) fn scripts_in(folder: &str, words: &Words) -> String {
    words.with_list("project", "scriptDirs", &[folder])
}

/// To give `folder` as one modules are imported from, where it is one: else it would make a name the project's that is not.
pub(crate) fn on_its_path(folder: &str, words: &Words) -> String {
    let add = scripts_in(folder, words);
    format!("if the program runs with `{folder}` on its path, add {add}")
}

/// One of two things to do, or, where a `folder` of the project's would hold what is missing, to give that.
pub(crate) fn or_its_folder(
    [one, other]: [&str; 2],
    folder: Option<&str>,
    words: &Words,
) -> String {
    match folder {
        Some(folder) => format!("{one}, {other}, or, {}", on_its_path(folder, words)),
        None => format!("{one}, or {other}"),
    }
}

/// Names as a sentence lists them, each between backticks: `` `a`, `b` and `c` ``.
pub(crate) fn listed(names: &[&str]) -> String {
    let each: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match each.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}

/// Names of which one is meant, as a sentence lists them, each between backticks: `` `a`, `b` or `c` ``.
pub(crate) fn or_listed(names: &[&str]) -> String {
    let each: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match each.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        _ => each.concat(),
    }
}

/// What is read or called, as a finding writes it: as `written`, but a dotted name (`parts`) written over several lines on
/// one, for a report names an element beside its place.
pub(crate) fn on_one_line(written: &str, parts: &[String]) -> String {
    if parts.is_empty() || !written.contains(['\n', '\r']) {
        return written.to_owned();
    }
    parts.join(".")
}

/// The cause `said` at `line` of `file` (0 of none: the rule itself), of `element`: of eess-py's own words alone. A sentence that
/// an author wrote (what a predicate of theirs raises, `CannotJudge("a; b")`) never goes through here, which would part it at
/// its own `; `: it is an [`Undecided`] with no advice, made where it is read.
pub(crate) fn cause((file, line): (String, u32), element: String, said: &str) -> Undecided {
    let (message, advice) = parted(said);
    Undecided {
        file,
        line,
        element,
        message: message.to_owned(),
        advice: advice.map(str::to_owned),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eess_kernel::words::TYPESCRIPT;

    /// A cause's words part once, at the first `; ` that is not in a name they quote, and another thing to do joins what they
    /// say to do.
    #[test]
    fn a_cause_is_said_as_why_and_what_to_do() {
        assert_eq!(
            parted("`a` is not found; correct the name; or install it"),
            ("`a` is not found", Some("correct the name; or install it"))
        );
        assert_eq!(
            parted("a line runs (`import a; import b`) may; leave it out"),
            (
                "a line runs (`import a; import b`) may",
                Some("leave it out")
            )
        );
        assert_eq!(parted("`a; b` is a or b"), ("`a; b` is a or b", None));
        assert_eq!(or_else("why; do", "do that"), "why; do, or do that");
        assert_eq!(or_else("why", "do that"), "why; do that");
        assert_eq!(
            or_declared("why; do", Some("x()")),
            "why; do, or declare it with .x()"
        );
        assert_eq!(
            or_declared("why", Some("x()")),
            "why; correct the name, or declare it with .x()"
        );
        // A folder of the project's that would hold what is missing is one more thing to do, by the option that gives it.
        let or = |folder| or_its_folder(["install it", "correct it"], folder, &TYPESCRIPT);
        assert_eq!(or(None), "install it, or correct it");
        assert_eq!(
            or(Some("deploy")),
            "install it, correct it, or, if the program runs with `deploy` on its path, add project({ scriptDirs: ['deploy'] })"
        );
        assert_eq!(listed(&["a"]), "`a`");
        assert_eq!(listed(&["a", "b", "c"]), "`a`, `b` and `c`");
        let cause = cause(("a.py".to_owned(), 3), "a".to_owned(), "why; do");
        assert_eq!((cause.message.as_str(), cause.line), ("why", 3));
        assert_eq!(cause.advice.as_deref(), Some("do"));
    }
}
