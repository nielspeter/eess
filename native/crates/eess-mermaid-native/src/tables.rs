//! The parser tables of one grammar, generated once from the real langium/chevrotain parser
//! (`harness/gen-tables.mjs`): token types, the grammar as chevrotain records it, the ATN the
//! lookahead runs on, which decisions take the one-token path, and what recovery consults.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "this module reads only the two tables compiled in with include_str! (tables/*.json, generated from the real parser): a malformed table fails every test"
)]
use serde_json::Value;
use std::collections::HashMap;

pub struct TokenType {
    pub idx: u32,
    pub name: String,
    pub string: Option<String>,
    pub group: Option<String>,
    pub longer_alt: Vec<u32>,
    pub expected: String,
}

pub enum Prod {
    Terminal { tok: u32, idx: u32 },
    NonTerminal { rule: usize, idx: u32 },
    Option { idx: u32, def: Vec<Prod> },
    Repetition { idx: u32, def: Vec<Prod> },
    Alternation { idx: u32, alts: Vec<Vec<Prod>> },
}

pub struct Rule {
    pub name: String,
    pub def: Vec<Prod>,
}

pub enum Transition {
    Atom { tok: u32, target: usize },
    Eps { target: usize },
    Rule { target: usize, follow: usize },
}

pub struct State {
    /// allstar's `stateNumber`: what configurations are compared by, and not unique
    pub number: usize,
    pub rule_stop: bool,
    pub eps_only: bool,
    pub transitions: Vec<Transition>,
}

pub struct Decision {
    pub state: usize,
    /// token type -> alternative (for an option or repetition: present means enter)
    pub fast: Option<HashMap<u32, usize>>,
}

pub struct AfterRep {
    pub token: Option<u32>,
    pub occurrence: Option<u32>,
    pub is_end_of_rule: bool,
}

pub struct Tables {
    pub tokens: Vec<TokenType>,
    pub expected: HashMap<u32, String>,
    pub eof: u32,
    pub redundant: (String, String),
    pub rules: Vec<Rule>,
    pub states: Vec<State>,
    pub decisions: HashMap<String, Decision>,
    pub no_alt: HashMap<String, (String, String)>,
    pub after_rep: HashMap<String, AfterRep>,
    pub follows: HashMap<String, Vec<u32>>,
    pub resync: HashMap<String, Vec<u32>>,
}

/// A number of the table that is a token type, an index or an occurrence.
fn n32(v: &Value) -> u32 {
    u32::try_from(v.as_u64().unwrap()).unwrap()
}

/// A number of the table that is a position in one of its lists.
fn at(v: &Value) -> usize {
    usize::try_from(v.as_u64().unwrap()).unwrap()
}

fn ids(v: &Value) -> Vec<u32> {
    v.as_array()
        .map(|a| a.iter().map(n32).collect())
        .unwrap_or_default()
}

fn prods(v: &Value, names: &HashMap<String, usize>, toks: &HashMap<String, u32>) -> Vec<Prod> {
    v["definition"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| prod(p, names, toks))
        .collect()
}

fn prod(p: &Value, names: &HashMap<String, usize>, toks: &HashMap<String, u32>) -> Prod {
    let idx = p.get("idx").filter(|i| i.is_u64()).map_or(0, n32);
    match p["type"].as_str().unwrap() {
        "Terminal" => Prod::Terminal {
            tok: toks[p["name"].as_str().unwrap()],
            idx,
        },
        "NonTerminal" => Prod::NonTerminal {
            rule: names[p["name"].as_str().unwrap()],
            idx,
        },
        "Option" => Prod::Option {
            idx,
            def: prods(p, names, toks),
        },
        "Repetition" => Prod::Repetition {
            idx,
            def: prods(p, names, toks),
        },
        "Alternation" => Prod::Alternation {
            idx,
            alts: p["definition"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| prods(a, names, toks))
                .collect(),
        },
        other => panic!("production {other}"),
    }
}

fn token_types(v: &Value) -> Vec<TokenType> {
    v["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| TokenType {
            idx: n32(&t["idx"]),
            name: t["name"].as_str().unwrap().to_string(),
            string: t["pattern"]["string"].as_str().map(str::to_string),
            group: t["group"].as_str().map(str::to_string),
            longer_alt: ids(&t["longerAlt"]),
            expected: t["expected"].as_str().unwrap().to_string(),
        })
        .collect()
}

fn transition(t: &Value) -> Transition {
    if let Some(a) = t.get("atom") {
        Transition::Atom {
            tok: n32(a),
            target: at(&t["target"]),
        }
    } else if let Some(r) = t.get("rule") {
        Transition::Rule {
            target: at(r),
            follow: at(&t["follow"]),
        }
    } else {
        Transition::Eps {
            target: at(&t["eps"]),
        }
    }
}

fn states(v: &Value) -> Vec<State> {
    v["states"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| State {
            number: at(&s["n"]),
            rule_stop: s["type"] == 7,
            eps_only: s["eps"] == true,
            transitions: s["transitions"]
                .as_array()
                .unwrap()
                .iter()
                .map(transition)
                .collect(),
        })
        .collect()
}

fn decisions(v: &Value) -> HashMap<String, Decision> {
    v["decisions"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, d)| {
            let fast = d["fast"].as_object().map(|m| {
                m.iter()
                    .map(|(t, a)| (t.parse().unwrap(), a.as_u64().map_or(0, |_| at(a))))
                    .collect()
            });
            (
                k.clone(),
                Decision {
                    state: at(&d["state"]),
                    fast,
                },
            )
        })
        .collect()
}

/// An object of the table whose every member is read by `read`.
fn by_name<T>(v: &Value, read: impl Fn(&Value) -> T) -> HashMap<String, T> {
    v.as_object()
        .unwrap()
        .iter()
        .map(|(k, a)| (k.clone(), read(a)))
        .collect()
}

fn pair(a: &Value) -> (String, String) {
    (
        a[0].as_str().unwrap().to_string(),
        a[1].as_str().unwrap().to_string(),
    )
}

impl Tables {
    pub fn load(json: &str) -> Tables {
        let v: Value = serde_json::from_str(json).expect("tables");
        let tokens = token_types(&v);
        let eof = n32(&v["eof"]["idx"]);
        let mut expected: HashMap<u32, String> =
            tokens.iter().map(|t| (t.idx, t.expected.clone())).collect();
        expected.insert(eof, v["eof"]["expected"].as_str().unwrap().to_string());
        let toks: HashMap<String, u32> = tokens.iter().map(|t| (t.name.clone(), t.idx)).collect();
        let grammar = v["grammar"].as_array().unwrap();
        let names: HashMap<String, usize> = grammar
            .iter()
            .enumerate()
            .map(|(i, r)| (r["name"].as_str().unwrap().to_string(), i))
            .collect();
        let rules = grammar
            .iter()
            .map(|r| Rule {
                name: r["name"].as_str().unwrap().to_string(),
                def: prods(r, &names, &toks),
            })
            .collect();
        Tables {
            tokens,
            expected,
            eof,
            redundant: pair(&v["eof"]["redundant"]),
            rules,
            states: states(&v),
            decisions: decisions(&v),
            no_alt: by_name(&v["noAlt"], pair),
            after_rep: by_name(&v["afterRep"], |a| AfterRep {
                token: a.get("token").filter(|t| t.is_u64()).map(n32),
                occurrence: a.get("occurrence").filter(|t| t.is_u64()).map(n32),
                is_end_of_rule: a["isEndOfRule"] == true,
            }),
            follows: by_name(&v["follows"], ids),
            resync: by_name(&v["resyncFollows"], ids),
        }
    }
}
