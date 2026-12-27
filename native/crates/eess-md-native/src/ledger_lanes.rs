//! `scripts/lib/ledger-lanes.mjs` of the repository being checked, read at run time as data.
//!
//! The module is data: comments, `import { NAME } from './x.mjs'`, and `export const NAME = <literal>`
//! statements whose values are arrays, objects, strings, numbers, booleans, `null`, or a name bound
//! by an earlier statement or an import. An imported name is read from its module's own
//! `export const NAME = <literal>` line, which must be a literal with no names in it. Anything else
//! (a call, a spread, a template, a function, a statement of any other kind, a lane field this gate
//! does not implement) is refused with the reason: there is no compiled-in copy to fall back to.
use std::collections::HashMap;
use std::path::Path;

use serde_json::{Map, Value};

use crate::ledger::Lane;

pub const MODULE: &str = "scripts/lib/ledger-lanes.mjs";

/// One entry of `UNLANED`: a glob ending `/**` is a folder selection, any other a file selection.
pub struct Unlaned {
    pub name: String,
    pub glob: String,
}

pub struct LedgerLanes {
    pub lanes: Vec<Lane>,
    pub unlaned: Vec<Unlaned>,
}

struct P<'a> {
    s: &'a str,
    i: usize,
}

impl<'a> P<'a> {
    fn line(&self) -> usize {
        self.s[..self.i.min(self.s.len())].matches('\n').count() + 1
    }
    fn rest(&self) -> &'a str {
        &self.s[self.i..]
    }
    fn err<T>(&self, what: &str) -> Result<T, String> {
        let near: String = self
            .rest()
            .chars()
            .take(40)
            .collect::<String>()
            .replace('\n', "⏎");
        Err(format!("line {}: {what} (at `{near}`)", self.line()))
    }
    /// Whitespace and comments.
    fn ws(&mut self) -> Result<(), String> {
        loop {
            let r = self.rest();
            let t = r.trim_start();
            self.i += r.len() - t.len();
            if t.starts_with("//") {
                self.i += t.find('\n').unwrap_or(t.len());
            } else if let Some(rest) = t.strip_prefix("/*") {
                match rest.find("*/") {
                    Some(end) => self.i += end + 4,
                    None => return self.err("a comment that never ends"),
                }
            } else {
                return Ok(());
            }
        }
    }
    fn eat(&mut self, token: &str) -> bool {
        if self.rest().starts_with(token) {
            self.i += token.len();
            true
        } else {
            false
        }
    }
    fn expect(&mut self, token: &str) -> Result<(), String> {
        self.ws()?;
        if self.eat(token) {
            Ok(())
        } else {
            self.err(&format!("expected `{token}`"))
        }
    }
    fn ident(&mut self) -> Option<&'a str> {
        let r = self.rest();
        let mut end = 0;
        for (k, c) in r.char_indices() {
            let ok =
                c == '_' || c == '$' || c.is_ascii_alphabetic() || (k > 0 && c.is_ascii_digit());
            if !ok {
                break;
            }
            end = k + c.len_utf8();
        }
        if end == 0 {
            return None;
        }
        self.i += end;
        Some(&r[..end])
    }
    /// The next token is a whole word `word`.
    fn keyword(&mut self, word: &str) -> bool {
        let r = self.rest();
        if r.starts_with(word)
            && !r[word.len()..]
                .starts_with(|c: char| c == '_' || c == '$' || c.is_ascii_alphanumeric())
        {
            self.i += word.len();
            true
        } else {
            false
        }
    }
    fn string(&mut self) -> Result<String, String> {
        let quote = self.rest().chars().next().unwrap_or(' ');
        if quote != '\'' && quote != '"' {
            return self.err("expected a string");
        }
        self.i += 1;
        let mut out = String::new();
        loop {
            let Some(c) = self.rest().chars().next() else {
                return self.err("a string that never ends");
            };
            self.i += c.len_utf8();
            match c {
                c if c == quote => return Ok(out),
                '\n' => return self.err("a line break in a string"),
                '\\' => {
                    let Some(e) = self.rest().chars().next() else {
                        return self.err("a string that never ends");
                    };
                    self.i += e.len_utf8();
                    match e {
                        'n' => out.push('\n'),
                        't' => out.push('\t'),
                        'r' => out.push('\r'),
                        '0' => out.push('\0'),
                        '\\' | '\'' | '"' | '/' => out.push(e),
                        'u' if !self.rest().starts_with('{') => {
                            // Four hex digits; `get` refuses a cut inside a character (`'\u00€'`).
                            let Some(n) = self
                                .rest()
                                .get(..4)
                                .filter(|hex| hex.bytes().all(|b| b.is_ascii_hexdigit()))
                                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                            else {
                                return self.err("an escape this reader does not read");
                            };
                            let Some(ch) = char::from_u32(n) else {
                                return self
                                    .err("an escape this reader does not read (a surrogate)");
                            };
                            out.push(ch);
                            self.i += 4;
                        }
                        _ => return self.err("an escape this reader does not read"),
                    }
                }
                c => out.push(c),
            }
        }
    }
    fn number(&mut self) -> Result<Value, String> {
        let r = self.rest();
        let end = r
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
            .unwrap_or(r.len());
        let text = &r[..end];
        self.i += end;
        match text.parse::<i64>() {
            Ok(n) => Ok(Value::from(n)),
            Err(_) => match text.parse::<f64>() {
                Ok(f) if f.is_finite() => Ok(Value::from(f)),
                _ => self.err("a number this reader does not read"),
            },
        }
    }
    /// One literal value; `env` holds the names bound so far.
    fn value(&mut self, env: &HashMap<String, Value>) -> Result<Value, String> {
        self.ws()?;
        let Some(c) = self.rest().chars().next() else {
            return self.err("expected a value");
        };
        match c {
            '[' => {
                self.i += 1;
                let mut items = Vec::new();
                loop {
                    self.ws()?;
                    if self.eat("]") {
                        return Ok(Value::Array(items));
                    }
                    if self.rest().starts_with("...") {
                        return self.err("a spread, which is not data");
                    }
                    items.push(self.value(env)?);
                    self.ws()?;
                    if self.eat(",") {
                        continue;
                    }
                    self.ws()?;
                    if self.eat("]") {
                        return Ok(Value::Array(items));
                    }
                    return self.err("expected `,` or `]`");
                }
            }
            '{' => {
                self.i += 1;
                let mut map = Map::new();
                loop {
                    self.ws()?;
                    if self.eat("}") {
                        return Ok(Value::Object(map));
                    }
                    let key = match self.rest().chars().next() {
                        Some('\'' | '"') => self.string()?,
                        _ => match self.ident() {
                            Some(k) => k.to_string(),
                            None => return self.err("a key this reader does not read"),
                        },
                    };
                    self.ws()?;
                    if !self.eat(":") {
                        return self.err("expected `:` (a shorthand or method is not data)");
                    }
                    let v = self.value(env)?;
                    if map.insert(key.clone(), v).is_some() {
                        return self.err(&format!("the key `{key}` written twice"));
                    }
                    self.ws()?;
                    if self.eat(",") {
                        continue;
                    }
                    self.ws()?;
                    if self.eat("}") {
                        return Ok(Value::Object(map));
                    }
                    return self.err("expected `,` or `}`");
                }
            }
            '\'' | '"' => Ok(Value::String(self.string()?)),
            '`' => self.err("a template literal, which this reader does not read"),
            c if c.is_ascii_digit() || c == '-' => self.number(),
            _ => {
                let at = self.i;
                let Some(name) = self.ident() else {
                    return self.err("expected a value");
                };
                let v = match name {
                    "true" => Value::Bool(true),
                    "false" => Value::Bool(false),
                    "null" => Value::Null,
                    _ => match env.get(name) {
                        Some(v) => v.clone(),
                        None => {
                            self.i = at;
                            return self
                                .err(&format!("`{name}` is not a name this module binds to data"));
                        }
                    },
                };
                // A name followed by a member, a call or an operator is an expression, not data.
                let after = self.rest().trim_start_matches([' ', '\t']);
                if after.starts_with(['.', '(', '[', '?', '+', '-', '*', '/', '|', '&'])
                    && !after.starts_with("//")
                    && !after.starts_with("/*")
                {
                    return self.err("an expression, not data");
                }
                Ok(v)
            }
        }
    }
    /// After a statement's value: `;`, the end of the line, a comment or the end of the text.
    fn end_of_statement(&mut self) -> Result<(), String> {
        let r = self.rest().trim_start_matches([' ', '\t']);
        if r.is_empty()
            || r.starts_with(['\n', '\r', ';'])
            || r.starts_with("//")
            || r.starts_with("/*")
        {
            self.i = self.s.len() - r.len();
            self.eat(";");
            Ok(())
        } else {
            self.err("more after the value (an expression, not data)")
        }
    }
}

/// `export const NAME = <literal>` from another module: the literal, with no names in it (also
/// `LEFT_OUT` and `LEFT_OUT_REASON` of `scripts/lib/record-mention.mjs`, `mention::LeftOut`).
pub(crate) fn imported(module: &Path, rel: &str, name: &str) -> Result<Value, String> {
    let text = std::fs::read_to_string(module).map_err(|e| format!("{rel}: {e}"))?;
    let pattern = regex::Regex::new(&format!(
        r"(?m)^export\s+const\s+{}\s*=",
        regex::escape(name)
    ))
    .map_err(|e| format!("{rel}: {e}"))?;
    let found: Vec<_> = pattern.find_iter(&text).collect();
    let [only] = found.as_slice() else {
        return Err(format!(
            "{rel}: {} lines `export const {name} =` (one is read)",
            found.len()
        ));
    };
    let mut p = P {
        s: &text,
        i: only.end(),
    };
    let v = p
        .value(&HashMap::new())
        .map_err(|e| format!("{rel}, `{name}`: {e}"))?;
    p.end_of_statement()
        .map_err(|e| format!("{rel}, `{name}`: {e}"))?;
    Ok(v)
}

/// The module's exported names, as data.
fn read_module(root: &Path) -> Result<HashMap<String, Value>, String> {
    let file = root.join(MODULE);
    let text = std::fs::read_to_string(&file).map_err(|e| format!("cannot read it: {e}"))?;
    let dir = file
        .parent()
        .ok_or_else(|| format!("{}: a path with no folder", file.display()))?
        .to_path_buf();
    let mut p = P { s: &text, i: 0 };
    let mut env: HashMap<String, Value> = HashMap::new();
    let mut exports: HashMap<String, Value> = HashMap::new();
    loop {
        p.ws()?;
        if p.rest().is_empty() {
            return Ok(exports);
        }
        if p.keyword("import") {
            p.expect("{")?;
            let mut names: Vec<(String, String)> = Vec::new();
            loop {
                p.ws()?;
                if p.eat("}") {
                    break;
                }
                let Some(name) = p.ident() else {
                    return p.err("an import this reader does not read");
                };
                p.ws()?;
                let local = if p.keyword("as") {
                    p.ws()?;
                    match p.ident() {
                        Some(l) => l,
                        None => return p.err("an import this reader does not read"),
                    }
                } else {
                    name
                };
                names.push((name.to_string(), local.to_string()));
                p.ws()?;
                if !p.eat(",") {
                    p.expect("}")?;
                    break;
                }
            }
            p.ws()?;
            if !p.keyword("from") {
                return p.err("expected `from`");
            }
            p.ws()?;
            let from = p.string()?;
            p.end_of_statement()?;
            if !from.starts_with("./") && !from.starts_with("../") {
                return p.err(&format!(
                    "an import of `{from}`, not a module of the repository's own"
                ));
            }
            let path = dir.join(&from);
            let rel = format!("scripts/lib/{from}");
            for (name, local) in names {
                if env.contains_key(&local) {
                    return p.err(&format!("`{local}` bound twice"));
                }
                env.insert(local, imported(&path, &rel, &name)?);
            }
            continue;
        }
        let exported = p.keyword("export");
        p.ws()?;
        if !p.keyword("const") {
            return p.err(
                "a statement that is not `import { … } from` or `export const NAME = <data>`",
            );
        }
        p.ws()?;
        let Some(name) = p.ident() else {
            return p.err("expected a name");
        };
        p.expect("=")?;
        let v = p.value(&env)?;
        p.end_of_statement()?;
        if env.insert(name.to_string(), v.clone()).is_some() {
            return p.err(&format!("`{name}` bound twice"));
        }
        if exported {
            exports.insert(name.to_string(), v);
        }
    }
}

fn strings(v: &Value, what: &str) -> Result<Vec<String>, String> {
    let Value::Array(items) = v else {
        return Err(format!("{what} is not an array"));
    };
    items
        .iter()
        .map(|x| {
            x.as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{what} holds a value that is not a string"))
        })
        .collect()
}

fn lane(v: &Value, k: usize) -> Result<Lane, String> {
    let Value::Object(o) = v else {
        return Err(format!("LANES[{k}] is not an object"));
    };
    for key in o.keys() {
        if ![
            "name",
            "roots",
            "doneFolders",
            "boardFiles",
            "marks",
            "states",
            "terminalStates",
        ]
        .contains(&key.as_str())
        {
            return Err(format!(
                "LANES[{k}] declares `{key}`, which this gate does not implement"
            ));
        }
    }
    let need = |key: &str| {
        o.get(key)
            .ok_or_else(|| format!("LANES[{k}] has no `{key}` (its default is not read here)"))
    };
    let name = need("name")?
        .as_str()
        .ok_or_else(|| format!("LANES[{k}].name is not a string"))?
        .to_string();
    let roots = strings(need("roots")?, &format!("LANES[{k}].roots"))?;
    let [root] = roots.as_slice() else {
        return Err(format!(
            "LANES[{k}] (\"{name}\") has {} roots; this gate reads a lane of one root",
            roots.len()
        ));
    };
    let dir = match root.strip_suffix("/**") {
        Some(dir)
            if !dir.is_empty()
                && !dir.contains(['*', '?', '{', '}', '[', ']', '(', ')', '!', '+', '@'])
                && !dir.starts_with('/') =>
        {
            dir.to_string()
        }
        _ => {
            return Err(format!(
                "LANES[{k}] (\"{name}\") has the root `{root}`; this gate reads a root `<folder>/**`"
            ));
        }
    };
    let marks = match o.get("marks") {
        None => Vec::new(),
        Some(Value::Object(m)) => m
            .iter()
            .map(|(mark, to)| match to.as_str() {
                Some(t @ ("open" | "done")) => Ok((mark.clone(), t.to_string())),
                _ => Err(format!(
                    "LANES[{k}].marks[{mark:?}] is not \"open\" or \"done\""
                )),
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return Err(format!("LANES[{k}].marks is not an object")),
    };
    Ok(Lane {
        name,
        dir,
        done_folders: strings(need("doneFolders")?, &format!("LANES[{k}].doneFolders"))?,
        board_files: strings(need("boardFiles")?, &format!("LANES[{k}].boardFiles"))?,
        marks,
        states: strings(need("states")?, &format!("LANES[{k}].states"))?,
        terminal: strings(
            need("terminalStates")?,
            &format!("LANES[{k}].terminalStates"),
        )?,
        // check-ledger.mjs passes no label, closeInPlace or expectEmptyHeaders: the defaults.
        labels: crate::ledger::default_labels(),
        close_in_place: false,
        // The gate's own lanes: eess's, written in TypeScript.
        words: eess_kernel::words::TYPESCRIPT,
        expect_empty_headers: false,
    })
}

/// `LANES` and `UNLANED` of the repository at `root`, or why they cannot be read as data.
pub fn read(root: &Path) -> Result<LedgerLanes, String> {
    let exports = read_module(root)?;
    let Some(Value::Array(lanes)) = exports.get("LANES") else {
        return Err("it exports no array `LANES`".into());
    };
    let Some(Value::Array(unlaned)) = exports.get("UNLANED") else {
        return Err("it exports no array `UNLANED`".into());
    };
    let lanes = lanes
        .iter()
        .enumerate()
        .map(|(k, v)| lane(v, k))
        .collect::<Result<Vec<_>, _>>()?;
    let unlaned = unlaned
        .iter()
        .enumerate()
        .map(|(k, v)| {
            let Value::Object(o) = v else {
                return Err(format!("UNLANED[{k}] is not an object"));
            };
            if let Some(key) = o
                .keys()
                .find(|key| !["name", "glob"].contains(&key.as_str()))
            {
                return Err(format!(
                    "UNLANED[{k}] declares `{key}`, which this gate does not implement"
                ));
            }
            match (
                o.get("name").and_then(Value::as_str),
                o.get("glob").and_then(Value::as_str),
            ) {
                (Some(name), Some(glob)) => Ok(Unlaned {
                    name: name.to_string(),
                    glob: glob.to_string(),
                }),
                _ => Err(format!(
                    "UNLANED[{k}] needs a string `name` and a string `glob`"
                )),
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(LedgerLanes { lanes, unlaned })
}

#[cfg(test)]
mod tests {
    use super::P;

    fn string(source: &str) -> Result<String, String> {
        P { s: source, i: 0 }.string()
    }

    /// A `\u` escape is four hex digits: one cut short by a character of more than one byte
    /// (`'\u00€'`) is refused, not sliced inside the character (which panicked; finding 4981).
    #[test]
    fn a_unicode_escape_cut_by_a_wide_character_is_refused() {
        assert_eq!(string("'\\u00e9'"), Ok("é".to_string()));
        assert!(string("'\\u00€'").is_err());
        assert!(string("'\\u+0e9'").is_err());
        assert!(string("'\\u0'").is_err());
    }
}
