//! A project's waivers (plan 0686, task 44): `# eess-exclude` read by the kernel's one parser (ADR-012) from the
//! comments the project's read holds, as eess-ts's `ProjectWaivers` answers from the waivers its read parsed and
//! eess-md's `CorpusWaivers` from the corpus's own text. Never a second read of the file: what a finding is judged on
//! and what waives it are one read (the door, plan 0795).
//!
//! The kernel cannot lex Python, so it reads no directive in a `.py` file by its path (bug 0419). What is a comment is
//! the tokens' answer, kept as the facts' `comments` ([`crate::facts::Comment`]): every comment that names
//! `eess-exclude` is one of them ([`crate::comments::kind`]), and a string, a docstring, an f-string's text or a
//! `bytes` literal holds none. The kernel reads its directives after Python's `#` ([`parse_lexed_comments`], the
//! amendment of ADR-012 of 2026-12-19).
use std::collections::HashMap;
use std::sync::Arc;

use eess_kernel::exclusion_comments::{ParseResult, parse_lexed_comments};
use eess_kernel::filters::{ReadFiles, WaiverSource, Waivers};

use crate::project::{Project, Read};

/// What opens a comment in Python.
const HASH: &str = "#";

/// The waivers of the files of `project`, each found by the path a finding names it by ([`crate::project::PyFile::named`]).
pub struct HeldWaivers<'p> {
    project: &'p Project,
    /// Each file's place among the project's files, by the path a finding names: made at the first finding's file.
    index: Option<HashMap<String, usize>>,
}

impl<'p> HeldWaivers<'p> {
    pub fn of(project: &'p Project) -> Self {
        Self {
            project,
            index: None,
        }
    }
}

/// The directives of `facts`' comments, as the kernel's parser reads them, each of the file `file`, which what is said of
/// one names as a report does (`shown`, from the working directory).
fn parsed(comments: &[crate::facts::Comment], file: &str, shown: &str) -> ParseResult {
    let lexed = comments.iter().map(|comment| {
        (
            u32::try_from(comment.line).unwrap_or(u32::MAX),
            comment.text.as_str(),
        )
    });
    let mut read = parse_lexed_comments(lexed, shown, HASH);
    let waivers = read.exclusions.iter_mut().map(|waiver| &mut waiver.file);
    let warnings = read.warnings.iter_mut().map(|warning| &mut warning.file);
    waivers
        .chain(warnings)
        .for_each(|named| file.clone_into(named));
    read
}

impl WaiverSource for HeldWaivers<'_> {
    /// A file of the project with facts: its directives, named by the file that holds them (as eess-ts's `ProjectWaivers`
    /// hands back those its read named), so the kernel's check of a waiver's file against the finding's holds whatever
    /// found the file (the enforcement review of #398, its 1). One without (a syntax error, a file declined) was judged by
    /// no condition, so only its cause, which no waiver suppresses, can name it, and nothing is waived there; a file
    /// that is none of the project's (no finding of eess-py's names one) has nothing read for it, and the disk is
    /// never asked.
    fn waivers(&mut self, file: &str) -> Waivers {
        let project = self.project;
        let index = self.index.get_or_insert_with(|| {
            project
                .files
                .iter()
                .enumerate()
                .map(|(at, py)| (py.named(), at))
                .collect()
        });
        let Some(py) = index.get(file).and_then(|&at| project.files.get(at)) else {
            return Waivers::Absent;
        };
        match &py.read {
            Read::Facts(facts) => {
                Waivers::Read(Arc::new(parsed(&facts.comments, &py.named(), &py.file)))
            }
            Read::Syntax { .. } | Read::Declined(_) => Waivers::Absent,
        }
    }

    /// Every file of the project whose facts hold a comment that names a directive, each by the path a finding names it
    /// by (ADR-028 clause 2): the project's own files, whether or not a rule selects them, for a waiver in one a rule
    /// does not select today waives the day its selection widens. A file with no facts is judged by no condition, so no
    /// waiver in it is the rule's to say.
    fn read_files(&mut self) -> ReadFiles {
        let with_comments = self
            .project
            .files
            .iter()
            .filter(|py| matches!(&py.read, Read::Facts(facts) if !facts.comments.is_empty()));
        ReadFiles::Named(with_comments.map(crate::project::PyFile::named).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PyVersion;

    fn comments(source: &str) -> Vec<crate::facts::Comment> {
        crate::facts(source, PyVersion::Py312).unwrap().comments
    }

    /// Every comment that names a directive is among the facts' comments, whatever else it holds, and nothing a
    /// literal holds is: the waivers are read from them alone.
    #[test]
    fn the_comments_the_waivers_are_read_from_are_the_tokens_comments() {
        let source = "\"\"\"# eess-exclude r: a docstring\"\"\"\n\
                      x = '# eess-exclude r: a string'  # eess-exclude r: a comment\n\
                      y = f\"{x} # eess-exclude r: an f-string\"\n\
                      z = b'# eess-exclude r: bytes'\n\
                      # type: ignore  # eess-exclude r: beside a type ignore\n\
                      # eess-exclude-end\n";
        let held = comments(source);
        let read: Vec<(usize, &str)> = held.iter().map(|c| (c.line, c.text.as_str())).collect();
        assert_eq!(
            read,
            [
                (2, "# eess-exclude r: a comment"),
                (5, "# type: ignore  # eess-exclude r: beside a type ignore"),
                (6, "# eess-exclude-end"),
            ]
        );
        let parsed = parsed(&held, "/p/a.py", "a.py");
        let waived: Vec<(u32, &str)> = parsed
            .exclusions
            .iter()
            .map(|c| (c.line, c.reason.as_str()))
            .collect();
        assert_eq!(waived, [(2, "a comment")]);
        // The one beside a type ignore is no waiver, for its comment begins with something else, and says so.
        let warned: Vec<(u32, &str)> = parsed
            .warnings
            .iter()
            .map(|w| (w.line, w.message.as_str()))
            .collect();
        let [(5, unread), (6, unopened)] = warned.as_slice() else {
            panic!("{warned:?}");
        };
        assert!(unread.contains("names eess-exclude for 'r' and waives nothing"));
        assert!(unopened.contains("eess-exclude-end without matching start"));
    }
}
