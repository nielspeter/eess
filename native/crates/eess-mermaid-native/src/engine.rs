//! The parser langium runs: chevrotain's recognizer with error recovery on, deciding with
//! chevrotain-allstar's lookahead. Each function below is the one of the same name in
//! `recognizer_engine.js`, `recoverable.js` and `all-star-lookahead.js`, over the generated tables.
use crate::lex::Token;
use crate::tables::{Prod, Tables, Transition};

/// What `key` makes of a configuration: the alternative, the state and the stack.
type ConfigKey = (Option<usize>, usize, Vec<usize>);

pub enum Child {
    Tok {
        tok: u32,
        idx: u32,
        at: Option<usize>,
    },
    Node {
        idx: u32,
        node: Node,
    },
}

pub struct Node {
    pub rule: usize,
    pub children: Vec<Child>,
}

struct Recog;

pub struct Parser<'t> {
    t: &'t Tables,
    pub tokens: Vec<Token>,
    eof: Token,
    /// The index of the next token, `LA(1)`: chevrotain's `currIdx + 1`, so it starts at 0 where
    /// `currIdx` starts at -1.
    next: usize,
    rule_stack: Vec<usize>,
    occ_stack: Vec<u32>,
    subrule_idx: u32,
    pub errors: Vec<String>,
}

#[derive(Clone)]
struct Config {
    state: usize,
    alt: usize,
    stack: Vec<usize>,
}

const IN: &str = "_~IN~_";

impl<'t> Parser<'t> {
    pub fn new(t: &'t Tables, tokens: Vec<Token>) -> Self {
        Parser {
            t,
            tokens,
            eof: Token {
                ty: t.eof,
                image: String::new(),
                line: 0,
            },
            next: 0,
            rule_stack: Vec::new(),
            occ_stack: Vec::new(),
            subrule_idx: 0,
            errors: Vec::new(),
        }
    }

    /// `LA(k)`, `k` from 1: the end of the input past the last token.
    fn la(&self, k: usize) -> &Token {
        self.tokens.get(self.next + k - 1).unwrap_or(&self.eof)
    }

    fn skip_token(&mut self) -> u32 {
        if self.next < self.tokens.len() {
            self.next += 1;
            self.la(1).ty
        } else {
            self.t.eof
        }
    }

    /// The entry rule, as the root rule function: the rule, then the check for input left over.
    pub fn parse(&mut self) -> Option<Node> {
        let out = self.invoke(0).ok();
        if self.la(1).ty != self.t.eof {
            let image = self.la(1).image.clone();
            self.errors.push(format!(
                "parser: {}{}{}",
                self.t.redundant.0, image, self.t.redundant.1
            ));
        }
        out
    }

    fn rule_name(&self) -> &str {
        #[expect(
            clippy::unwrap_used,
            reason = "the parse enters the start rule first and leaves it last, so the stack is never empty here"
        )]
        let rule = *self.rule_stack.last().unwrap();
        &self.t.rules[rule].name
    }

    fn invoke(&mut self, rule: usize) -> Result<Node, Recog> {
        self.occ_stack.push(self.subrule_idx);
        self.rule_stack.push(rule);
        let mut node = Node {
            rule,
            children: Vec::new(),
        };
        let t = self.t;
        let res = self.run(&t.rules[rule].def, &mut node);
        let out = match res {
            Ok(()) => Ok(node),
            Err(e) => {
                // invokeRuleCatch
                let resync = self.find_resync_token_type();
                if self.current_rule_resync_set().contains(&resync) {
                    self.resync_to(resync);
                    Ok(node)
                } else {
                    Err(e)
                }
            }
        };
        self.rule_stack.pop();
        self.occ_stack.pop();
        out
    }

    fn follow_set(&self, depth: usize) -> Vec<u32> {
        if depth == 0 {
            return vec![self.t.eof];
        }
        let key = format!(
            "{}{}{}{}",
            self.t.rules[self.rule_stack[depth]].name,
            self.occ_stack[depth],
            IN,
            self.t.rules[self.rule_stack[depth - 1]].name
        );
        self.t.resync.get(&key).cloned().unwrap_or_default()
    }

    fn current_rule_resync_set(&self) -> Vec<u32> {
        self.follow_set(self.rule_stack.len() - 1)
    }

    fn find_resync_token_type(&self) -> u32 {
        let all: Vec<u32> = (0..self.rule_stack.len())
            .flat_map(|d| self.follow_set(d))
            .collect();
        let mut k = 1;
        loop {
            let ty = self.la(k).ty;
            if all.contains(&ty) {
                return ty;
            }
            k += 1;
        }
    }

    fn resync_to(&mut self, ty: u32) {
        let mut next = self.la(1).ty;
        while next != ty {
            next = self.skip_token();
        }
    }

    fn run(&mut self, def: &'t [Prod], node: &mut Node) -> Result<(), Recog> {
        for p in def {
            match p {
                Prod::Terminal { tok, idx } => self.consume(*tok, *idx, node)?,
                Prod::NonTerminal { rule, idx } => {
                    self.subrule_idx = *idx;
                    let child = self.invoke(*rule)?;
                    node.children.push(Child::Node {
                        idx: *idx,
                        node: child,
                    });
                }
                Prod::Option { idx, def } => {
                    if self.enter("Option", *idx) {
                        self.run(def, node)?;
                    }
                }
                Prod::Repetition { idx, def } => self.many(*idx, def, node)?,
                Prod::Alternation { idx, alts } => {
                    let key = format!("{}_Alternation_{}", self.rule_name(), idx);
                    let d = &self.t.decisions[&key];
                    let alt = match &d.fast {
                        Some(map) => map.get(&self.la(1).ty).copied(),
                        None => self.adaptive_predict(d.state),
                    };
                    match alt {
                        Some(a) => self.run(&alts[a], node)?,
                        None => {
                            let (pre, post) =
                                &self.t.no_alt[&format!("{}_{}", self.rule_name(), idx)];
                            let message = format!("parser: {}{}{}", pre, self.la(1).image, post);
                            self.errors.push(message);
                            return Err(Recog);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// The lookahead of an option or a repetition: enter?
    fn enter(&self, kind: &str, idx: u32) -> bool {
        let key = format!("{}_{}_{}", self.rule_name(), kind, idx);
        let d = &self.t.decisions[&key];
        match &d.fast {
            Some(map) => map.contains_key(&self.la(1).ty),
            None => self.adaptive_predict(d.state) == Some(0),
        }
    }

    fn many(&mut self, idx: u32, def: &'t [Prod], node: &mut Node) -> Result<(), Recog> {
        let mut not_stuck = true;
        while self.enter("Repetition", idx) && not_stuck {
            let before = self.next;
            self.run(def, node)?;
            not_stuck = self.next > before;
        }
        // attemptInRepetitionRecovery
        let info = &self.t.after_rep[&format!("{}_{}", self.rule_name(), idx)];
        let (mut expect, mut next_idx) = (info.token, info.occurrence);
        if self.rule_stack.len() == 1 && info.is_end_of_rule && expect.is_none() {
            expect = Some(self.t.eof);
            next_idx = Some(1);
        }
        let (Some(expect), Some(next_idx)) = (expect, next_idx) else {
            return Ok(());
        };
        // shouldInRepetitionRecoveryBeTried
        if !not_stuck || self.la(1).ty == expect {
            return Ok(());
        }
        let follows = self.follows(expect, next_idx);
        if self.can_insert(&follows) || self.la(2).ty == expect {
            return Ok(());
        }
        // tryInRepetitionRecovery
        let resync = self.find_resync_token_type();
        let saved = self.next;
        let message = format!("parser: {}{}`.", self.t.expected[&expect], self.la(1).image);
        let mut curr_token = self.la(1).ty;
        loop {
            if curr_token == expect {
                self.errors.push(message);
                return Ok(());
            } else if self.enter("Repetition", idx) {
                self.errors.push(message);
                return self.many(idx, def, node);
            } else if curr_token == resync {
                break;
            } else {
                curr_token = self.skip_token();
            }
        }
        self.next = saved;
        Ok(())
    }

    fn follows(&self, tok: u32, idx: u32) -> Vec<u32> {
        let rules: Vec<&str> = self
            .rule_stack
            .iter()
            .map(|r| self.t.rules[*r].name.as_str())
            .collect();
        let occ: Vec<String> = self.occ_stack.iter().map(u32::to_string).collect();
        let key = format!("{}|{}|{}|{}", rules.join("/"), occ.join("/"), tok, idx);
        self.t.follows.get(&key).cloned().unwrap_or_default()
    }

    fn can_insert(&self, follows: &[u32]) -> bool {
        !follows.is_empty() && follows.contains(&self.la(1).ty)
    }

    fn consume(&mut self, tok: u32, idx: u32, node: &mut Node) -> Result<(), Recog> {
        if self.la(1).ty == tok {
            node.children.push(Child::Tok {
                tok,
                idx,
                at: Some(self.next),
            });
            self.next += 1;
            return Ok(());
        }
        let message = format!("parser: {}{}`.", self.t.expected[&tok], self.la(1).image);
        self.errors.push(message);
        // consumeInternalRecovery / tryInRuleRecovery
        let follows = self.follows(tok, idx);
        if self.can_insert(&follows) {
            node.children.push(Child::Tok { tok, idx, at: None });
            return Ok(());
        }
        if self.la(2).ty == tok {
            self.skip_token();
            node.children.push(Child::Tok {
                tok,
                idx,
                at: Some(self.next),
            });
            self.next += 1;
            return Ok(());
        }
        Err(Recog)
    }

    // --- chevrotain-allstar ---

    /// `getATNConfigKey`: a configuration is its alternative, its state's NUMBER and the numbers
    /// on its stack.
    fn key(&self, c: &Config, alt: bool) -> (Option<usize>, usize, Vec<usize>) {
        (
            alt.then_some(c.alt),
            self.t.states[c.state].number,
            c.stack.iter().map(|s| self.t.states[*s].number).collect(),
        )
    }
    fn add(&self, configs: &mut Vec<Config>, c: Config) {
        let k = self.key(&c, true);
        if !configs.iter().any(|x| self.key(x, true) == k) {
            configs.push(c);
        }
    }

    fn closure(&self, config: Config, configs: &mut Vec<Config>) {
        let p = &self.t.states[config.state];
        if p.rule_stop {
            if !config.stack.is_empty() {
                let mut stack = config.stack.clone();
                #[expect(
                    clippy::unwrap_used,
                    reason = "the stack is not empty: checked just above"
                )]
                let follow = stack.pop().unwrap();
                self.closure(
                    Config {
                        state: follow,
                        alt: config.alt,
                        stack,
                    },
                    configs,
                );
            } else {
                self.add(configs, config);
            }
            return;
        }
        if !p.eps_only {
            self.add(configs, config.clone());
        }
        for tr in &p.transitions {
            match tr {
                Transition::Eps { target } => self.closure(
                    Config {
                        state: *target,
                        alt: config.alt,
                        stack: config.stack.clone(),
                    },
                    configs,
                ),
                Transition::Rule { target, follow } => {
                    let mut stack = config.stack.clone();
                    stack.push(*follow);
                    self.closure(
                        Config {
                            state: *target,
                            alt: config.alt,
                            stack,
                        },
                        configs,
                    );
                }
                Transition::Atom { .. } => {}
            }
        }
    }

    fn adaptive_predict(&self, decision_state: usize) -> Option<usize> {
        let mut configs: Vec<Config> = Vec::new();
        for (i, tr) in self.t.states[decision_state].transitions.iter().enumerate() {
            let target = match tr {
                Transition::Atom { target, .. }
                | Transition::Eps { target }
                | Transition::Rule { target, .. } => *target,
            };
            self.closure(
                Config {
                    state: target,
                    alt: i,
                    stack: Vec::new(),
                },
                &mut configs,
            );
        }
        let mut k = 1;
        loop {
            let ty = self.la(k).ty;
            k += 1;
            // computeReachSet
            let mut intermediate: Vec<Config> = Vec::new();
            let mut skipped: Vec<Config> = Vec::new();
            for c in &configs {
                let st = &self.t.states[c.state];
                if st.rule_stop {
                    skipped.push(c.clone());
                    continue;
                }
                for tr in &st.transitions {
                    if let Transition::Atom { tok, target } = tr
                        && *tok == ty
                    {
                        let next = Config {
                            state: *target,
                            alt: c.alt,
                            stack: c.stack.clone(),
                        };
                        self.add(&mut intermediate, next);
                    }
                }
            }
            let mut reach: Vec<Config>;
            if skipped.is_empty() && intermediate.len() == 1 {
                reach = intermediate;
            } else {
                reach = Vec::new();
                for c in intermediate {
                    self.closure(c, &mut reach);
                }
            }
            if !skipped.is_empty() && !reach.iter().any(|c| self.t.states[c.state].rule_stop) {
                for c in skipped {
                    self.add(&mut reach, c);
                }
            }
            if reach.is_empty() {
                return None;
            }
            // getUniqueAlt
            if reach.iter().all(|c| c.alt == reach[0].alt) {
                return Some(reach[0].alt);
            }
            // hasConflictTerminatingPrediction
            let all_stop = reach.iter().all(|c| self.t.states[c.state].rule_stop);
            let mut groups: Vec<(ConfigKey, Vec<usize>)> = Vec::new();
            for c in &reach {
                let k = self.key(c, false);
                match groups.iter_mut().find(|g| g.0 == k) {
                    Some(g) => {
                        if !g.1.contains(&c.alt) {
                            g.1.push(c.alt);
                        }
                    }
                    None => groups.push((k, vec![c.alt])),
                }
            }
            let conflicting = groups.iter().any(|g| g.1.len() > 1);
            let one_alt = groups.iter().any(|g| g.1.len() == 1);
            if all_stop || (conflicting && !one_alt) {
                return reach.iter().map(|c| c.alt).min();
            }
            configs = reach;
        }
    }
}
