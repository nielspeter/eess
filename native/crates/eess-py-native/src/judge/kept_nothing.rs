//! Which of an eess-py rule's filters kept nothing (bug 0858): what the kernel's finding for a rule that examined nothing says
//! in place of its list of what it may be, for eess-py knows it. A decorator's name one letter off is written in a file no one
//! reads twice, and the list named every cause but that.
use eess_kernel::collect_result::WhyNothing;
use eess_kernel::undecided::{Membership, Op, membership};

use super::{Element, Needed, Owners, What};
use crate::author::Answers;
use crate::facts::CommentKind;
use crate::globs::python_files;
use crate::modules::Modules;
use crate::plan::{Kind, PyArgs, PyRule, PyStep, words};
use crate::project::{Project, Read};
use crate::words::or_listed;

/// Whether a rule may be about `element`: no file without facts holds one that anyone counts; of comments the one kind a rule
/// may ask for (`plan::which_comments`), so a waiver is none.
pub(super) fn is_subject(element: &Element<'_>) -> bool {
    match element.what {
        What::Unread => false,
        What::Comment(comment) => comment.kind == CommentKind::TypeIgnore,
        _ => true,
    }
}

impl PyRule {
    /// Which of the filters, asked in the order they are written, but what the rule's author wrote last, as it is asked of what
    /// eess-py's own leave (`ask_predicates`), was the first to leave none of the subjects of `project`:
    /// of a rule that examined nothing and left nothing undecided, over files that were read. A file with no facts holds
    /// subjects no one counts, and a rule whose filters may select one of them is undecided.
    pub(super) fn kept_nothing(
        &self,
        project: &Project,
        (runs, owners): (&[Modules<'_>], &Owners),
        answers: &Answers,
    ) -> Result<WhyNothing, String> {
        let read = |file: &&crate::project::PyFile| matches!(file.read, Read::Facts(_));
        let files = project.files.iter().filter(read).count();
        // Each subject, with the runs that judge it and have kept it so far: one is examined where any of them selects it.
        let every = self.elements(project)?.into_iter().filter(is_subject);
        let judging = |element: &Element<'_>| {
            let place = element.place;
            let all = 0..runs.len();
            all.filter(|run| owners.run(*run).judges(place)).collect()
        };
        let mut left: Vec<(Element<'_>, Vec<usize>)> =
            every.map(|element| (element, judging(&element))).collect();
        if left.is_empty() {
            let hold = if files == 1 { "holds" } else { "hold" };
            return Ok(WhyNothing::Selected {
                why: format!(
                    "the {} read {hold} no {}",
                    python_files(files),
                    self.subjects(1)
                ),
                mend: format!(
                    "give {} the folder the rule is about",
                    self.words.option_of("project", "root")
                ),
            });
        }
        let (needed, mut asked) = (Needed::default(), Vec::new());
        for modules in runs {
            asked.push(self.predicates(modules, Some(answers), &needed)?);
        }
        let mut among = format!("in the {} read", python_files(files));
        let mut filters: Vec<(usize, &PyStep)> = self.of_kind(Kind::Filter).enumerate().collect();
        filters.sort_by_key(|(_, filter)| matches!(filter.args, PyArgs::Written(_)));
        for (at, filter) in filters {
            let before = left.len();
            left.retain_mut(|(element, runs)| {
                runs.retain(|run| {
                    // The first of a rule's predicates asks whether the file has facts, as each left here has.
                    let asks = asked.get(*run).and_then(|asked| asked.get(at + 1));
                    asks.is_some_and(|asks| {
                        membership(&[&**asks], Op::All, element) != Membership::No
                    })
                });
                !runs.is_empty()
            });
            let (passes, mend) = self.passes(filter);
            if left.is_empty() {
                let none = if before == 1 {
                    format!("the only {} {among} is not one that", self.subjects(1))
                } else {
                    format!("none of the {before} {} {among}", self.subjects(before))
                };
                return Ok(WhyNothing::Selected {
                    why: format!("{none} {passes}"),
                    mend,
                });
            }
            among = format!("left by {}", self.written(filter));
        }
        Err("a rule that examined nothing, each of whose filters leaves a subject".to_owned())
    }

    /// The rule's subject, as many as `count`: `except handlers`, `function`.
    pub(super) fn subjects(&self, count: usize) -> String {
        let every = match self.subject {
            "comments" => "`type: ignore` comments".to_owned(),
            "classes" if count == 1 => return "class".to_owned(),
            subject => words(subject),
        };
        match every.strip_suffix('s') {
            Some(one) if count == 1 => one.to_owned(),
            _ => every,
        }
    }

    /// What a subject that passes `filter` is said to do, and what corrects a filter that none passes.
    fn passes(&self, filter: &PyStep) -> (String, String) {
        match &filter.args {
            PyArgs::Names(names) => {
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                let mend = if names.len() == 1 {
                    "correct the name"
                } else {
                    "correct the names"
                };
                let does = match filter.name {
                    "call" => "calls",
                    "extend" => "extends",
                    _ => "is decorated with",
                };
                (format!("{does} {}", or_listed(&names)), mend.to_owned())
            }
            PyArgs::Written(_) => (
                format!("passes {}", self.written(filter)),
                "correct the predicate".to_owned(),
            ),
            _ => (
                format!("passes {}", self.written(filter)),
                "correct the filter".to_owned(),
            ),
        }
    }

    /// `filter` as the rule's file writes it, between backticks: `` `reside_in("app/**")` ``.
    fn written(&self, filter: &PyStep) -> String {
        if let PyArgs::Written(written) = &filter.args {
            return format!("the predicate `{}`", written.description);
        }
        if let PyArgs::Pattern { source, flags } = &filter.args {
            let pattern = self.words.pattern(source, flags);
            return format!("`{}({pattern})`", self.words.step(filter.name));
        }
        let args: Vec<&str> = match &filter.args {
            PyArgs::Glob(glob) => vec![glob],
            PyArgs::Names(names) => names.iter().map(String::as_str).collect(),
            _ => Vec::new(),
        };
        format!("`{}`", self.words.called(filter.name, &args))
    }
}
