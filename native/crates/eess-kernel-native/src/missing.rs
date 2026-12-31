//! What a rule declares missing, `.expectMissing()` (ADR-018 rule 3, plan 1248): a text of its own that names nothing yet, or
//! nothing any more, and is meant so. It lowers no ban. What is wrong with a declaration is asked and said here, once for every
//! dialect: that it is stale, that it has expired, and that a name one letter off is there. The dialect says what the rule names,
//! and what its project holds.
use std::collections::HashSet;

use serde_json::Value;

use serde::{Deserialize, Serialize};

use crate::glob::Glob;
use crate::words::Words;

/// One text that a rule declares missing, and the near names its author says are something else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    pub text: String,
    pub not: Vec<String>,
}

/// What one rule declares missing, as its receipt carries it beside the verdict (ADR-014, plan 1248): nothing met the rule's
/// target, and here is where the rule says that this is right.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Declares {
    /// The rule in words, and its id.
    pub rule: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    pub examined: i64,
    /// The texts, as the rule writes them.
    pub missing: Vec<String>,
}

/// What several rules declare missing, an entry for each that declares anything: behind a pointer in the evidence, which every
/// receipt and every thrown error holds and few have any of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Declared(Vec<Declares>);

impl Declared {
    /// `rules`, or none where there are none.
    pub fn of(rules: Vec<Declares>) -> Option<Box<Declared>> {
        (!rules.is_empty()).then(|| Box::new(Declared(rules)))
    }

    pub fn rules(&self) -> impl Iterator<Item = &Declares> {
        self.0.iter()
    }
}

/// What is wrong with a declaration: what is said of it after "this rule's", and what to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub message: String,
    pub fix: String,
}

/// A name that is there, beside the place where a glob goes past what is there.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Near {
    /// How many letters it is from the glob's.
    pub apart: usize,
    /// Whether one slip of the hand makes the one of the other ([`one_slip`]).
    pub slip: bool,
    /// Where it is.
    pub place: String,
    /// The glob as far as its own name for it, with this one in its place: `src/v2` for `src/v1/**`.
    pub written: String,
    /// The glob with this name in the place of its own, `src/v2/**`: what to write where this one is meant. A glob that ends
    /// with a folder's name gets a `/**`, or it would reach nothing in it.
    pub whole: String,
}

/// What a declared glob names, there from another folder than the one it is read from: `src/legacy/db.ts` for `legacy/**`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Elsewhere {
    /// The first file there, and how many more folders have one.
    pub place: String,
    pub more: usize,
    /// The glob that reaches it, `src/legacy/**`, or `**/packages/a/src/legacy/**` of what is written from the repository's folder.
    pub written: String,
    /// What `not` says of it where it is something else: that glob, or `**/legacy/**` of several.
    pub answer: String,
}

/// What is said, where a file is there now, of one that a build makes (ADR-018).
const MADE_BY_A_BUILD: &str = "Where a build makes that file, run the build before the rules in a fresh clone too: no text of the rule is right both with it and without it.";

impl Missing {
    /// What the arguments of one step declare: one text or more, or one text and `{ not }`, a name or a list of them.
    ///
    /// # Errors
    /// The arguments are none of these; the words are for the rule's author.
    pub fn read(args: &[Value], words: &Words) -> Result<Vec<Missing>, String> {
        let step = words.step("expectMissing");
        let text = |value: &Value| {
            let text = value.as_str().filter(|text| !text.is_empty());
            text.map(str::to_owned)
        };
        let of = |values: &[Value]| values.iter().map(text).collect::<Option<Vec<String>>>();
        let read = match args {
            [name, Value::Object(options)] => {
                let not = match options.get("not").filter(|_| options.len() == 1) {
                    Some(Value::Array(names)) if !names.is_empty() => of(names),
                    Some(name) => text(name).map(|name| vec![name]),
                    None => None,
                };
                text(name)
                    .zip(not)
                    .map(|(text, not)| vec![Missing { text, not }])
            }
            [] => None,
            names => of(names).map(|names| {
                let read = names.into_iter();
                read.map(|text| Missing { text, not: vec![] }).collect()
            }),
        };
        read.ok_or_else(|| {
            format!(
                "{step}() takes the texts that the rule names, or one of them and `{}`, which is a name or a list of names",
                words.option("not", "…")
            )
        })
    }

    /// The declaration as its author writes it.
    fn declared(&self, words: &Words) -> String {
        words.called("expectMissing", &[&self.text])
    }

    /// Of a text that the rule does not name; `names`: what it does.
    pub fn stale(&self, names: &[&str], words: &Words) -> Fault {
        let names: Vec<String> = names.iter().map(|name| words.text(name)).collect();
        let named = match names.as_slice() {
            [] => "names nothing that can be declared missing".to_owned(),
            names => format!("names {}", names.join(", ")),
        };
        Fault {
            message: format!(
                ".{} is stale: the rule {named}, and not {}",
                self.declared(words),
                words.text(&self.text)
            ),
            fix: "Write the text as the rule has it, or remove the declaration.".to_owned(),
        }
    }

    /// Of a text that something meets; `by`: what does.
    pub fn expired(&self, by: &str, words: &Words) -> Fault {
        Fault {
            message: format!(".{} has expired: {by} is there", self.declared(words)),
            fix: "Remove the declaration.".to_owned(),
        }
    }

    /// [`Missing::expired`], where a file of the project is what meets it.
    pub fn expired_file(&self, file: &str, words: &Words) -> Fault {
        let expired = self.expired(file, words);
        Fault {
            fix: format!("{} {MADE_BY_A_BUILD}", expired.fix),
            ..expired
        }
    }

    /// Of a text whose glob a folder meets, and nothing in it: `folder` is there, and `glob` never reaches what it holds.
    pub fn expired_folder(&self, folder: &str, glob: &str, words: &Words) -> Fault {
        let glob = glob.trim_end_matches('/');
        let inside = format!("{glob}/**");
        let last = glob.rsplit('/').next().unwrap_or(glob);
        let files = if last.contains('*') {
            " If files alone are meant, write their ending in the glob."
        } else {
            ""
        };
        Fault {
            message: format!(
                ".{} has expired: the folder {folder} is there, and the glob matches it and nothing in it",
                self.declared(words)
            ),
            fix: format!(
                "Remove the declaration, and write {} in the rule to reach what is in it.{files}",
                words.text(&inside)
            ),
        }
    }

    /// Of a text with a name one letter off that is there; `met`: whether anything meets the glob with that name in it. That
    /// glob is what it says to write first: an author who misspelt the text misspelt it in the declaration too.
    pub fn near(&self, near: &Near, met: bool, words: &Words) -> Fault {
        let written = words.text(&near.written);
        let mut answered: Vec<&str> = self.not.iter().map(String::as_str).collect();
        answered.push(&near.written);
        let then = if met {
            "write it in the rule and remove the declaration"
        } else {
            "write it in the rule and declare that missing, for nothing meets it either"
        };
        Fault {
            message: format!(
                ".{} has a near name: {written} is there ({}), {}",
                self.declared(words),
                near.place,
                if near.apart == 1 {
                    "one letter off"
                } else {
                    "with two letters the other way round"
                }
            ),
            fix: format!(
                "If {} is meant, {then}. If {} is right as it is, say that {written} is something else: .{}.",
                words.text(&near.whole),
                words.text(&self.text),
                words.called_with_option("expectMissing", &self.text, "not", &answered)
            ),
        }
    }

    /// Of a text whose `glob` is met from another folder ([`elsewhere`]).
    pub fn elsewhere(&self, glob: &str, there: &Elsewhere, words: &Words) -> Fault {
        let written = words.text(&there.written);
        let mut answered: Vec<&str> = self.not.iter().map(String::as_str).collect();
        answered.push(&there.answer);
        let (more, one, are) = match there.more {
            0 => (String::new(), "that is", "it is"),
            more => {
                let folders = if more == 1 { "folder" } else { "folders" };
                let more = format!(", with what is in {more} more {folders}");
                (more, "one of them is", "they are")
            }
        };
        let of = words.text(glob);
        Fault {
            message: format!(
                ".{} hides {}, which is there{more}: a glob is read from the project's folder, and {of} is written from another",
                self.declared(words),
                there.place
            ),
            fix: format!(
                "If {one} meant, write {written} in the rule and remove the declaration. If {of} is right as it is, say that {are} something else: .{}.",
                words.called_with_option("expectMissing", &self.text, "not", &answered)
            ),
        }
    }

    /// The nearest name to `glob`, which the declared text stands for, that is one slip off, that is there, and that the
    /// declaration does not answer.
    ///
    /// # Errors
    /// `glob` is none.
    pub fn unanswered<'p>(
        &self,
        glob: &str,
        paths: &(impl Iterator<Item = &'p str> + Clone),
    ) -> Result<Option<Near>, String> {
        let near = near(glob, paths)?;
        Ok(near
            .into_iter()
            .find(|near| near.slip && !self.not.contains(&near.written)))
    }
}

/// The first folder over `paths` that `glob` matches as it is written, `**/infra`, `src/inf*` or `src/infra/`: what is in it is
/// there, and the glob matches none of that. A glob that ends in `**` reaches what is in a folder, and is not asked.
///
/// # Errors
/// `glob` is none.
pub fn folder_met<'p>(
    glob: &str,
    paths: impl Iterator<Item = &'p str>,
) -> Result<Option<&'p str>, String> {
    let glob = in_the_project(glob);
    if glob.ends_with("**") {
        return Ok(None);
    }
    let named = Glob::new(glob, true)?;
    let folders = paths.flat_map(|path| path.match_indices('/').map(|(at, _)| &path[..at]));
    Ok(folders
        .into_iter()
        .find(|folder| !folder.is_empty() && named.is_match(folder)))
}

/// A file, by its names from each folder that a glob is read from, and by its name from the repository's folder, from which a glob is
/// read where it begins with `**/` alone.
pub struct Named<'p> {
    pub read_from: Vec<&'p str>,
    pub repository: Option<&'p str>,
}

/// Where a file of `files` meets `glob` from another folder than one that a glob is read from: its author reckoned from there, from
/// `src`, from a package's own folder or from the repository's, and the rule reaches none of it. But for what `not` answers, a glob
/// or a folder; a glob from any folder, `**/legacy/**`, is met where it is.
///
/// # Errors
/// `glob` is none.
pub fn elsewhere<'p>(
    glob: &str,
    not: &[String],
    files: impl Iterator<Item = Named<'p>>,
) -> Result<Option<Elsewhere>, String> {
    let glob = in_the_project(glob);
    let in_a_file = Glob::new(glob, false)?;
    // One that ends in `**` reaches what is in a folder that it names.
    let in_a_folder = match glob.ends_with("**") {
        true => None,
        false => Some(Glob::new(glob, true)?),
    };
    let answers: Vec<Glob> = not
        .iter()
        .filter_map(|not| Glob::new(in_the_project(not), true).ok())
        .collect();
    let folders =
        |path: &str| -> Vec<usize> { path.match_indices('/').map(|(at, _)| at).collect() };
    // The glob from the folder of `path` where it meets the file, or a folder of it.
    let from = |path: &str, starts: Vec<usize>| {
        starts.into_iter().find_map(|at| {
            let (over, inside) = path.split_at(at);
            if in_a_file.is_match(inside) {
                return Some(format!("{over}{glob}"));
            }
            let named = in_a_folder.as_ref()?;
            let mut ends = folders(inside).into_iter();
            ends.any(|end| named.is_match(&inside[..end]))
                .then(|| format!("{over}{glob}/**"))
        })
    };
    let below = |path: &str| -> Vec<usize> { folders(path).iter().map(|at| at + 1).collect() };
    let mut there: Vec<(String, &str)> = Vec::new();
    for file in files {
        let names = || file.read_from.iter().chain(&file.repository).copied();
        let answered = |path: &str| {
            let folders = folders(path).into_iter().map(|end| &path[..end]);
            let mut places = folders.chain([path]);
            places.any(|place| answers.iter().any(|answer| answer.is_match(place)))
        };
        if names().any(answered) {
            continue;
        }
        let mut read = file.read_from.iter();
        let read = read.find_map(|path| Some((from(path, below(path))?, *path)));
        let met = read.or_else(|| {
            let path = file.repository?;
            let mut starts = below(path);
            starts.insert(0, 0);
            Some((format!("**/{}", from(path, starts)?), path))
        });
        if let Some((written, path)) = met
            && there.iter().all(|(had, _)| *had != written)
        {
            there.push((written, path));
        }
    }
    there.sort_unstable();
    let more = there.len().saturating_sub(1);
    Ok(there.into_iter().next().map(|(written, place)| Elsewhere {
        place: place.to_owned(),
        more,
        answer: match (more, written.ends_with("/**") && !glob.ends_with("**")) {
            (0, _) => written.clone(),
            (_, false) => format!("**/{glob}"),
            (_, true) => format!("**/{glob}/**"),
        },
        written,
    }))
}

/// `glob` without the leading `./` and the trailing `/` that no name of a file has.
fn in_the_project(glob: &str) -> &str {
    glob.strip_prefix("./")
        .unwrap_or(glob)
        .trim_end_matches('/')
}

/// How many letters are added, dropped or changed between two names (Levenshtein's distance).
pub fn distance(one: &str, other: &str) -> usize {
    let other: Vec<char> = other.chars().collect();
    let mut row: Vec<usize> = (0..=other.len()).collect();
    for (at, letter) in one.chars().enumerate() {
        let mut over = at;
        row[0] = at + 1;
        for (to, its) in other.iter().enumerate() {
            let changed = over + usize::from(letter != *its);
            over = row[to + 1];
            row[to + 1] = changed.min(over + 1).min(row[to] + 1);
        }
    }
    row.last().copied().unwrap_or_default()
}

/// Whether two names are one slip of the hand apart: a letter added, dropped or changed, or two neighbours that changed places,
/// which [`distance`] counts as two (`infar` for `infra`).
fn one_slip(one: &str, other: &str) -> bool {
    let differ: Vec<(char, char)> = one
        .chars()
        .zip(other.chars())
        .skip_while(|(a, b)| a == b)
        .collect();
    let swapped = match differ.as_slice() {
        [(a, b), (c, d), rest @ ..] => a == d && b == c && rest.iter().all(|(a, b)| a == b),
        _ => false,
    };
    distance(one, other) == 1 || (swapped && one.chars().count() == other.chars().count())
}

/// What `paths` has beside the first name of `glob` that nothing there meets: each folder or file that is at most a third of that
/// name's letters from it, or one slip, the nearest first. Nothing where that name is a set, or one letter, which every other is one from.
///
/// # Errors
/// `glob` is none.
pub fn near<'p>(
    glob: &str,
    paths: &(impl Iterator<Item = &'p str> + Clone),
) -> Result<Vec<Near>, String> {
    let names: Vec<&str> = in_the_project(glob).split('/').collect();
    for (nth, name) in names.iter().enumerate() {
        let before = &names[..nth];
        let folder = Glob::new(&before.join("/"), true)?;
        let named = Glob::new(name, true)?;
        let anywhere = before.iter().all(|name| *name == "**");
        let letters = name.chars().count();
        let mut near: Vec<Near> = Vec::new();
        let mut met = false;
        // Each folder is over many paths, and is asked once: a glob for any folder is asked of all of them.
        let mut asked: HashSet<&str> = HashSet::new();
        for path in paths.clone() {
            let ends = path.match_indices('/').map(|(at, _)| at);
            for end in ends.chain([path.len()]) {
                let place = &path[..end];
                if !asked.insert(place) {
                    continue;
                }
                let (above, own) = place.rsplit_once('/').unwrap_or(("", place));
                let beside = if above.is_empty() {
                    anywhere
                } else {
                    nth > 0 && folder.is_match(above)
                };
                if !beside {
                    continue;
                }
                met |= named.is_match(own);
                // Two names are at least as far apart as one is longer than the other.
                let far = letters.div_ceil(3);
                if own.chars().count().abs_diff(letters) > far {
                    continue;
                }
                let (apart, slip) = (distance(name, own), one_slip(name, own));
                if !slip && apart > far {
                    continue;
                }
                let mut written = before.to_vec();
                written.push(own);
                let ends = written.join("/");
                written.extend(&names[nth + 1..]);
                if nth + 1 == names.len() && end < path.len() {
                    written.push("**");
                }
                near.push(Near {
                    apart,
                    slip,
                    place: place.to_owned(),
                    written: ends,
                    whole: written.join("/"),
                });
            }
        }
        if met {
            continue;
        }
        if letters < 2 || name.contains(['*', '?', '[', '(', '{', '\\']) {
            break;
        }
        near.sort_unstable();
        return Ok(near);
    }
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::TYPESCRIPT;
    use serde_json::json;

    fn missing(text: &str, not: &[&str]) -> Missing {
        Missing {
            text: text.to_owned(),
            not: not.iter().map(|name| (*name).to_owned()).collect(),
        }
    }

    fn python() -> Words {
        let spelling = json!({ "expectMissing": "expect_missing", "not": "not_" });
        Words::of_host(Some(&json!({ "language": "python", "spelling": spelling }))).unwrap()
    }

    /// The step's arguments: texts, or one text and what is not meant.
    #[test]
    fn a_step_declares_texts_or_one_with_what_is_not_meant() {
        let read = |args: Value| Missing::read(args.as_array().unwrap(), &TYPESCRIPT);
        assert_eq!(
            read(json!(["a/**", "b"])),
            Ok(vec![missing("a/**", &[]), missing("b", &[])])
        );
        assert_eq!(
            read(json!(["a/**", { "not": "b" }])),
            Ok(vec![missing("a/**", &["b"])])
        );
        assert_eq!(
            read(json!(["a", { "not": ["b", "c"] }])),
            Ok(vec![missing("a", &["b", "c"])])
        );
        for none in [
            json!([]),
            json!([""]),
            json!(["a", 1]),
            json!([{ "not": "b" }]),
            json!(["a", {}]),
            json!(["a", { "not": [] }]),
            json!(["a", { "not": [1] }]),
            json!(["a", { "not": "" }]),
            json!(["a", { "not": "b", "is": "c" }]),
            json!(["a", "b", { "not": "c" }]),
        ] {
            assert_eq!(
                read(none.clone()).unwrap_err(),
                "expectMissing() takes the texts that the rule names, or one of them and `not: …`, which is a name or a list of names",
                "{none}"
            );
        }
        let told = Missing::read(&[], &python()).unwrap_err();
        assert!(told.starts_with("expect_missing() takes") && told.contains("`not_=…`"));
    }

    /// Each finding, in the words of the language that the rule is written in.
    #[test]
    fn each_finding_names_the_declaration_as_it_is_written() {
        let declared = missing("src/v1/**", &["src/v3"]);
        let near = Near {
            apart: 1,
            slip: true,
            place: "src/v2".to_owned(),
            written: "src/v2".to_owned(),
            whole: "src/v2/**".to_owned(),
        };
        assert_eq!(
            declared.stale(&["src/v1", "x"], &TYPESCRIPT).message,
            ".expectMissing('src/v1/**') is stale: the rule names 'src/v1', 'x', and not 'src/v1/**'"
        );
        assert_eq!(
            declared.stale(&[], &TYPESCRIPT).message,
            ".expectMissing('src/v1/**') is stale: the rule names nothing that can be declared missing, and not 'src/v1/**'"
        );
        assert_eq!(
            declared.expired("src/v1/a.ts", &python()).message,
            ".expect_missing(\"src/v1/**\") has expired: src/v1/a.ts is there"
        );
        let (by, file) = (
            declared.expired("src/v1/a.ts", &TYPESCRIPT),
            declared.expired_file("src/v1/a.ts", &TYPESCRIPT),
        );
        assert_eq!(
            (&by.message, &*by.fix),
            (&file.message, "Remove the declaration.")
        );
        assert!(file.fix.starts_with(
            "Remove the declaration. Where a build makes that file, run the build before"
        ));
        let told = declared.near(&near, true, &TYPESCRIPT);
        assert_eq!(
            told.message,
            ".expectMissing('src/v1/**') has a near name: 'src/v2' is there (src/v2), one letter off"
        );
        assert_eq!(
            told.fix,
            "If 'src/v2/**' is meant, write it in the rule and remove the declaration. If 'src/v1/**' is right as it is, say that 'src/v2' is something else: .expectMissing('src/v1/**', { not: ['src/v3', 'src/v2'] })."
        );
        let told = missing("app/v1/**", &[]).near(&near, false, &python());
        assert!(
            told.fix.starts_with("If \"src/v2/**\" is meant, write it in the rule and declare that missing, for nothing meets it either. "),
            "{}",
            told.fix
        );
        assert!(
            told.fix
                .ends_with(".expect_missing(\"app/v1/**\", not_=\"src/v2\")."),
            "{}",
            told.fix
        );
    }

    /// What it says to write is an answer: asked again with it, the declaration is right, or a further name is told.
    #[test]
    fn an_answer_is_taken_for_the_name_that_it_gives() {
        let paths = ["src/v2/a.ts", "src/v3/a.ts", "src/api/v2/b.ts"];
        let told = |text: &str, not: &[&str]| {
            let near = missing(text, not)
                .unanswered(text, &paths.into_iter())
                .unwrap();
            near.map(|near| near.written)
        };
        assert_eq!(told("src/v1/**", &[]).as_deref(), Some("src/v2"));
        assert_eq!(told("src/v1/**", &["src/v2"]).as_deref(), Some("src/v3"));
        assert_eq!(told("src/v1/**", &["src/v3", "src/v2"]), None);
        assert_eq!(
            told("src/v1/**", &["src/v2/**", "v3"]).as_deref(),
            Some("src/v2")
        );
        // One answer for a name, wherever a folder has it.
        assert_eq!(told("**/v1/**", &[]).as_deref(), Some("**/v2"));
        assert_eq!(told("**/v1/**", &["**/v2", "**/v3"]), None);
        assert_eq!(told("scr/v2/**", &[]).as_deref(), Some("src"));
        // Two letters are no slip of the hand.
        assert_eq!(told("src/web/**", &[]), None);
        assert_eq!(told("srrc2/**", &[]), None);
    }

    /// What to write is the whole glob, with the one name in it changed: with less of it the rule would find nothing.
    #[test]
    fn what_to_write_for_a_near_name_is_the_whole_glob() {
        let paths = ["src/infra/db.ts", "src/api/v2/a.ts", "@acme/kit"];
        let written = |glob: &str| {
            let near = missing(glob, &[]).unanswered(glob, &paths.into_iter());
            near.unwrap()
                .map(|near| (near.written, near.whole))
                .unwrap()
        };
        for (glob, name, whole) in [
            ("src/infar/**", "src/infra", "src/infra/**"),
            ("./src/infar/**", "src/infra", "src/infra/**"),
            ("**/v1/**/*.ts", "**/v2", "**/v2/**/*.ts"),
            ("src/api/v1/a.ts", "src/api/v2", "src/api/v2/a.ts"),
            // A folder's name alone reaches nothing in it, and a file's is the file's.
            ("src/infar", "src/infra", "src/infra/**"),
            ("src/infar/", "src/infra", "src/infra/**"),
            ("src/infra/bd.ts", "src/infra/db.ts", "src/infra/db.ts"),
            ("@acmes/**", "@acme", "@acme/**"),
        ] {
            assert_eq!(written(glob), (name.to_owned(), whole.to_owned()), "{glob}");
        }
    }

    /// A folder is there where the glob names it as it is written, and what to write reaches what is in it.
    #[test]
    fn a_glob_that_a_folder_meets_and_nothing_in_it_is_told_how_to_reach_that() {
        let paths = ["src/infra/db.ts", "src/app/a.ts"];
        let met = |glob: &str| folder_met(glob, paths.into_iter()).unwrap();
        for glob in [
            "src/infra",
            "**/infra",
            "src/inf*",
            "*/infra",
            "src/infra/",
            "./src/infra",
            "src/@(infra)",
        ] {
            assert_eq!(met(glob), Some("src/infra"), "{glob}");
        }
        for glob in [
            "src/infra/**",
            "src/infra/*.tsx",
            "src/old",
            "**/infra/x",
            "infra",
        ] {
            assert_eq!(met(glob), None, "{glob}");
        }
        let told = missing("src/inf*", &[]).expired_folder("src/infra", "src/inf*", &TYPESCRIPT);
        assert_eq!(
            told.message,
            ".expectMissing('src/inf*') has expired: the folder src/infra is there, and the glob matches it and nothing in it"
        );
        assert_eq!(
            told.fix,
            "Remove the declaration, and write 'src/inf*/**' in the rule to reach what is in it. If files alone are meant, write their ending in the glob."
        );
        for glob in ["**/infra", "**/infra/"] {
            let told = missing("db", &[]).expired_folder("app/infra", glob, &python());
            assert_eq!(
                told.fix,
                "Remove the declaration, and write \"**/infra/**\" in the rule to reach what is in it."
            );
        }
    }

    /// A file is there that the glob would meet from another folder than the one it is read from.
    #[test]
    fn a_glob_is_met_from_another_folder() {
        fn named<'p>(read_from: &[&'p str], repository: Option<&'p str>) -> Named<'p> {
            Named {
                read_from: read_from.to_vec(),
                repository,
            }
        }
        let files = || {
            [
                named(&["src/app.ts"], None),
                named(&["src/shop/legacy/db.ts"], None),
                // Of a project in `packages/a`, and a file that it imports from the package beside it.
                named(
                    &["src/old/legacy/a.ts"],
                    Some("packages/a/src/old/legacy/a.ts"),
                ),
                named(&[], Some("packages/b/src/new/c.ts")),
                named(&["lib/old/legacy/legacy/b.ts"], None),
            ]
        };
        let told = |glob: &str, not: &[&str]| {
            let not: Vec<String> = not.iter().map(|name| (*name).to_owned()).collect();
            elsewhere(glob, &not, files().into_iter()).unwrap()
        };
        let is = |place: &str, more: usize, written: &str, answer: &str| {
            Some(Elsewhere {
                place: place.to_owned(),
                more,
                written: written.to_owned(),
                answer: answer.to_owned(),
            })
        };
        let db = "src/shop/legacy/db.ts";
        for (glob, written) in [
            ("shop/legacy/**", "src/shop/legacy/**"),
            ("./shop/legacy/**", "src/shop/legacy/**"),
            ("shop/*/db.ts", "src/shop/*/db.ts"),
            ("db.ts", "src/shop/legacy/db.ts"),
            // The folder's name reaches nothing in it.
            ("shop/legacy", "src/shop/legacy/**"),
            ("shop/legacy/", "src/shop/legacy/**"),
            ("shop/leg*", "src/shop/leg*/**"),
        ] {
            assert_eq!(told(glob, &[]), is(db, 0, written, written), "{glob}");
        }
        // From the repository's folder, or from one between it and the project's: a glob reaches that behind `**/` alone.
        let a = "packages/a/src/old/legacy/a.ts";
        for (glob, place, written) in [
            ("packages/a/src/old/**", a, "**/packages/a/src/old/**"),
            ("a/src/old/legacy", a, "**/packages/a/src/old/legacy/**"),
            (
                "packages/b/**",
                "packages/b/src/new/c.ts",
                "**/packages/b/**",
            ),
            (
                "new/**",
                "packages/b/src/new/c.ts",
                "**/packages/b/src/new/**",
            ),
        ] {
            assert_eq!(told(glob, &[]), is(place, 0, written, written), "{glob}");
            assert_eq!(told(glob, &[written]), None, "{glob}");
        }
        // Several: the first is what may be meant, and one answer is for them all.
        let all = is(
            "lib/old/legacy/legacy/b.ts",
            2,
            "lib/old/legacy/**",
            "**/legacy/**",
        );
        assert_eq!(told("legacy/**", &[]), all);
        assert_eq!(told("legacy", &[]), all);
        // By the first folder of a path that has it twice, and by the name that the glob is read from.
        let a = is(
            "src/old/legacy/a.ts",
            0,
            "src/old/legacy/**",
            "src/old/legacy/**",
        );
        assert_eq!(told("legacy/**", &["lib/**", "src/shop/legacy"]), a);
        for not in [
            [
                "src/shop/legacy/**",
                "lib/old/legacy/legacy",
                "src/old/legacy/",
            ],
            ["./src/**", "lib/**", "x"],
            ["**/legacy/**", "x", "{"],
            // By the name from the repository's folder.
            ["packages/a/**", "src/shop/**", "lib/**"],
        ] {
            assert_eq!(told("legacy/**", &not), None, "{not:?}");
        }
        // What is near one is no answer to this.
        assert_eq!(
            told("shop/legacy/**", &["src/shop/legaci"]).unwrap().place,
            db
        );
        for none in [
            "gone/**",
            "src/legacy/**",
            "leg/**",
            "shop/legacy/*.tsx",
            "a/legacy/**",
        ] {
            assert_eq!(told(none, &[]), None, "{none}");
        }
    }

    #[test]
    fn what_a_declaration_hides_is_told_with_what_to_write_and_how_to_answer() {
        let one = Elsewhere {
            place: "src/legacy/db.ts".to_owned(),
            more: 0,
            written: "src/legacy/**".to_owned(),
            answer: "src/legacy/**".to_owned(),
        };
        let told = missing("old", &[]).elsewhere("legacy/**", &one, &TYPESCRIPT);
        assert_eq!(
            told.message,
            ".expectMissing('old') hides src/legacy/db.ts, which is there: a glob is read from the project's folder, and 'legacy/**' is written from another"
        );
        assert_eq!(
            told.fix,
            "If that is meant, write 'src/legacy/**' in the rule and remove the declaration. If 'legacy/**' is right as it is, say that it is something else: .expectMissing('old', { not: 'src/legacy/**' })."
        );
        for (more, folders) in [
            (1, ", with what is in 1 more folder:"),
            (2, ", with what is in 2 more folders:"),
        ] {
            let several = Elsewhere {
                more,
                answer: "**/legacy/**".to_owned(),
                ..one.clone()
            };
            let told = missing("legacy/**", &["x"]).elsewhere("legacy/**", &several, &python());
            assert!(told.message.contains(folders), "{}", told.message);
            assert_eq!(
                told.fix,
                "If one of them is meant, write \"src/legacy/**\" in the rule and remove the declaration. If \"legacy/**\" is right as it is, say that they are something else: .expect_missing(\"legacy/**\", not_=[\"x\", \"**/legacy/**\"])."
            );
        }
    }

    #[test]
    fn what_is_near_is_beside_the_first_name_that_nothing_meets() {
        let paths = [
            "packages/api/src/infra/db.ts",
            "packages/api/src/legacy.ts",
            "packages/web/src/a.ts",
            "tools/x/y.ts",
        ];
        let near = |glob: &str| -> Vec<(usize, String, String)> {
            let near = near(glob, &paths.into_iter()).unwrap();
            let read = near.into_iter();
            read.map(|near| (near.apart, near.written, near.place))
                .collect()
        };
        let one = |written: &str, place: &str| vec![(1, written.to_owned(), place.to_owned())];
        let infra = "packages/api/src/infra";
        assert_eq!(near("packages/api/src/infar/**").len(), 1);
        assert_eq!(near("packages/api/src/infr/**"), one(infra, infra));
        assert_eq!(
            near("packages/*/src/infraa/**"),
            one("packages/*/src/infra", infra)
        );
        assert_eq!(near("**/src/nfra/**"), one("**/src/infra", infra));
        assert_eq!(near("**/infrb/**"), one("**/infra", infra));
        assert_eq!(near("package/api/**"), one("packages", "packages"));
        assert_eq!(
            near("packages/api/src/legacy.tsx"),
            one("packages/api/src/legacy.ts", "packages/api/src/legacy.ts")
        );
        for none in [
            // Under another folder.
            "packages/web/src/infr/**",
            "infr/**",
            "packages/tool/**",
            // It is there.
            "packages/api/src/infra/**",
            // Its first dead name is a set, or one letter.
            "packages/api/src/{infr,x}/**",
            "packages/api/src/infr*/**",
            "packages/api/src/infr?x/**",
            "tools/z/**",
        ] {
            assert_eq!(near(none), [], "{none}");
        }
    }

    /// Each folder of this repository's engine, with each of its letters left out: the folder is what is near, before any other.
    #[test]
    fn a_letter_left_out_is_found_in_each_folder_of_this_repository() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let mut folders = vec![String::new()];
        let mut at = 0;
        while let Some(folder) = folders.get(at).cloned() {
            at += 1;
            for entry in std::fs::read_dir(format!("{root}/{folder}")).unwrap() {
                let entry = entry.unwrap();
                let name = entry.file_name().to_string_lossy().into_owned();
                let left_out = ["target", "node_modules", "eess-stock"].contains(&name.as_str());
                if entry.file_type().unwrap().is_dir() && !left_out && folders.len() < 60 {
                    let path = format!("{folder}/{name}");
                    folders.push(path.trim_start_matches('/').to_owned());
                }
            }
        }
        folders.remove(0);
        let mut slips = 0;
        for folder in &folders {
            let start = folder.rfind('/').map_or(0, |at| at + 1);
            let letters: Vec<(usize, char)> = folder[start..].char_indices().collect();
            for (at, letter) in &letters {
                let mut slip = folder.clone();
                slip.replace_range(start + at..start + at + letter.len_utf8(), "");
                if letters.len() < 3 || folders.contains(&slip) {
                    continue;
                }
                let near = near(&format!("{slip}/**"), &folders.iter().map(String::as_str));
                assert_eq!(near.unwrap()[0].written, *folder, "{slip}");
                slips += 1;
            }
        }
        assert!(slips > 200, "{slips}");
    }

    #[test]
    fn two_neighbours_that_changed_places_are_one_slip() {
        for (one, other, slip) in [
            ("infar", "infra", true),
            ("infa", "infra", true),
            ("infrb", "infra", true),
            ("infra", "infra", false),
            ("ifnar", "infra", false),
            ("arfni", "infra", false),
            ("ab", "ba", true),
            ("ab", "bac", false),
        ] {
            assert_eq!(one_slip(one, other), slip, "{one} {other}");
        }
    }

    #[test]
    fn a_distance_counts_the_letters_added_dropped_and_changed() {
        for (one, other, apart) in [
            ("infra", "infra", 0),
            ("infra", "infar", 2),
            ("infra", "infa", 1),
            ("infra", "infras", 1),
            ("v1", "v2", 1),
            ("", "ab", 2),
            ("ab", "", 2),
            ("søn", "son", 1),
            ("modles", "models", 2),
            ("conect", "save", 5),
        ] {
            assert_eq!(distance(one, other), apart, "{one} {other}");
        }
    }
}
