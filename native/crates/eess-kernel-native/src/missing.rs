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
