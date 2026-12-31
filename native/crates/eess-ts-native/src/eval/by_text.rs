//! A glob of what a module imports, written as the module writes its import: `./x*`, `../x*` (bug
//! 1181). An import is matched by the path it leads to, never by a text that starts with a dot, so
//! such a glob passes over the imports it is written for: `notImportFrom('./legacy*')` is green over
//! every `import './legacy-api.js'`.
//!
//! It matches as it always did. What is told is a rule that passes because of it: each such glob is
//! asked a second time by the text, and where an import, or a module, that passes would not pass
//! then, the rule has a finding that names the import and the glob to write. Nothing is said where the
//! rule's answer is the same both ways: another glob of it answers for the import, the module is not
//! one it is about, or it reports the import already.
use eess_kernel::glob::{Glob, negation};
use eess_kernel::glob_syntax::globs_beside_the_braces;
use eess_kernel::violation::UNSUPPRESSABLE;

use super::judge::host_order::may_select;
use super::{Cond, Context, Pred, Rule, Target};
use crate::eval_rest::RestCond;
use crate::misread::{as_glob, quoted};
use crate::project::{File, ModuleEdge};

/// A path as an import writes it: how many folders up it starts, and the rest. `None` for one that
/// starts with no dot.
fn from_here(text: &str) -> Option<(usize, &str)> {
    let (mut up, mut rest) = (0, text);
    loop {
        if let Some(after) = rest.strip_prefix("./") {
            rest = after;
        } else if let Some(after) = rest.strip_prefix("../") {
            up += 1;
            rest = after;
        } else {
            return (rest.len() < text.len()).then_some((up, rest));
        }
    }
}

/// A glob that starts with a dot, to be asked of an import's text; `half`: the braces of another make it (bug 1225).
struct Dotted {
    half: Option<String>,
    /// The `!`s before it, as written, and whether they negate it.
    negation: String,
    negated: bool,
    up: usize,
    rest: String,
    glob: Glob,
}

impl Dotted {
    /// `glob` where it starts with a dot, or each that its braces make and that does.
    fn of(glob: &str) -> Vec<Dotted> {
        let (pattern, _) = negation(glob);
        if let Some(whole) = Dotted::read(glob, pattern, None) {
            return vec![whole];
        }
        let halves = globs_beside_the_braces(pattern)
            .unwrap_or_default()
            .into_iter();
        halves
            .filter_map(|half| Dotted::read(glob, &half, Some(half.clone())))
            .collect()
    }
    /// `pattern`, which is `glob` without its `!`, or a half of that.
    fn read(glob: &str, pattern: &str, half: Option<String>) -> Option<Dotted> {
        let (bare, negated) = negation(glob);
        let (up, rest) = from_here(pattern)?;
        Some(Dotted {
            half,
            negation: glob[..glob.len() - bare.len()].to_string(),
            negated,
            up,
            rest: rest.to_string(),
            glob: Glob::new(rest, true).ok()?,
        })
    }

    /// It as a finding names it, of `glob`.
    fn shown(&self, glob: &str) -> String {
        match &self.half {
            Some(half) => of_the_braces(half, glob),
            None => quoted(glob),
        }
    }

    /// Whether the pattern, without its `!`, matches the text of `edge`.
    fn names(&self, edge: &ModuleEdge) -> bool {
        from_here(&edge.specifier)
            .is_some_and(|(up, rest)| up == self.up && self.glob.is_match(rest))
    }

    /// What to write so that `edge` of `file` is named, by what is matched: for a folder of that name
    /// anywhere, where the glob has a name to look for, and for the one folder it stands for in `file`.
    fn ways(&self, context: &Context, file: &File, edge: &ModuleEdge) -> Vec<String> {
        let Some(path) = edge.path() else {
            return Vec::new();
        };
        let mut folder = file.path.as_str();
        for _ in 0..=self.up {
            folder = folder.rsplit_once('/').map_or("", |(above, _)| above);
        }
        let (before, folder) = named_from(context, file, folder);
        let folder = as_glob(folder);
        let named = holds_a_name(&self.rest);
        let here = match context.root_of(&file.path) {
            // The root itself, which is named as the folder it is: `**` alone would be every package too.
            Some(root) if folder.is_empty() && !named => {
                let name = root.rsplit('/').next().unwrap_or(root);
                format!("**/{}/", as_glob(name))
            }
            _ if folder.is_empty() => before.to_string(),
            _ => format!("{before}{folder}/"),
        };
        let whole = || {
            let (before, path) = named_from(context, file, path);
            format!("{before}{}", as_glob(path))
        };
        let tails = tails(&self.rest, path);
        let names_it = |way: &String| {
            Target::import(way).is_ok_and(|way| {
                let one = std::slice::from_ref(&way);
                context.target(&file.path, edge, one).is_some()
            })
        };
        let first = |before: &str| {
            let written = tails.iter().map(|tail| format!("{before}{tail}"));
            written.into_iter().find(names_it)
        };
        let anywhere = named.then(|| first("**/")).flatten();
        let here = first(&here)
            .or_else(|| Some(whole()).filter(names_it))
            .filter(|here| anywhere.as_ref() != Some(here));
        // The `!` of a half stands before the braces.
        let before = if self.half.is_none() {
            self.negation.as_str()
        } else {
            ""
        };
        let ways = anywhere.into_iter().chain(here);
        ways.map(|way| format!("{before}{way}")).collect()
    }
}

/// A path as a glob names it that is written for `file`'s project, and what is written before it: from the
/// project's folder, or from the repository's root, which only a glob that starts with `**/` is read from,
/// or whole.
fn named_from<'p>(context: &Context, file: &File, path: &'p str) -> (&'static str, &'p str) {
    let under = eess_kernel::path_universe::name_under;
    let from_root = context
        .root_of(&file.path)
        .and_then(|root| under(root, path));
    let from_repo = context
        .repo_root
        .as_deref()
        .and_then(|root| under(root, path));
    match (from_root, from_repo) {
        (Some(name), _) => ("", name),
        (None, Some(name)) => ("**/", name),
        (None, None) => ("", path),
    }
}

/// `rest` as it may name `path`, which an import leads to: as it is, with the file's own extension for the
/// `.js` that an import writes or for none, and with the file of a folder.
fn tails(rest: &str, path: &str) -> Vec<String> {
    let file = path.rsplit('/').next().unwrap_or(path);
    let stem = [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .find_map(|declared| file.strip_suffix(declared))
        .or_else(|| file.rsplit_once('.').map(|(stem, _)| stem));
    let extension = stem.map_or("", |stem| &file[stem.len()..]);
    let without = ["js", "jsx", "mjs", "cjs"]
        .iter()
        .find_map(|js| rest.strip_suffix(js)?.strip_suffix('.'));
    let mut tails = vec![rest.to_string()];
    tails.extend(without.map(|stem| format!("{stem}{extension}")));
    tails.push(format!("{rest}{extension}"));
    tails.push(format!("{}/{file}", rest.trim_end_matches('/')));
    tails
}

/// Whether the first part of a glob holds a name to look for in any folder. `**/*` for a `./*` would be
/// every import there is, and `**/*.ts` for a `./*.js`.
fn holds_a_name(rest: &str) -> bool {
    let first = rest.split('/').next().unwrap_or(rest);
    let name = if first.len() == rest.len() {
        first.split('.').next().unwrap_or(first)
    } else {
        first
    };
    name.contains(char::is_alphanumeric)
}

/// A step's globs, one of which (`at`) is asked by the text in place of the path.
struct Step<'r> {
    globs: &'r [Target],
    at: usize,
    dotted: Dotted,
    ignore_type: bool,
}

impl Step<'_> {
    fn reads(&self, edge: &ModuleEdge) -> bool {
        edge.kind != "require" && !(self.ignore_type && edge.type_only)
    }
    /// Whether one of the globs holds for the import, as the engine asks them.
    fn holds(&self, context: &Context, file: &File, edge: &ModuleEdge) -> bool {
        context.target(&file.path, edge, self.globs).is_some()
    }
    /// The same, with the one glob asked by the text too.
    fn holds_by_text(&self, context: &Context, file: &File, edge: &ModuleEdge) -> bool {
        if !self.dotted.names(edge) {
            return self.holds(context, file, edge);
        }
        // By its text the pattern matches: a `!` leaves the import out, whatever the path says.
        !self.dotted.negated
            || self.globs.iter().enumerate().any(|(at, glob)| {
                let one = std::slice::from_ref(glob);
                at != self.at && context.target(&file.path, edge, one).is_some()
            })
    }
    /// The imports of `file` that pass `cond` and would not by the text.
    fn passed_over<'f>(
        &self,
        cond: &Cond,
        context: &Context,
        file: &'f File,
    ) -> Vec<&'f ModuleEdge> {
        let now = |edge: &&ModuleEdge| self.holds(context, file, edge);
        let by_text = |edge: &&ModuleEdge| self.holds_by_text(context, file, edge);
        let read = file.edges.iter().filter(|edge| self.reads(edge));
        match cond {
            Cond::NotImportFrom { .. } => read.filter(|e| !now(e) && by_text(e)).collect(),
            Cond::Rest(_) => read
                .filter(|e| matches!(e.kind, "import" | "reexport") && !e.type_only)
                .filter(|e| !now(e) && by_text(e))
                .collect(),
            Cond::OnlyImportFrom { .. } => read.filter(|e| now(e) && !by_text(e)).collect(),
            Cond::DependOn { .. } => {
                let runs = |edge: &&ModuleEdge| edge.kind == "import" || !edge.type_only;
                let read: Vec<&ModuleEdge> = read.filter(runs).collect();
                let met = read.iter().any(now) && !read.iter().any(by_text);
                let left_out = read
                    .into_iter()
                    .filter(|edge| met && self.dotted.names(edge));
                left_out.collect()
            }
            _ => Vec::new(),
        }
    }
}

/// Each glob of a step that starts with a dot, and each that its braces make and that does.
fn dotted<'r>(
    written: &'r [String],
    globs: &'r [Target],
    ignore_type: bool,
) -> impl Iterator<Item = (&'r str, Step<'r>)> {
    written.iter().enumerate().flat_map(move |(at, glob)| {
        Dotted::of(glob).into_iter().map(move |dotted| {
            let step = Step {
                globs,
                at,
                dotted,
                ignore_type,
            };
            (glob.as_str(), step)
        })
    })
}

/// The globs a condition asks of what a module imports, each as written and compiled.
fn of_condition(cond: &Cond) -> Option<(&[String], &[Target], bool)> {
    match cond {
        Cond::NotImportFrom {
            globs,
            matchers,
            ignore_type,
        }
        | Cond::OnlyImportFrom {
            globs,
            matchers,
            ignore_type,
        }
        | Cond::DependOn {
            globs,
            matchers,
            ignore_type,
        } => Some((globs, matchers, *ignore_type)),
        Cond::Rest(RestCond::TypeImportsOnly { globs, matchers }) => Some((globs, matchers, false)),
        _ => None,
    }
}

/// A glob of the rule that passes over an import written so, and what is said of it.
pub(super) struct Told {
    pub glob: String,
    pub message: String,
    /// `None` where no glob of the kind would find it.
    pub remedy: Option<String>,
}

/// What `step`'s glob passes over, the first of `over` named.
fn told(
    context: &Context,
    (glob, step): (&str, &Step),
    of: &str,
    over: &[(&File, &ModuleEdge)],
) -> Option<Told> {
    let (file, edge) = *over.first()?;
    let shown = |path| named_from(context, file, path).1;
    let remedy = remedy(context, &step.dotted, file, edge)?;
    let count = match over.len() {
        1 => "1 import is".to_string(),
        many => format!("{many} imports are"),
    };
    Some(Told {
        glob: glob.to_string(),
        message: format!(
            "A glob of this rule's import {of} passes over the import it is written for: {}:{} imports {}, which leads to {}, and {} is matched against that path and not against the text ({count} passed over so). {remedy} {UNSUPPRESSABLE}",
            shown(&file.path),
            edge.line,
            quoted(&edge.specifier),
            quoted(shown(edge.path()?)),
            step.dotted.shown(glob),
        ),
        remedy: Some(remedy),
    })
}

/// A glob that the braces of `whole` make, as a finding names it.
pub(super) fn of_the_braces(half: &str, whole: &str) -> String {
    format!("{} (in the braces of {})", quoted(half), quoted(whole))
}

/// What to write in place of a glob, as a sentence.
fn remedy(context: &Context, dotted: &Dotted, file: &File, edge: &ModuleEdge) -> Option<String> {
    let named = quoted(named_from(context, file, edge.path()?).1);
    let ways = dotted.ways(context, file, edge);
    let place = dotted.half.as_deref().map_or(String::new(), in_its_place);
    let sentence = match ways.as_slice() {
        [anywhere, here] => format!(
            "To name {named}, write {}, or {} for that folder alone{place} (each as it is written in a rule file's string).",
            quoted(anywhere),
            quoted(here),
        ),
        [one] => format!(
            "To name {named}, write {}{place} (as it is written in a rule file's string), and one such glob for each folder it is meant for.",
            quoted(one),
        ),
        _ => return None,
    };
    Some(sentence)
}

/// Where to write what is offered for `half`.
pub(super) fn in_its_place(half: &str) -> String {
    format!(", in the place of {} in the braces", quoted(half))
}

/// One reading of a rule's predicates over a module: with one glob of one of its import predicates,
/// written with a dot, asked by the text too. The predicates are read as the selection reads them
/// (`judge::host_order`), so one written by hand after the glob is asked of the modules that it lets through.
pub(super) struct Reading<'r> {
    glob: &'r str,
    step: Step<'r>,
    leaf: &'r Pred,
}

impl<'r> Reading<'r> {
    /// Each reading of `rule`: none of a query, which is read off its selection alone, as the other
    /// findings about a rule's globs are not said of it.
    pub(super) fn all(rule: &'r Rule) -> Vec<Reading<'r>> {
        let mut out = Vec::new();
        if rule.head == "modules" && !rule.queried {
            readings(&rule.preds, &mut out);
        }
        out
    }
    /// The imports of `file` that the glob names by their text.
    fn named<'f>(&self, file: &'f File) -> impl Iterator<Item = &'f ModuleEdge> {
        let read = file.edges.iter().filter(|edge| self.step.reads(edge));
        read.filter(|edge| self.step.dotted.names(edge))
    }
    /// Whether it may read `file` otherwise than the path does.
    pub(super) fn is_of(&self, file: &File) -> bool {
        self.named(file).next().is_some()
    }
    /// Whether `pred` holds for `file`, where it is the predicate of this glob.
    pub(super) fn holds(&self, context: &Context, pred: &Pred, file: &File) -> Option<bool> {
        let Pred::Imports { negate, .. } = pred else {
            return None;
        };
        std::ptr::eq(pred, self.leaf).then(|| {
            let mut read = file.edges.iter().filter(|edge| self.step.reads(edge));
            read.any(|edge| self.step.holds_by_text(context, file, edge)) != *negate
        })
    }
}

/// Each glob that starts with a dot in the import predicates of `preds`, with the predicate it is in.
fn readings<'r>(preds: &'r [Pred], out: &mut Vec<Reading<'r>>) {
    for pred in preds {
        match pred {
            Pred::Imports {
                written,
                globs,
                ignore_type,
                ..
            } => {
                let found = dotted(written, globs, *ignore_type);
                out.extend(found.map(|(glob, step)| Reading {
                    glob,
                    step,
                    leaf: pred,
                }));
            }
            Pred::Not(inner) => readings(std::slice::from_ref(inner), out),
            Pred::And(list) | Pred::Or(list) => readings(list, out),
            _ => {}
        }
    }
}

/// What is told of the globs of a rule: each once, though another step has it too.
#[derive(Default)]
struct Found {
    told: Vec<Told>,
    /// Those told of, each with the half of its braces that it is told of.
    of: Vec<(String, Option<String>)>,
}

impl Found {
    fn has(&self, glob: &str, step: &Step) -> bool {
        let mut of = self.of.iter();
        of.any(|(told, half)| told == glob && *half == step.dotted.half)
    }
    fn add(&mut self, of: (&str, &Step), told: Option<Told>) {
        if let Some(told) = told {
            self.of.push((of.0.to_string(), of.1.dotted.half.clone()));
            self.told.push(told);
        }
    }
}

/// What the globs of the rule's import predicates pass over: the modules that the rule leaves out, and would
/// not by the text. Asked once the predicates written by hand are answered.
pub(super) fn of_predicates(rule: &Rule, context: &Context) -> Vec<Told> {
    let mut found = Found::default();
    for reading in Reading::all(rule) {
        let of = (reading.glob, &reading.step);
        if found.has(of.0, of.1) {
            continue;
        }
        let files = context.project.files.iter();
        let over: Vec<(&File, &ModuleEdge)> = files
            .filter(|file| {
                let only = rule.only.as_ref();
                only.is_none_or(|only| only.file(&file.path))
                    && reading.is_of(file)
                    && !may_select(rule, context, file, None)
                    && may_select(rule, context, file, Some(&reading))
            })
            .flat_map(|file| reading.named(file).map(move |edge| (file, edge)))
            .collect();
        found.add(of, told(context, of, "predicate", &over));
    }
    found.told
}

/// What the globs of the rule's conditions pass over among the imports of the modules it judges.
pub(super) fn of_conditions(
    rule: &Rule,
    context: &Context,
    judged: &[(&File, Vec<usize>)],
) -> Vec<Told> {
    let mut found = Found::default();
    for cond in &rule.conds {
        let Some((written, globs, ignore_type)) = of_condition(cond) else {
            continue;
        };
        for (glob, step) in dotted(written, globs, ignore_type) {
            let of = (glob, &step);
            if found.has(glob, &step) {
                continue;
            }
            let over: Vec<(&File, &ModuleEdge)> = judged
                .iter()
                .flat_map(|(file, _)| {
                    let over = step.passed_over(cond, context, file);
                    over.into_iter().map(move |edge| (*file, edge))
                })
                .collect();
            found.add(of, told(context, of, "condition", &over));
        }
    }
    found.told
}

/// The remedy of a finding that a condition over `globs` has of `edges` already, where one of the
/// globs is written as one of those imports is.
pub(super) fn remedy_of(
    context: &Context,
    globs: &[String],
    file: &File,
    edges: &[ModuleEdge],
) -> Option<String> {
    globs.iter().find_map(|glob| {
        let mut dotted = Dotted::of(glob).into_iter();
        dotted.find_map(|dotted| {
            let mut edges = edges.iter().filter(|_| !dotted.negated);
            remedy(
                context,
                &dotted,
                file,
                edges.find(|edge| dotted.names(edge))?,
            )
        })
    })
}

#[cfg(test)]
mod tests;
