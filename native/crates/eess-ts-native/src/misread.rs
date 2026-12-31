//! A glob written with a path's real name, where the glob language reads part of that name as
//! syntax (eess bug 1118): `src/app/(staff)/**` asks for `src/app/staff/…`, and the folder
//! `src/app/(staff)` is the one that is there.
//!
//! It is told by a property and by no list of characters: the glob, with a level of it read as
//! the text it is, names a path that exists, and the glob as written does not match that path. A
//! glob whose literal reading names nothing that exists is left alone, so a rule of absence over a
//! folder that is gone still passes (ADR-018 clause 3). Of a negated glob (`!src/app/(staff)/**`)
//! it is asked of the pattern behind its `!`: what the glob means to leave out, and does not.
//!
//! An import has names of its own beside its file's path, the specifier among them, and it is there
//! as a file is: a glob that names one of them when read as text, and matches none of them as
//! written, passed over the import it is written for. `@/app/(staff)/**` is seen so (eess bug 1131),
//! and no alias has to be known.
use std::collections::{HashMap, HashSet};

use eess_kernel::glob::{Glob, negation};
use eess_kernel::violation::UNSUPPRESSABLE;

/// One level of a glob, between two `/`.
enum Level {
    /// `**`: any number of levels.
    Globstar,
    Part {
        /// The name the level is read as when it is read as text ([`unescaped`]).
        text: String,
        /// The level as a glob of one name; `None` where it compiles to none.
        glob: Option<Glob>,
        /// Whether a path's level may be this text where the glob does not match it: the level
        /// does not match its own text.
        literal: bool,
    },
}

/// Whether the level `glob` (compiled from `<level>/**`) matches the name `name`. The level is
/// asked with a name below it: a text equal to the glob as written always matches, which is
/// picomatch's `test` and not the pattern's answer.
fn level_matches(glob: Option<&Glob>, name: &str) -> bool {
    glob.is_some_and(|glob| glob.is_match(&format!("{name}/-")))
}

/// The name a level is written for: without the `\` before an escaped character, and with a class
/// of one character that a glob reads as syntax (`[(]`) as that character. Both are ways to escape
/// one ([`Reading::escaped`]); a class of a letter is none: `(.)[q]` is a route of one parameter.
fn unescaped(level: &str) -> String {
    let mut text = String::new();
    let mut rest = level;
    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        let mut next = after.chars();
        let (kept, left) = match (c, next.next(), next.next()) {
            ('\\', Some(one), _) => (one, &after[one.len_utf8()..]),
            ('[', Some(one), Some(']')) if !is_plain(one) => (one, &after[one.len_utf8() + 1..]),
            _ => (c, after),
        };
        text.push(kept);
        rest = left;
    }
    text
}

/// A glob as its levels, or `None` where no level of it can be misread: every level matches its
/// own text.
pub struct Reading {
    /// The `!`s the glob starts with, as written: what is read is the pattern behind them.
    negation: String,
    pattern: String,
    /// The `./`s the pattern starts with, which an import's glob is read without.
    here: String,
    levels: Vec<Level>,
    written: Vec<String>,
}

/// Where a path was matched by reading a level as its text: the level of the glob, and of the path.
type Read = Vec<(usize, usize)>;

impl Reading {
    pub fn of(glob: &str) -> Option<Reading> {
        // Answered with no level compiled, as most globs of a rule are: a level of plain characters
        // and stars matches its own text, for a star matches a star.
        if glob.chars().all(|c| is_plain(c) || matches!(c, '/' | '*')) {
            return None;
        }
        let (pattern, _) = negation(glob);
        let named = pattern.trim_start_matches("./");
        let written: Vec<String> = named.split('/').map(str::to_string).collect();
        let levels: Vec<Level> = written
            .iter()
            .map(|level| {
                if level == "**" {
                    return Level::Globstar;
                }
                let glob = Glob::new(&format!("{level}/**"), true).ok();
                let text = unescaped(level);
                Level::Part {
                    literal: !text.is_empty() && !level_matches(glob.as_ref(), &text),
                    text,
                    glob,
                }
            })
            .collect();
        levels
            .iter()
            .any(|level| matches!(level, Level::Part { literal: true, .. }))
            .then(|| Reading {
                negation: glob[..glob.len() - pattern.len()].to_string(),
                pattern: pattern.to_string(),
                here: pattern[..pattern.len() - named.len()].to_string(),
                levels,
                written,
            })
    }

    /// Whether the glob starts with `./`.
    pub fn starts_here(&self) -> bool {
        !self.here.is_empty()
    }

    /// The place under `root` that the glob names when it is read as text: its levels, each as its
    /// text, down to the last that `is_there`. `None` where that is short of every level that can be
    /// misread: a level before it is a wildcard, or is not there. An absolute glob has its own root.
    pub fn place(&self, root: &str, is_there: impl Fn(&str) -> bool) -> Option<String> {
        let absolute = self.pattern.starts_with('/');
        let mut place = if absolute { "" } else { root }.to_string();
        let mut misread = false;
        for level in &self.levels {
            let Level::Part { text, literal, .. } = level else {
                break;
            };
            if text.is_empty() {
                continue;
            }
            let next = format!("{}/{text}", place.trim_end_matches('/'));
            if !is_there(&next) {
                break;
            }
            place = next;
            misread |= literal;
        }
        misread.then_some(place)
    }

    /// Whether `path` could be one this reading names: it holds a level that is the text of a
    /// level the glob may be misread at. A cheap answer before [`Reading::read`].
    pub fn may_name(&self, path: &str) -> bool {
        self.levels.iter().any(|level| match level {
            Level::Part {
                text,
                literal: true,
                ..
            } => path.contains(text.as_str()),
            _ => false,
        })
    }

    /// The levels at which `name` (a path by one of its names) is matched only by reading the
    /// glob's level as its text, every other level matched as the glob it is: `None` where the
    /// name is not matched so, or is matched with no level read as text.
    pub fn read(&self, name: &str) -> Option<Read> {
        let parts: Vec<&str> = name.split('/').collect();
        let mut read = Read::new();
        let mut failed = HashSet::new();
        self.align(0, &parts, 0, &mut read, &mut failed)
            .then_some(read)
    }

    fn align(
        &self,
        at: usize,
        parts: &[&str],
        part: usize,
        read: &mut Read,
        failed: &mut HashSet<(usize, usize, bool)>,
    ) -> bool {
        let Some(level) = self.levels.get(at) else {
            return part == parts.len() && !read.is_empty();
        };
        let key = (at, part, read.is_empty());
        if failed.contains(&key) {
            return false;
        }
        let found = match level {
            Level::Globstar => {
                (part..=parts.len()).any(|next| self.align(at + 1, parts, next, read, failed))
            }
            Level::Part {
                text,
                glob,
                literal,
            } => parts.get(part).is_some_and(|name| {
                let as_glob = level_matches(glob.as_ref(), name);
                if as_glob && self.align(at + 1, parts, part + 1, read, failed) {
                    return true;
                }
                if *literal && !as_glob && name == text {
                    read.push((at, part));
                    if self.align(at + 1, parts, part + 1, read, failed) {
                        return true;
                    }
                    read.pop();
                }
                false
            }),
        };
        if !found {
            failed.insert(key);
        }
        found
    }

    /// The pattern with each level of `read` written so that it is read as its text, in the two
    /// ways a glob has: a `\` before each character, and each character in a class of its own.
    pub fn escaped(&self, read: &Read) -> [String; 2] {
        let with = |escape: fn(char) -> String| {
            let levels: Vec<String> = self
                .levels
                .iter()
                .zip(&self.written)
                .enumerate()
                .map(|(at, (level, written))| match level {
                    Level::Part { text, .. } if read.iter().any(|(level, _)| *level == at) => {
                        each_escaped(text, escape)
                    }
                    _ => written.clone(),
                })
                .collect();
            format!("{}{}", self.here, levels.join("/"))
        };
        [with(behind_a_backslash), with(|c| format!("[{c}]"))]
    }

    /// The level of the glob that was read as text last, as written.
    pub fn level(&self, read: &Read) -> &str {
        read.last()
            .and_then(|(at, _)| self.written.get(*at))
            .map_or("", String::as_str)
    }
}

fn behind_a_backslash(c: char) -> String {
    format!("\\{c}")
}

fn each_escaped(text: &str, escape: fn(char) -> String) -> String {
    text.chars()
        .map(|c| {
            if is_plain(c) {
                c.to_string()
            } else {
                escape(c)
            }
        })
        .collect()
}

/// The path `path`, read from a project or the disk, as a glob of it: what a preset writes before
/// `/**` where it makes a glob of a folder it found (eess bug 1143). A level is escaped where it is
/// misread as written, which is where it does not match its own text: `(staff)`. One that does is
/// left as it is, `@scope` and `[slug]` among them (picomatch reads such a class as its text too):
/// its rule worked, and a rule's words are part of what a baseline knows its findings by.
pub fn as_glob(path: &str) -> String {
    path.split('/')
        .map(|level| {
            let as_written = Glob::new(&format!("{level}/**"), true).ok();
            if level.is_empty() || level_matches(as_written.as_ref(), level) {
                level.to_string()
            } else {
                each_escaped(level, behind_a_backslash)
            }
        })
        .collect::<Vec<String>>()
        .join("/")
}

/// A character no glob reads as syntax. What is not one is escaped when the remedy is written;
/// which remedy is offered is decided by matching it, not by this.
fn is_plain(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' ') || !c.is_ascii()
}

/// The path `name` down to the level read as text last: the folder (or file) that is there.
pub fn there(name: &str, read: &Read) -> String {
    let last = read.last().map_or(0, |(_, part)| *part);
    name.split('/')
        .take(last + 1)
        .collect::<Vec<&str>>()
        .join("/")
}

/// Where what a glob misreads was seen.
pub enum Seen {
    /// Among all the paths of a project, or of the disk.
    Path,
    /// At the one place the glob names when read as text.
    Place,
    /// In a module, as the import at `<file>:<line>`.
    Import(String),
}

/// What is said of a glob that misreads a name.
pub struct Misread {
    pub glob: String,
    /// The level of the glob that is read as syntax, as written.
    pub level: String,
    /// The first name that was missed, whole: a path's, from its project's root where it is under
    /// it, or an import's.
    pub name: String,
    /// That name down to the level read as text: the folder of that name.
    pub there: String,
    /// How many paths, or imports, the glob names when read as text, and misses as written.
    pub missed: usize,
    /// The glob written so that it names them, matched against the first of them.
    pub write: String,
    /// The other way to write it, where that one matched too.
    pub or: Option<String>,
    pub seen: Seen,
}

impl Misread {
    /// The finding of a rule that holds the glob, and what to do. `glob` is where the rule holds it
    /// (`The glob of slice "staff"`); `meant` how the pattern is written there, where that is what
    /// the author means.
    pub fn finding(&self, glob: &str, meant: &str) -> (String, String) {
        let remedy = format!("{} {meant}", self.remedy());
        let (does, cause) = (self.does(), self.cause());
        (
            format!("{glob} {does}: {cause}. {remedy} {UNSUPPRESSABLE}"),
            remedy,
        )
    }

    /// What the glob does, as that finding opens.
    fn does(&self) -> &'static str {
        match self.seen {
            Seen::Path | Seen::Place => "misses the path it is written like",
            Seen::Import(_) => "passes over the import it is written for",
        }
    }

    /// The cause, as a clause with no stop: what was written, how it is read, what is there.
    pub fn cause(&self) -> String {
        let of_that_name = |one: &str| {
            let (s, are) = if self.missed == 1 {
                ("", "is")
            } else {
                ("s", "are")
            };
            format!("({} {one}{s} of that name {are} missed)", self.missed)
        };
        let (named, seen) = match &self.seen {
            Seen::Path => (
                &self.there,
                format!("which exists {}", of_that_name("path")),
            ),
            Seen::Place => (&self.there, "which exists".to_string()),
            Seen::Import(at) => (
                &self.name,
                format!("which {at} imports {}", of_that_name("import")),
            ),
        };
        format!(
            "{} is read as pattern syntax and not as the characters of a name, so {} does not name {}, {seen}",
            quoted(&self.level),
            quoted(&self.glob),
            quoted(named),
        )
    }

    /// What to write instead, as a sentence.
    pub fn remedy(&self) -> String {
        let (or, each) = match &self.or {
            Some(or) => (format!(" or {}", quoted(or)), "each "),
            None => (String::new(), ""),
        };
        format!(
            "To name {}, write {}{or} ({each}as it is written in a rule file's string).",
            quoted(&self.there),
            quoted(&self.write),
        )
    }
}

/// How a pattern is written where several globs can be, for one that is also a folder's name.
pub const ONE_GLOB_EACH: &str = "If the pattern is what you mean, write one glob for each path it stands for (\"src/a/**\" and \"src/b/**\" for \"src/(a|b)/**\").";

/// A text as a rule file's string holds it.
pub(crate) fn quoted(text: &str) -> String {
    serde_json::Value::String(text.to_string()).to_string()
}

/// What `glob` misreads among `things` (paths, or imports), each with the names it is read by (the
/// first is the one a finding names it by): those that `reading` names by reading a level as text,
/// that the pattern as written does not match by any name, and that it matches once that level is
/// escaped. The last is the literal reading as the engine makes it: a name no glob of this spelling
/// is read by (a project-relative one from the repository's root) names nothing here, and no way to
/// write the glob is offered that was not matched. `None` where there is none.
///
/// `matcher` compiles a pattern, with no `!` before it, as the engine reads it at the glob's site;
/// `seen` says where the first of them was seen.
pub fn among<'n, T: Copy, M: Fn(T) -> bool>(
    glob: &str,
    reading: &Reading,
    things: impl Iterator<Item = (T, Vec<&'n str>)>,
    matcher: impl Fn(&str) -> M,
    seen: impl Fn(T) -> Seen,
) -> Option<Misread> {
    let as_written = matcher(&reading.pattern);
    // Each way to write the glob, compiled once whatever the number of things it is asked of: where
    // no way names any of them, every one is asked.
    let mut compiled: HashMap<String, M> = HashMap::new();
    let mut found: Option<(Misread, String)> = None;
    for (thing, names) in things {
        if !names.iter().any(|name| reading.may_name(name)) || as_written(thing) {
            continue;
        }
        if let Some((misread, way)) = &mut found {
            let named = compiled.get(way).is_some_and(|matches| matches(thing));
            misread.missed += usize::from(named);
            continue;
        }
        found = names.iter().find_map(|name| {
            let read = reading.read(name)?;
            let mut ways = reading.escaped(&read).into_iter().filter(|way| {
                let matches = compiled.entry(way.clone()).or_insert_with(|| matcher(way));
                matches(thing)
            });
            let way = ways.next()?;
            let written = |way: &str| format!("{}{way}", reading.negation);
            Some((
                Misread {
                    glob: glob.to_string(),
                    level: reading.level(&read).to_string(),
                    name: name.to_string(),
                    there: there(name, &read),
                    missed: 1,
                    write: written(&way),
                    or: ways.next().map(|way| written(&way)),
                    seen: seen(thing),
                },
                way,
            ))
        });
    }
    found.map(|(misread, _)| misread)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(glob: &str, name: &str) -> Option<Read> {
        Reading::of(glob).and_then(|reading| reading.read(name))
    }

    /// What `glob` misreads among `paths`, matched as the engine's glob is, but for the ways to
    /// write it that hold `refused`.
    fn misread(glob: &str, paths: &[&str], refused: &str) -> Option<Misread> {
        let listed = paths.iter().map(|path| (*path, vec![*path]));
        let matcher = |glob: &str| {
            let refused = glob.contains(refused);
            let glob = Glob::new(glob, true);
            move |path: &str| !refused && glob.as_ref().is_ok_and(|glob| glob.is_match(path))
        };
        among(glob, &Reading::of(glob)?, listed, matcher, |_| Seen::Path)
    }

    #[test]
    fn a_leading_dot_segment_and_a_class_of_one_letter_are_read_as_an_import_s_glob_is() {
        for (glob, path, way) in [
            (
                "./src/(staff)/**",
                "src/(staff)/a.ts",
                "./src/\\(staff\\)/**",
            ),
            (
                "!./src/(staff)/**",
                "src/(staff)/a.ts",
                "!./src/\\(staff\\)/**",
            ),
            ("src/(.)[q]/**", "src/(.)[q]/a.ts", "src/\\(.\\)\\[q\\]/**"),
        ] {
            let found = misread(glob, &[path], NONE_REFUSED);
            assert_eq!(found.map(|m| m.write).as_deref(), Some(way), "{glob}");
        }
        assert!(Reading::of("./src/(staff)/**").is_some_and(|r| r.starts_here()));
        assert!(Reading::of("src/(staff)/**").is_some_and(|r| !r.starts_here()));
        // A class of a character that is syntax is still an escape of it.
        assert!(Reading::of("src/[(].[)][q]/**").is_none());
    }

    /// No way to write a glob holds this.
    const NONE_REFUSED: &str = "no such text";

    #[test]
    fn a_level_that_matches_its_own_text_is_never_misread() {
        for glob in [
            "src/app/**",
            "src/app/[slug]/**",
            "src/app/@slot/**",
            "**/*.ts",
            "knex",
        ] {
            assert!(Reading::of(glob).is_none(), "{glob}");
        }
    }

    #[test]
    fn a_glob_that_escapes_a_name_is_never_misread() {
        for glob in [
            "src/app/\\(staff\\)/**",
            "src/app/[(]staff[)]/**",
            // Its text is `(staff)`, and it matches that: an unmatched `)` is itself.
            "src/app/\\(staff)/**",
            "",
            "!",
        ] {
            assert!(Reading::of(glob).is_none(), "{glob}");
        }
    }

    #[test]
    fn a_name_escaped_in_part_is_read_without_its_escapes() {
        for (glob, name) in [
            ("src/app/(staff\\)/**", "src/app/(staff)/page.ts"),
            ("src/app/\\[[...opt]]/**", "src/app/[[...opt]]/page.ts"),
            (
                "src/app/\\(shop\\)/(.)photo/**",
                "src/app/(shop)/(.)photo/a.ts",
            ),
        ] {
            assert!(read(glob, name).is_some(), "{glob}");
        }
        let written = Reading::of("src/app/(staff\\)/**").map(|r| r.escaped(&vec![(2, 2)]));
        assert_eq!(
            written.as_ref().map(|ways| ways[0].as_str()),
            Some("src/app/\\(staff\\)/**")
        );
        assert_eq!(unescaped("[(]é\\)[ab]\\"), "(é)[ab]\\");
    }

    #[test]
    fn a_level_no_regex_can_be_made_of_is_read_as_its_text() {
        // A range out of order: picomatch answers no path for it.
        assert!(read("src/app/[z-a]/**", "src/app/[z-a]/page.ts").is_some());
    }

    #[test]
    fn a_negated_glob_is_read_by_the_pattern_it_leaves_out() {
        assert_eq!(
            read("!src/app/(staff)/**", "src/app/(staff)/page.ts"),
            Some(vec![(2, 2)])
        );
        assert!(Reading::of("!src/app/staff/**").is_none());
        let paths = ["src/app/(staff)/page.ts"];
        let found = misread("!src/app/(staff)/**", &paths, NONE_REFUSED);
        assert_eq!(
            found.as_ref().map(|m| (m.write.as_str(), m.or.as_deref())),
            Some(("!src/app/\\(staff\\)/**", Some("!src/app/[(]staff[)]/**")))
        );
    }

    #[test]
    fn a_level_read_as_its_text_names_the_folder_of_that_name() {
        assert_eq!(
            read("src/app/(staff)/**", "src/app/(staff)/rota/page.ts"),
            Some(vec![(2, 2)])
        );
        assert_eq!(
            read("**/(staff)/**", "/repo/src/app/(staff)/layout.ts"),
            Some(vec![(1, 4)])
        );
        for (glob, name) in [
            ("src/app/[...rest]/**", "src/app/[...rest]/thing.ts"),
            ("src/app/[[...opt]]/**", "src/app/[[...opt]]/thing.ts"),
            ("src/app/{a,b}/**", "src/app/{a,b}/thing.ts"),
            ("src/app/(.)photo/**", "src/app/(.)photo/thing.ts"),
        ] {
            assert!(read(glob, name).is_some(), "{glob}");
        }
    }

    #[test]
    fn a_path_the_glob_matches_as_a_glob_is_not_read_as_text() {
        // `(staff)` as a group is `staff`: matched with no level read as text.
        assert_eq!(read("src/app/(staff)/**", "src/app/staff/page.ts"), None);
        // Another folder, and a level short.
        assert_eq!(read("src/app/(staff)/**", "src/app/(shop)/page.ts"), None);
        assert_eq!(read("src/app/(staff)/*/x.ts", "src/app/(staff)/x.ts"), None);
    }

    #[test]
    fn the_other_levels_are_still_globs() {
        assert!(read("src/*/(staff)/**/*.ts", "src/app/(staff)/a/b/page.ts").is_some());
        assert!(read("src/*/(staff)/**/*.ts", "src/app/(staff)/a/b/page.css").is_none());
        // Many globstars are answered without trying every split twice.
        let deep = "a/".repeat(40) + "(x)/f.ts";
        assert!(read("**/**/**/**/**/**/**/**/(x)/**/**/**/g.ts", &deep).is_none());
    }

    #[test]
    fn what_is_there_is_named_down_to_the_level_read_as_text() {
        let reading = Reading::of("src/app/(staff)/**");
        let reading = reading.as_ref();
        let read = reading.and_then(|r| r.read("src/app/(staff)/rota/page.ts"));
        let read = read.unwrap_or_default();
        assert_eq!(
            there("src/app/(staff)/rota/page.ts", &read),
            "src/app/(staff)"
        );
        assert_eq!(reading.map(|r| r.level(&read)), Some("(staff)"));
        assert_eq!(
            reading.map(|r| r.escaped(&read)),
            Some([
                "src/app/\\(staff\\)/**".to_string(),
                "src/app/[(]staff[)]/**".to_string()
            ])
        );
        assert!(reading.is_some_and(|r| r.may_name("/x/src/app/(staff)/a.ts")));
        assert!(!reading.is_some_and(|r| r.may_name("/x/src/app/staff/a.ts")));
    }

    #[test]
    fn only_a_remedy_that_matches_is_offered() {
        let paths = [
            "src/app/(staff)/layout.ts",
            "src/app/(staff)/rota/page.ts",
            "src/app/(shop)/page.ts",
        ];
        let among = |refused: &str| misread("src/app/(staff)/**", &paths, refused);
        let both = among(NONE_REFUSED);
        let both = both.as_ref();
        assert_eq!(both.map(|m| m.missed), Some(2));
        assert_eq!(both.map(|m| m.there.as_str()), Some("src/app/(staff)"));
        assert!(both.is_some_and(|m| {
            m.cause().contains("\"(staff)\" is read as pattern syntax")
                && m.cause().contains("(2 paths of that name are missed)")
        }));
        assert_eq!(
            both.map(Misread::remedy).as_deref(),
            Some(
                r#"To name "src/app/(staff)", write "src/app/\\(staff\\)/**" or "src/app/[(]staff[)]/**" (each as it is written in a rule file's string)."#
            )
        );
        let one = among("[");
        assert_eq!(
            one.as_ref().map(Misread::remedy).as_deref(),
            Some(
                r#"To name "src/app/(staff)", write "src/app/\\(staff\\)/**" (as it is written in a rule file's string)."#
            )
        );
        // Where no way to write the name is matched, the engine reads no such name by this glob.
        assert!(among("staff").is_none());
    }

    #[test]
    fn a_path_the_glob_matches_as_written_is_not_missed() {
        let paths = ["a/(a|b)/one.ts", "(a|b)/two.ts"];
        let found = misread("**/(a|b)/**", &paths, NONE_REFUSED);
        // `a/…` is matched by the group: one path is missed, not two.
        assert_eq!(found.map(|m| m.cause().contains("1 path of")), Some(true));
    }

    /// Where no way to write a glob names any of the things it is asked of, as of one written from
    /// the repository's root, each way was compiled again for each of them.
    #[test]
    fn each_way_to_write_a_glob_is_compiled_once() {
        let glob = "apps/web/src/(staff)/**";
        let paths: Vec<String> = (0..50)
            .map(|i| format!("apps/web/src/(staff)/page{i}.ts"))
            .collect();
        let compiled = std::cell::Cell::new(0);
        let found = Reading::of(glob).and_then(|reading| {
            let listed = paths
                .iter()
                .map(|path| (path.as_str(), vec![path.as_str()]));
            let matcher = |_: &str| {
                compiled.set(compiled.get() + 1);
                |_: &str| false
            };
            among(glob, &reading, listed, matcher, |_| Seen::Path)
        });
        assert!(found.is_none());
        // The pattern as written, and the two ways to write it.
        assert_eq!(compiled.get(), 3);
    }

    #[test]
    fn a_path_from_the_disk_is_written_as_a_glob_that_names_it() {
        for (path, glob) in [
            ("/w/src/(staff)", "/w/src/\\(staff\\)"),
            ("/w/src/[[...opt]]", "/w/src/\\[\\[...opt\\]\\]"),
            ("/w/src/{a,b}", "/w/src/\\{a\\,b\\}"),
            ("/w/a|b/@(x)", "/w/a\\|b/\\@\\(x\\)"),
            ("/w/loc (copy)/\"q\"", "/w/loc \\(copy\\)/\\\"q\\\""),
            // Read as themselves already, and left as they are, letter for letter.
            ("/w/src/[slug]/[id]", "/w/src/[slug]/[id]"),
            ("/w/loc [ab]/src", "/w/loc [ab]/src"),
            ("/w/@scope/+page", "/w/@scope/+page"),
            ("/w/!bang/a,b/$x/~y", "/w/!bang/a,b/$x/~y"),
            ("/w/plain-name_1.x/é ø/.dot", "/w/plain-name_1.x/é ø/.dot"),
        ] {
            assert_eq!(as_glob(path), glob);
            let matches = |name: &str| {
                Glob::new(&format!("{glob}/**"), false).is_ok_and(|glob| glob.is_match(name))
            };
            assert!(matches(&format!("{path}/file.ts")), "{path}");
            for other in ["/w/src/staff/f.ts", "/w/src/a/f.ts", "/w/loc copy/q/f.ts"] {
                assert!(!matches(other), "{glob} matches {other}");
            }
        }
    }

    #[test]
    fn what_was_missed_is_said_as_what_it_is() {
        let paths = ["@/app/(staff)/rota"];
        let Some(mut found) = misread("@/app/(staff)/**", &paths, NONE_REFUSED) else {
            panic!("a misread was expected");
        };
        found.seen = Seen::Place;
        assert_eq!(found.does(), "misses the path it is written like");
        assert!(
            found
                .cause()
                .ends_with(r#"does not name "@/app/(staff)", which exists"#)
        );
        found.seen = Seen::Import("src/home.ts:3".to_string());
        assert_eq!(found.does(), "passes over the import it is written for");
        assert!(found.cause().ends_with(
            r#"does not name "@/app/(staff)/rota", which src/home.ts:3 imports (1 import of that name is missed)"#
        ));
    }

    #[test]
    fn the_place_a_glob_names_is_looked_up_level_by_level() {
        let place = |glob: &str, there: &[&str]| {
            Reading::of(glob)?.place("/repo", |path| there.contains(&path))
        };
        let there = ["/repo/src", "/repo/src/(staff)", "/repo/src/(staff)/rota"];
        for (glob, found) in [
            ("src/(staff)/**", Some("/repo/src/(staff)")),
            ("src/(staff)/rota/**", Some("/repo/src/(staff)/rota")),
            ("src/(staff)/gone/**", Some("/repo/src/(staff)")),
            ("/repo/src/(staff)/**", None),
            // Short of the level that is misread: a wildcard before it, or a folder not there.
            ("**/(staff)/**", None),
            ("src/*/(staff)/**", None),
            ("src/(gone)/**", None),
        ] {
            assert_eq!(place(glob, &there).as_deref(), found, "{glob}");
        }
        let there = ["/repo", "/repo/src", "/repo/src/(staff)"];
        assert_eq!(
            place("/repo/src/(staff)/**", &there).as_deref(),
            Some("/repo/src/(staff)")
        );
    }
}
