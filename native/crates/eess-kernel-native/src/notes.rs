//! What a run's verdict rests on (plan 0686, task 42): said beside the verdict, and never a finding, for
//! nothing it says is wrong with the code (a folder the walk left out, the environment the rules were
//! judged in), or nothing a rule could be failed for (a declaration the project's configuration
//! contradicts). A dialect says them of a rule, its host hands them on with the run request (`notes`), and
//! the kernel says each once, in each format a run writes: on the terminal a line after the summary; in
//! JSON the document's `notes`; on GitHub a line of the log, and an annotation where the note warns, for a
//! step shows no more than ten. What the rules of a run say of one kind it says in one line ([`Told`]).
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::missing::Declares;
use crate::report::OutputFormat;
use crate::session::Session;

/// How many of what it lists a note names, the rest counted: a note is read beside every run.
const NAMED: usize = 8;

/// What the line of the texts that rules declare missing begins with.
const DECLARE_MISSING: &str = "the rules declare missing: ";

/// One of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    /// Whether what it says may be wrong, and is somebody's to look at.
    pub warns: bool,
    /// The project it is about, where its text does not name it: said where a run's notes are of more than one.
    pub project: Option<String>,
    pub told: Told,
}

/// How what several rules of a run say is told.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Told {
    /// Each text once.
    #[default]
    Once,
    /// In one line: the text, and after it what each rule lists.
    Together(Vec<String>),
    /// A line for each count, of the rules that looked at least ([`looked_at`]), the text what this one looked at; a report for
    /// a program holds each ([`rules`]).
    Least(Looked),
    /// No line of its own: how many rules do not say how much they looked at, for "every rule" is not said of a run that has one.
    Silent(usize),
    /// In one line: the text, and after it what each rule declares missing; a report for a program holds each ([`rules`]).
    Declares(Vec<Declares>),
}

/// How much of what it could have looked at a rule did: what its receipt carries beside the verdict (plan 1285), and the rule's
/// entry in a report for a program.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Looked {
    /// The rule in words, and its id.
    pub rule: String,
    #[serde(rename = "ruleId", default)]
    pub id: Option<String>,
    pub examined: u64,
    /// How many there are of what it is about; none where that is no part of a whole, the pairs of a comparison.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<u64>,
    /// What it counts, in the plural: `modules`.
    pub unit: String,
    /// How many each side holds, of a rule that compares two: their sum would not say that one of them has come to one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sides: Vec<LookedSide>,
    /// The project it is about, as its author names it, where its dialect says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// What the rule declares missing, and how often a condition of it let something by on each: a pass that rests on a
    /// declaration is told from a plain pass by this (ADR-014). Empty for a rule that declares nothing, and then left out.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub declared_missing: BTreeMap<String, u64>,
}

/// One side of a rule that compares two: what its author calls it, as the findings name it, and how many it holds, whichever
/// direction the rule asks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookedSide {
    pub label: String,
    pub count: u64,
}

/// A number of things in memory, every one of which fits.
fn number(of: usize) -> u64 {
    u64::try_from(of).unwrap_or(u64::MAX)
}

impl Looked {
    /// What the rule that is `rule` in words looked at, by its `id` where it has one: `examined` of the `of` that there are, each
    /// a `unit`.
    pub fn at_part(
        (rule, id): (&str, Option<&str>),
        examined: usize,
        of: Option<usize>,
        unit: &str,
    ) -> Looked {
        Looked {
            rule: rule.to_owned(),
            id: id.map(str::to_owned),
            examined: number(examined),
            of: of.map(number),
            unit: unit.to_owned(),
            ..Looked::default()
        }
    }

    /// The same rule, of two sides: each with its label and how many it holds.
    pub fn of_sides(self, sides: [(&str, usize); 2]) -> Looked {
        let sides = sides.map(|(label, count)| LookedSide {
            label: label.to_owned(),
            count: number(count),
        });
        Looked {
            unit: "subjects".to_owned(),
            sides: sides.into(),
            ..self
        }
    }

    fn named(&self) -> &str {
        self.id.as_deref().unwrap_or(&self.rule)
    }

    /// What it looked at, where its dialect has no words of its own for it.
    fn at(&self) -> String {
        let Looked { examined, unit, .. } = self;
        if !self.sides.is_empty() {
            let sides = self.sides.iter();
            let sides = sides.map(|side| format!("{} ({})", side.label, side.count));
            return sides.collect::<Vec<_>>().join(" and ");
        }
        match self.of {
            None => format!("{examined} {unit}"),
            Some(0) => format!("no {unit}"),
            Some(of) if *examined == 0 => format!("none of {of} {unit}"),
            Some(of) if *examined == of && of > 1 => format!("all {of} {unit}"),
            Some(of) => format!("{examined} of {of} {unit}"),
        }
    }

    /// Whether it looked at all there is, and there is some.
    fn at_everything(&self) -> bool {
        self.examined > 0 && self.of == Some(self.examined)
    }

    /// Whether it looked at some of what there is and not at all of it.
    fn at_a_part(&self) -> bool {
        self.of
            .is_some_and(|of| 0 < self.examined && self.examined < of)
    }

    /// The smaller part first, and what is no part of a whole last.
    fn by_part(&self, other: &Looked) -> Ordering {
        let part = |one: &Looked, of: u64| u128::from(one.examined) * u128::from(of.max(1));
        match (self.of, other.of) {
            (Some(mine), Some(others)) => part(self, others).cmp(&part(other, mine)),
            (None, None) => self.examined.cmp(&other.examined),
            (mine, others) => mine.is_none().cmp(&others.is_none()),
        }
    }
}

impl Declares {
    /// The rule and what it declares, as a line of several rules' has them.
    fn listed(&self) -> String {
        let each = self.missing.iter().map(|text| format!("`{text}`"));
        let texts: Vec<String> = each.collect();
        let rule = self.rule_id.as_deref().unwrap_or(&self.rule);
        format!("{} (`{rule}`)", listed(&texts, ", "))
    }

    /// The rule's entry of a run, as [`looked_entry`] has one: nothing was let by on a target that nothing meets.
    fn entry(&self) -> Value {
        let missing = self.missing.iter().map(|text| (text.clone(), json!(0)));
        json!({
            "rule": self.rule,
            "ruleId": self.rule_id,
            "examined": self.examined,
            "declaredMissing": missing.collect::<Map<String, Value>>(),
        })
    }
}

/// `items` as a note lists them, the first of them and then how many more.
pub fn listed(items: &[String], between: &str) -> String {
    let first = items.iter().take(NAMED).map(String::as_str);
    let more = items.len().saturating_sub(NAMED);
    let more = (more > 0).then(|| format!("and {more} more"));
    first
        .chain(more.as_deref())
        .collect::<Vec<_>>()
        .join(between)
}

impl Note {
    /// A note that warns of nothing.
    pub fn says(text: String) -> Note {
        Note {
            text,
            warns: false,
            project: None,
            told: Told::Once,
        }
    }

    /// What a rule declares missing (`.expectMissing()`, plan 1248), as a receipt carries it.
    pub fn declares(declares: Declares) -> Note {
        Note {
            told: Told::Declares(vec![declares]),
            ..Note::says(DECLARE_MISSING.into())
        }
    }

    /// How much a rule looked at, in the kernel's words.
    pub fn looked(looked: Looked) -> Note {
        Note {
            text: looked.at(),
            warns: false,
            project: None,
            told: Told::Least(looked),
        }
    }

    /// That a rule does not say how much it looked at: one of a builder that its author wrote, or of a dialect that has no number.
    pub(crate) fn silent() -> Note {
        Note {
            told: Told::Silent(1),
            ..Note::says(String::new())
        }
    }

    /// The same line, of a dialect that says beside it how much the rule looked at ([`Told::Least`]): that has the rule's entry.
    pub fn together(declares: &Declares) -> Note {
        Note {
            told: Told::Together(vec![declares.listed()]),
            ..Note::says(DECLARE_MISSING.into())
        }
    }

    /// A note as a host hands it on, as [`Note::for_host`] gave it. `Err`: one that is none, named.
    pub fn of_host(value: &Value) -> Result<Note, String> {
        let read = || -> Option<Note> {
            let text = |value: &Value| value.as_str().map(str::to_owned);
            let said = text(value.get("text")?)?;
            let warns = value.get("warns")?.as_bool()?;
            let project = value.get("project").map(text);
            let (said, told) = match (value.get("listed"), value.get("looked")) {
                (Some(listed), None) => {
                    let items = listed.get("items")?.as_array()?.iter().map(text);
                    (
                        text(listed.get("begins")?)?,
                        Told::Together(items.collect::<Option<_>>()?),
                    )
                }
                (None, Some(looked)) => (
                    text(looked.get("at")?)?,
                    Told::Least(Looked::deserialize(looked).ok()?),
                ),
                (None, None) => (said, Told::Once),
                (Some(_), Some(_)) => return None,
            };
            Some(Note {
                text: said,
                warns,
                project: project.map_or(Some(None), |project| project.map(Some))?,
                told,
            })
        };
        read().ok_or_else(|| format!("a note that is not {{\"text\", \"warns\"}}: {value}"))
    }

    /// A note as a dialect's answer gives it to its host: what it says of this rule, and what a run makes one line of several of.
    pub fn for_host(&self) -> Value {
        let mut note = json!({ "text": self.alone(), "warns": self.warns });
        if let Some(project) = &self.project {
            note["project"] = json!(project);
        }
        match &self.told {
            Told::Once | Told::Declares(_) | Told::Silent(_) => {}
            Told::Together(items) => {
                note["listed"] = json!({ "begins": self.text, "items": items });
            }
            Told::Least(looked) => {
                note["looked"] = json!(looked);
                note["looked"]["at"] = json!(self.text);
            }
        }
        note
    }

    /// What it says where it is the only one of its kind.
    fn alone(&self) -> String {
        match &self.told {
            Told::Once | Told::Silent(_) => self.text.clone(),
            Told::Together(items) => format!("{}{}", self.text, listed(items, "; ")),
            Told::Declares(rules) => {
                let rules: Vec<String> = rules.iter().map(Declares::listed).collect();
                format!("{}{}", self.text, listed(&rules, "; "))
            }
            Told::Least(looked) => format!("`{}` looked at {}", looked.named(), self.text),
        }
    }

    /// Takes in what `other` lists, where the two are one line; whether they are.
    fn takes_in(&mut self, other: &Note) -> bool {
        let alike =
            self.text == other.text && self.warns == other.warns && self.project == other.project;
        match (&mut self.told, &other.told) {
            (Told::Together(items), Told::Together(more)) if alike => {
                for item in more {
                    if !items.contains(item) {
                        items.push(item.clone());
                    }
                }
                true
            }
            (Told::Declares(rules), Told::Declares(more)) if alike => {
                rules.extend(more.iter().cloned());
                true
            }
            (Told::Silent(rules), Told::Silent(more)) => {
                *rules += more;
                true
            }
            // Each rule's is its own, though two are alike.
            (Told::Once, Told::Once) => alike,
            _ => false,
        }
    }
}

/// How much each rule of `notes` looked at, for a program to read: each a [`Looked`].
pub(crate) fn rules(notes: &[Note]) -> Vec<Value> {
    notes
        .iter()
        .flat_map(|note| match &note.told {
            Told::Least(looked) => vec![json!(looked)],
            Told::Declares(rules) => rules.iter().map(Declares::entry).collect(),
            Told::Once | Told::Together(_) | Told::Silent(_) => Vec::new(),
        })
        .collect()
}

/// What a run says at its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Said {
    pub text: String,
    /// What stands under it, each on a line of its own.
    pub under: Vec<String>,
    /// Whether what it says may be wrong ([`Note::warns`]).
    pub warns: bool,
}

impl Said {
    /// All of it as one text.
    pub(crate) fn whole(&self) -> String {
        if self.under.is_empty() {
            return self.text.clone();
        }
        format!("{} {}", self.text, self.under.join("; "))
    }
}

/// The rules of one name that looked at the same, `at`: named once, with how many they are, for a repository runs one set of
/// rules over each of its packages.
struct Alike<'a> {
    at: &'a str,
    name: &'a str,
    rules: Vec<&'a Looked>,
}

/// All the rules of one name: how many, and of which projects.
#[derive(Default)]
struct OfName<'a> {
    rules: usize,
    projects: BTreeSet<&'a str>,
}

impl<'a> Alike<'a> {
    /// The rules of `sorted`, in which those that looked at the same stand together.
    fn of(sorted: &[(&'a str, &'a Looked)]) -> Vec<Alike<'a>> {
        let mut out: Vec<Alike<'a>> = Vec::new();
        for &(at, rule) in sorted {
            let name = rule.named();
            let mut same = out.iter_mut().rev().take_while(|one| one.at == at);
            match same.find(|one| one.name == name) {
                Some(one) => one.rules.push(rule),
                None => out.push(Alike {
                    at,
                    name,
                    rules: vec![rule],
                }),
            }
        }
        out
    }

    /// The name, how many rules they are, and their project where rules of this name are of several. `least`: of how many of
    /// this name they looked at least, for the others are not said.
    fn said(&self, all: &OfName<'_>, least: bool) -> String {
        let mut said = format!("`{}`", self.name);
        if self.rules.len() > 1 {
            said.push_str(&format!(" \u{d7}{}", self.rules.len()));
        }
        let projects = self.rules.iter().filter_map(|rule| rule.project.as_deref());
        let projects: BTreeSet<&str> = projects.collect();
        if let (Some(project), 1) = (projects.first(), projects.len())
            && all.projects.len() > 1
        {
            said.push_str(&format!(" in `{project}`"));
        }
        if least && all.rules > self.rules.len() {
            said.push_str(&format!(" (the least of {})", all.rules));
        }
        said
    }
}

/// What a run says of how much its rules looked at (plan 1285): of one rule what it did; and of several a line for each count,
/// the smallest part first, with the names of those that looked at it, at most eight in all.
///
/// Of a run with more than eight, each name once, where it looked at least. Not among them: a rule that looked at everything; one
/// that looked at nothing, which is a finding, or is declared to; and one of no whole, whose part is not known.
///
/// `silent`: how many more rules ran that do not say it.
fn looked_at(looked: &[(&str, &Looked)], silent: usize) -> Option<(String, Vec<String>)> {
    let but = match silent {
        0 => String::new(),
        1 => " (1 other rule does not say)".to_owned(),
        more => format!(" ({more} other rules do not say)"),
    };
    if let [(at, only)] = looked {
        let text = format!("`{}` looked at {at}{but}", only.named());
        return Some((text, Vec::new()));
    }
    let mut sorted = looked.to_vec();
    sorted.sort_by(|(at, one), (at_too, other)| one.by_part(other).then_with(|| at.cmp(at_too)));
    let mut whole: Vec<&str> = Vec::new();
    for (at, _) in looked.iter().filter(|(_, one)| one.at_everything()) {
        if !whole.contains(at) {
            whole.push(at);
        }
    }
    let whole = (!whole.is_empty()).then(|| whole.join(", "));
    // How many files a project has come to is said here or nowhere.
    if let Some(whole) = &whole
        && looked.iter().all(|(_, one)| one.at_everything())
    {
        return Some((
            format!("every rule looked at everything{but}: {whole}"),
            Vec::new(),
        ));
    }
    let mut names: HashMap<&str, OfName> = HashMap::new();
    for (_, one) in looked {
        let all = names.entry(one.named()).or_default();
        all.rules += 1;
        all.projects.extend(one.project.as_deref());
    }
    let mut alike = Alike::of(&sorted);
    let each = alike.len() <= NAMED;
    if !each {
        let mut named = HashSet::new();
        alike.retain(|one| {
            let mut rules = one.rules.iter();
            rules.any(|rule| rule.at_a_part()) && named.insert(one.name)
        });
        if alike.is_empty() {
            let said = |whole| {
                (
                    format!("no rule looked at a part only{but}: {whole}"),
                    Vec::new(),
                )
            };
            return whole.map(said);
        }
    }
    let mut left = NAMED;
    let mut lines = Vec::new();
    for same in alike.chunk_by(|one, next| one.at == next.at) {
        let named = &same[..same.len().min(left)];
        let Some(first) = named.first() else {
            break;
        };
        left -= named.len();
        let names = named
            .iter()
            .filter_map(|one| Some(one.said(names.get(one.name)?, !each)));
        let mut names: Vec<String> = names.collect();
        if named.len() < same.len() {
            names.push(format!("and {} more", same.len() - named.len()));
        }
        lines.push(format!("{}: {}", first.at, names.join(", ")));
    }
    let text = if each {
        format!("what each rule looked at{but}:")
    } else {
        format!("the rules that looked at least, of {}{but}:", looked.len())
    };
    (!looked.is_empty()).then_some((text, lines))
}

/// What `notes` say at a run's end: how much its rules looked at in one place ([`looked_at`]), and what is of several projects
/// each with the project's.
pub(crate) fn said(notes: &[Note]) -> Vec<Said> {
    let looked = notes.iter().filter_map(|note| match &note.told {
        Told::Least(looked) => Some((note.text.as_str(), looked)),
        _ => None,
    });
    let looked: Vec<(&str, &Looked)> = looked.collect();
    let silent = notes.iter().map(|note| match note.told {
        Told::Silent(rules) => rules,
        _ => 0,
    });
    let mut looked = looked_at(&looked, silent.sum());
    let mut projects = notes.iter().filter_map(|note| note.project.as_ref());
    let one = projects.next();
    let several = projects.any(|project| Some(project) != one);
    let mut out = Vec::new();
    for note in notes {
        let (text, under) = match &note.told {
            // Where the first of them stands, so the lines of a run have one order whichever it is.
            Told::Least(_) => match looked.take() {
                Some(said) => said,
                None => continue,
            },
            Told::Silent(_) => continue,
            Told::Once | Told::Together(_) | Told::Declares(_) => (note.alone(), Vec::new()),
        };
        let of = note.project.as_ref().filter(|_| several);
        out.push(Said {
            text: of.map_or(text.clone(), |project| format!("`{project}`: {text}")),
            under,
            warns: note.warns,
        });
    }
    out
}

/// What GitHub shows of a note: the annotation of one that warns, and of any other its lines in the log. None begins a line
/// of its own, which a path of the project's could make a command of.
fn for_github(said: &Said) -> String {
    if said.warns {
        let text = (said.whole())
            .replace('%', "%25")
            .replace('\r', "%0D")
            .replace('\n', "%0A");
        format!("::warning title=eess::{text}\n")
    } else {
        on_lines(said, |text| text.replace(['\r', '\n'], " "))
    }
}

/// A note as a person reads it: its text, and what stands under it further in.
fn on_lines(said: &Said, written: impl Fn(&str) -> String) -> String {
    let mut lines = format!("  {}\n", written(&said.text));
    for line in &said.under {
        lines.push_str(&format!("    {}\n", written(line)));
    }
    lines
}

impl Session {
    /// Keeps `note` to be said at the run's end, once however many rules rest on it.
    pub fn note(&mut self, note: Note) {
        let kept = self.notes_mut();
        if !kept.iter_mut().any(|one| one.takes_in(&note)) {
            kept.push(note);
        }
    }

    /// Keeps a note that a host hands on beside the receipts of a run: one of how much a rule looked at is of a receipt that does
    /// not say it, which then is no silent one.
    pub fn note_of_host(&mut self, note: Note) {
        if matches!(note.told, Told::Least(_)) {
            for one in self.notes_mut() {
                if let Told::Silent(rules) = &mut one.told {
                    *rules = rules.saturating_sub(1);
                }
            }
        }
        self.note(note);
    }

    /// Says what the verdict rests on, in a format whose report did not hold it: JSON's did.
    pub fn say_notes(&mut self, format: OutputFormat) {
        let said = said(self.notes());
        match format {
            OutputFormat::Json => {}
            OutputFormat::Terminal => said
                .iter()
                .for_each(|note| self.write_stderr(&on_lines(note, str::to_owned))),
            OutputFormat::Github => said
                .iter()
                .for_each(|note| self.write_stdout(&for_github(note))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noted(notes: Vec<Note>) -> Session {
        let mut session = Session::new("/p");
        notes.into_iter().for_each(|note| session.note(note));
        session
    }

    fn warning(text: &str) -> Note {
        Note {
            warns: true,
            ..Note::says(text.to_owned())
        }
    }

    fn three() -> Session {
        noted(vec![
            Note::says("read 3 files under `a\n::error::b`".to_owned()),
            warning("100% a,\nb"),
            Note::says("read 3 files under `a\n::error::b`".to_owned()),
        ])
    }

    /// What the rule `id` looked at: `examined` of `of` modules.
    fn at(id: &str, examined: u64, of: impl Into<Option<u64>>) -> Looked {
        Looked {
            rule: format!("the rule {id}"),
            id: Some(id.to_owned()),
            examined,
            of: of.into(),
            unit: "modules".to_owned(),
            ..Looked::default()
        }
    }

    /// The rule `id` that looked at `examined` of `of`, in the kernel's words.
    fn looked(id: &str, examined: u64, of: impl Into<Option<u64>>) -> Note {
        Note::looked(at(id, examined, of))
    }

    /// Each note at a run's end as one text.
    fn texts(notes: Vec<Note>) -> Vec<String> {
        let session = noted(notes);
        said(session.notes()).iter().map(Said::whole).collect()
    }

    /// What a run says on the terminal of rules that looked at `looked`.
    fn on_the_terminal(looked: Vec<Looked>) -> String {
        let mut session = noted(looked.into_iter().map(Note::looked).collect());
        session.say_notes(OutputFormat::Terminal);
        session.stderr
    }

    #[test]
    fn a_note_is_said_once_in_each_format() {
        let mut session = three();
        session.say_notes(OutputFormat::Terminal);
        assert_eq!(
            session.stderr,
            "  read 3 files under `a\n::error::b`\n  100% a,\nb\n"
        );
        assert_eq!(session.stdout, "");
        // An annotation where it warns, and no line that GitHub would take for a command of its own.
        let mut session = three();
        session.say_notes(OutputFormat::Github);
        assert_eq!(
            session.stdout,
            "  read 3 files under `a ::error::b`\n::warning title=eess::100%25 a,%0Ab\n"
        );
        // A JSON document holds them itself.
        let mut session = three();
        session.say_notes(OutputFormat::Json);
        assert_eq!((session.stdout, session.stderr), Default::default());
    }

    #[test]
    fn what_rules_declare_missing_is_one_line_and_an_entry_for_each_rule() {
        let declares = |id: Option<&str>, missing: &[&str]| {
            Note::declares(Declares {
                rule: "modules should not import".into(),
                rule_id: id.map(str::to_owned),
                examined: 3,
                missing: missing.iter().map(|&text| text.to_owned()).collect(),
            })
        };
        let notes = vec![
            declares(Some("no/v1"), &["src/v1/**", "src/v0/**"]),
            Note::says("read 3 files".into()),
            declares(None, &["src/old/**"]),
        ];
        let session = noted(notes);
        assert_eq!(
            said(session.notes()),
            [
                "the rules declare missing: `src/v1/**`, `src/v0/**` (`no/v1`); `src/old/**` (`modules should not import`)",
                "read 3 files"
            ]
            .map(|text| Said {
                text: text.to_owned(),
                under: Vec::new(),
                warns: false
            })
        );
        assert_eq!(
            json!(rules(session.notes())),
            json!([
                { "rule": "modules should not import", "ruleId": "no/v1", "examined": 3, "declaredMissing": { "src/v1/**": 0, "src/v0/**": 0 } },
                { "rule": "modules should not import", "ruleId": null, "examined": 3, "declaredMissing": { "src/old/**": 0 } }
            ])
        );
    }

    #[test]
    fn what_several_rules_list_is_one_line_and_bounded() {
        let lists = |items: &[&str]| Note {
            told: Told::Together(items.iter().map(|&item| item.to_owned()).collect()),
            ..Note::says("not checked: ".to_owned())
        };
        assert_eq!(
            texts(vec![
                looked("all", 2, 2),
                lists(&["a", "b"]),
                looked("one", 1, 2),
                lists(&["b", "c"])
            ]),
            [
                "what each rule looked at: 1 of 2 modules: `one`; all 2 modules: `all`",
                "not checked: a; b; c"
            ]
        );
        assert_eq!(
            texts(vec![
                lists(&["1", "2", "3", "4", "5"]),
                lists(&["6", "7", "8", "9"])
            ]),
            ["not checked: 1; 2; 3; 4; 5; 6; 7; 8; and 1 more"]
        );
    }

    /// Of a few rules each, the smallest part first whatever each is about, and what is no part of a whole last.
    #[test]
    fn a_run_says_what_each_rule_looked_at() {
        let functions = |mut one: Looked| {
            one.unit = "functions".to_owned();
            one
        };
        let pairs = Looked {
            unit: "pairs".to_owned(),
            ..at("spec/rows", 16, None)
        };
        let two = Looked {
            unit: "pairs".to_owned(),
            ..at("spec/two", 2, None)
        };
        assert_eq!(
            on_the_terminal(vec![
                pairs,
                functions(at("all", 2329, 2329)),
                at("few", 10, 489),
                functions(at("as few", 20, 978)),
                at("fewer", 1, 489),
                two,
                at("no-legacy", 0, 489),
                at("over nothing", 0, 0),
            ]),
            "  what each rule looked at:
    no modules: `over nothing`
    none of 489 modules: `no-legacy`
    1 of 489 modules: `fewer`
    10 of 489 modules: `few`
    20 of 978 functions: `as few`
    all 2329 functions: `all`
    2 pairs: `spec/two`
    16 pairs: `spec/rows`
"
        );
        // Those that looked at the same stand in one line, in the order of the rules.
        assert_eq!(
            on_the_terminal(vec![at("b", 1, 3), at("c", 3, 3), at("a", 1, 3)]),
            "  what each rule looked at:\n    1 of 3 modules: `b`, `a`\n    all 3 modules: `c`\n"
        );
        // Of one rule it is one line, and a rule with no id is named by its words.
        let no_id = Looked {
            id: None,
            ..at("a", 5, 293)
        };
        for (one, line) in [
            (at("a", 5, 293), "`a` looked at 5 of 293 modules"),
            (no_id, "`the rule a` looked at 5 of 293 modules"),
            (at("a", 0, 293), "`a` looked at none of 293 modules"),
            (at("a", 293, 293), "`a` looked at all 293 modules"),
            (at("a", 1, 1), "`a` looked at 1 of 1 modules"),
        ] {
            assert_eq!(on_the_terminal(vec![one]), format!("  {line}\n"));
        }
        assert_eq!(on_the_terminal(Vec::new()), "");
    }

    /// A rule of two sides says how many each holds, in its author's own words for them: 28 and 28 is no 55 and 1.
    #[test]
    fn a_rule_of_two_sides_says_how_many_each_holds() {
        let looked = Looked::at_part(("correspondence", Some("spec/index")), 29, None, "pairs")
            .of_sides([("index row", 28), ("ADR file", 1)]);
        assert_eq!(
            on_the_terminal(vec![looked.clone()]),
            "  `spec/index` looked at index row (28) and ADR file (1)\n"
        );
        assert_eq!(
            on_the_terminal(vec![at("a", 1, 3), looked.clone()]),
            "  what each rule looked at:\n    1 of 3 modules: `a`\n    index row (28) and ADR file (1): `spec/index`\n"
        );
        let entry = json!({
            "rule": "correspondence", "ruleId": "spec/index", "examined": 29, "unit": "subjects",
            "sides": [{ "label": "index row", "count": 28 }, { "label": "ADR file", "count": 1 }],
        });
        assert_eq!(json!(looked), entry);
        // As a host hands it on.
        let note = Note::looked(looked);
        assert_eq!(Note::of_host(&note.for_host()), Ok(note));
        // A rule that compares nothing has no such member.
        assert!(json!(at("a", 1, 3)).get("sides").is_none());
    }

    #[test]
    fn a_part_is_of_a_rule_by_its_words_and_its_id() {
        let of = |id, of| json!(Looked::at_part(("links", id), 2, of, "links"));
        assert_eq!(
            of(Some("a"), Some(7)),
            json!({ "rule": "links", "ruleId": "a", "examined": 2, "of": 7, "unit": "links" })
        );
        assert_eq!(
            of(None, None),
            json!({ "rule": "links", "ruleId": null, "examined": 2, "unit": "links" })
        );
    }

    /// Of more than eight, those that looked at least and no more names than eight.
    #[test]
    fn a_run_of_many_rules_names_the_eight_that_looked_at_least() {
        let many = |from: u64, to: u64, of: u64| {
            let rules = (from..=to).map(move |n| at(&format!("r{n}"), n, of));
            rules.collect::<Vec<Looked>>()
        };
        // Eight are each rule, and nine are more than that.
        assert!(on_the_terminal(many(1, 8, 100)).starts_with("  what each rule looked at:\n"));
        let nine = on_the_terminal(many(1, 9, 100));
        assert!(
            nine.starts_with(
                "  the rules that looked at least, of 9:\n    1 of 100 modules: `r1`\n"
            )
        );
        assert!(nine.ends_with("    8 of 100 modules: `r8`\n"), "{nine}");
        // Neither one that looked at everything, nor at nothing, nor at what is no part of a whole.
        let mut others = vec![
            at("no-legacy", 0, 100),
            at("rows", 3, None),
            at("all", 100, 100),
        ];
        others.extend(many(40, 47, 100));
        let least = on_the_terminal(others);
        assert!(
            least.starts_with(
                "  the rules that looked at least, of 11:\n    40 of 100 modules: `r40`\n"
            ),
            "{least}"
        );
        assert!(least.ends_with("    47 of 100 modules: `r47`\n"), "{least}");
        // More at one count than there is room for are counted.
        let same =
            |names: std::ops::Range<u64>, n: u64| names.map(move |i| at(&format!("s{i}"), n, 100));
        let crowded = same(0..6, 1).chain(same(6..11, 2)).chain(same(11..13, 3));
        assert_eq!(
            on_the_terminal(crowded.collect()),
            "  the rules that looked at least, of 13:
    1 of 100 modules: `s0`, `s1`, `s2`, `s3`, `s4`, `s5`
    2 of 100 modules: `s6`, `s7`, and 3 more
"
        );
    }

    /// One set of rules over each package of a repository: a name is said once, or the eight would be of one rule.
    #[test]
    fn rules_of_one_name_are_named_once() {
        let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
        let of_package = |n: u64, part: u64| {
            names
                .iter()
                .zip(1u64..)
                .map(move |(name, at_least)| Looked {
                    project: Some(format!("packages/{n}/tsconfig.json")),
                    ..at(name, at_least * part, 100 * part)
                })
        };
        // Alike in each of seven packages.
        let alike = on_the_terminal((0..7).flat_map(|n| of_package(n, 1)).collect());
        assert!(
            alike.starts_with(
                "  the rules that looked at least, of 63:\n    1 of 100 modules: `a` \u{d7}7\n    2 of 100 modules: `b` \u{d7}7\n"
            ),
            "{alike}"
        );
        assert!(
            alike.ends_with("    8 of 100 modules: `h` \u{d7}7\n"),
            "{alike}"
        );
        // In two of three they looked at the same part of more: said where it is, and of how many it is the least.
        let mut differ: Vec<Looked> = (0..3).flat_map(|n| of_package(n, n.max(1))).collect();
        differ.push(at("a", 1, 1000));
        let differ = on_the_terminal(differ);
        assert!(
            differ.starts_with(
                "  the rules that looked at least, of 28:\n    1 of 1000 modules: `a` (the least of 4)\n    2 of 100 modules: `b` \u{d7}2 (the least of 3)\n"
            ),
            "{differ}"
        );
        // Of a few, each number is said, and whose it is.
        assert_eq!(
            on_the_terminal(
                [1, 2]
                    .into_iter()
                    .flat_map(|n| of_package(n, n))
                    .filter(|one| one.named() == "a")
                    .collect()
            ),
            "  what each rule looked at:
    1 of 100 modules: `a` in `packages/1/tsconfig.json`
    2 of 200 modules: `a` in `packages/2/tsconfig.json`
"
        );
        // Two rules of one project share an id: there is no more to tell them by.
        let one_project = |n: u64| Looked {
            project: Some("tsconfig.json".to_owned()),
            ..at("a", n, 293)
        };
        assert_eq!(
            on_the_terminal(vec![one_project(22), one_project(1)]),
            "  what each rule looked at:\n    1 of 293 modules: `a`\n    22 of 293 modules: `a`\n"
        );
    }

    /// A project that has come to load three files is green in every rule, and this is where it shows.
    #[test]
    fn rules_that_looked_at_everything_say_how_much_that_is() {
        let functions = Looked {
            unit: "functions".to_owned(),
            ..at("b", 9, 9)
        };
        let all = vec![at("a", 3, 3), functions, at("c", 3, 3)];
        assert_eq!(
            on_the_terminal(all.clone()),
            "  every rule looked at everything: all 3 modules, all 9 functions\n"
        );
        // Beside more that looked at nothing than are named, too.
        let mut mixed = all;
        mixed.extend((0..8).map(|n| at(&format!("no{n}"), 0, 3)));
        assert_eq!(
            on_the_terminal(mixed),
            "  no rule looked at a part only: all 3 modules, all 9 functions\n"
        );
        let nothing = (0..9).map(|n| at(&format!("no{n}"), 0, 3));
        assert_eq!(on_the_terminal(nothing.collect()), "");
    }

    /// "Each rule" and "every rule" are true: rules that do not say how much they looked at are counted beside them, and nothing is
    /// said where none does. A note that a host hands on is of one of those receipts.
    #[test]
    fn rules_that_do_not_say_it_are_counted() {
        let beside = |silent: usize, rules: Vec<Looked>| {
            let quiet = (0..silent).map(|_| Note::silent());
            let mut session = noted(quiet.chain(rules.into_iter().map(Note::looked)).collect());
            session.say_notes(OutputFormat::Terminal);
            session.stderr
        };
        assert_eq!(beside(2, Vec::new()), "");
        assert_eq!(
            beside(2, vec![at("a", 1, 3)]),
            "  `a` looked at 1 of 3 modules (2 other rules do not say)\n"
        );
        assert_eq!(
            beside(1, vec![at("a", 1, 3), at("b", 3, 3)]),
            "  what each rule looked at (1 other rule does not say):\n    1 of 3 modules: `a`\n    all 3 modules: `b`\n"
        );
        let every = |silent| beside(silent, vec![at("a", 3, 3), at("b", 3, 3)]);
        assert_eq!(
            every(1),
            "  every rule looked at everything (1 other rule does not say): all 3 modules\n"
        );
        let many: Vec<Looked> = (0..8).map(|n| at(&format!("no{n}"), 0, 3)).collect();
        let and = |one: Looked| many.iter().cloned().chain([one]).collect();
        assert_eq!(
            beside(3, and(at("a", 1, 3))),
            "  the rules that looked at least, of 9 (3 other rules do not say):\n    1 of 3 modules: `a`\n"
        );
        assert_eq!(
            beside(3, and(at("a", 3, 3))),
            "  no rule looked at a part only (3 other rules do not say): all 3 modules\n"
        );
        // Two receipts that say nothing, and the note of one of them.
        let mut session = noted(vec![Note::silent(), Note::silent()]);
        session.note_of_host(looked("a", 1, 3));
        assert_eq!(
            texts(session.notes().to_vec()),
            ["`a` looked at 1 of 3 modules (1 other rule does not say)"]
        );
        assert_eq!(json!(rules(session.notes())).as_array().unwrap().len(), 1);
    }

    /// The lines are lines of GitHub's log too, none of which a path can make a command of; and in JSON one text, with an entry
    /// for each rule, two alike as well.
    #[test]
    fn what_each_rule_looked_at_is_said_in_each_format() {
        let mut session = noted(vec![
            looked("a", 1, 2),
            looked("::error::b\n::c", 1, 2),
            looked("a", 0, 2),
        ]);
        session.say_notes(OutputFormat::Github);
        assert_eq!(
            session.stdout,
            "  what each rule looked at:\n    none of 2 modules: `a`\n    1 of 2 modules: `a`, `::error::b ::c`\n"
        );
        let session = noted(vec![
            looked("a", 1, 2),
            looked("a", 1, 2),
            looked("rows", 3, None),
        ]);
        assert_eq!(
            said(session.notes())[0].whole(),
            "what each rule looked at: 1 of 2 modules: `a` \u{d7}2; 3 modules: `rows`"
        );
        let a = json!({ "rule": "the rule a", "ruleId": "a", "examined": 1, "of": 2, "unit": "modules" });
        let rows =
            json!({ "rule": "the rule rows", "ruleId": "rows", "examined": 3, "unit": "modules" });
        assert_eq!(json!(rules(session.notes())), json!([a, a, rows]));
        let whole = Looked {
            id: None,
            project: Some("tsconfig.json".to_owned()),
            declared_missing: BTreeMap::from([("src/v1/**".to_owned(), 0)]),
            ..at("a", 1, 2)
        };
        assert_eq!(
            json!(whole).to_string(),
            r#"{"rule":"the rule a","ruleId":null,"examined":1,"of":2,"unit":"modules","project":"tsconfig.json","declaredMissing":{"src/v1/**":0}}"#
        );
    }

    #[test]
    fn a_note_names_its_project_where_a_run_is_of_two() {
        let of = |project: &str, text: &str| Note {
            project: Some(project.to_owned()),
            ..Note::says(text.to_owned())
        };
        let read = Note::says("read 2 files under `/b`".to_owned());
        assert_eq!(texts(vec![of("/a", "3 found"), read.clone()])[0], "3 found");
        assert_eq!(
            texts(vec![of("/a", "3 found"), read, of("/b", "3 found")]),
            ["`/a`: 3 found", "read 2 files under `/b`", "`/b`: 3 found"]
        );
    }

    #[test]
    fn a_note_is_handed_on_whole() {
        let list = Note {
            told: Told::Together(vec!["a".to_owned(), "b".to_owned()]),
            project: Some("/a".to_owned()),
            ..warning("not checked: ")
        };
        assert_eq!(list.for_host()["text"], "not checked: a; b");
        let of_no_id = Note {
            text: "1 of the 2 calls".to_owned(),
            ..Note::looked(Looked {
                rule: "calls".to_owned(),
                id: None,
                ..at("a", 1, 2)
            })
        };
        assert_eq!(
            of_no_id.for_host()["text"],
            "`calls` looked at 1 of the 2 calls"
        );
        for note in [
            warning("a"),
            list,
            looked("one", 1, 2),
            looked("rows", 1, None),
            of_no_id,
        ] {
            assert_eq!(Note::of_host(&note.for_host()), Ok(note));
        }
    }

    #[test]
    fn a_note_that_is_none_is_named() {
        let looked = json!({ "rule": "a", "examined": 1, "of": 2, "unit": "calls", "at": "b" });
        let without = |key: &str| {
            let mut looked = looked.clone();
            looked.as_object_mut().unwrap().remove(key);
            json!({ "text": "a", "warns": false, "looked": looked })
        };
        for none in [
            json!("a"),
            json!({ "text": "a" }),
            json!({ "warns": false }),
            json!({ "text": "a", "warns": false, "project": 1 }),
            json!({ "text": "a", "warns": false, "listed": { "begins": "a", "items": [1] } }),
            json!({ "text": "a", "warns": false, "listed": { "begins": "a", "items": [] }, "looked": looked }),
            without("rule"),
            without("examined"),
            without("unit"),
            without("at"),
        ] {
            assert!(
                Note::of_host(&none).is_err_and(|said| said.contains(&none.to_string())),
                "{none}"
            );
        }
    }
}
