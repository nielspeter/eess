//! ADR-025 amendment 3, clause 17: the instruction list ([`super::list`]) translated into
//! JavaScript, mechanically. Each instruction becomes one statement in JavaScript's own operators
//! (truthiness, `.length > 0`, `push(...v)`, `===`); each jump target closes a labelled block, since
//! every jump is forward; a subroutine called from one place is a labelled block there, its `BACK`
//! a break out of it (finding 5710: one function for V8 to compile, not two), and one called from
//! more becomes a function of the element. Registers are locals (`var`, declared once at the top of
//! their function) of the run or of the subroutine's function, so a caller's function that re-enters
//! the combination clobbers nothing. Nothing here knows a rule of combining predicates: which
//! statements run, and in what order, is the list's.
//!
//! The text is the body of `function (L, S, refuse, walks)` (the leaves, the memo slots `{ last?: {
//! element, m } }`, `refuseUndecided(v, 'test()')`, and the host's walks), defining the subroutines
//! and returning, for any door but a partition, `run(E)`: `E` is the one element, and the answer
//! the door's value; `run(E, F)` for [`Asked::Matched`], whose element is the pair `E`, `F`. It is
//! built from the list's numbers only, so it carries none of a caller's text. A call names its leaf
//! as the list says ([`name`]): a named leaf is a `const` of that name in a block of its own, so a
//! `TypeError` names it as stock's does (finding 5975: the combinators' own calls too), and a spread
//! names what it spreads `m`, as stock's `causes.push(...m)` does. A matcher's call is never named:
//! it is a function by then, so nothing JavaScript throws there names it.
//!
//! A partition's main routine is a function of its own, `step(e, i, A, K, X)` (the element as the
//! walk read it, its place, the places and the elements admitted, and the causes; `ADMIT` records
//! both, so an element is admitted as the walk read it, as stock's `filter` and `for…of` push it,
//! finding 5730), and the text returns `[walk, step]`, the walk the host's the list names,
//! `walks.each` or `walks.filter` ([`Walk`]): the host calls `walk(E, step)`, which answers `[A, K,
//! X]`. The host holds one loop per walk, shared by every selection, so V8 compiles and warms it
//! once, as it does stock's `partition` (finding 5710). The walk only walks: which element is
//! admitted, and every call, is the step's.
use std::fmt::Write as _;

use super::list::{Asked, START, Walk, header, label_of, name, op, width};

/// One routine of the list: where it starts, where the next begins, and whether it is a block at its
/// one call rather than a function.
struct Routine {
    start: usize,
    end: usize,
    inline: bool,
}

/// What the statements are written from: the list, its routines, how a leaf's `test` is called, and
/// whether the door is a partition.
struct Text<'a> {
    list: &'a [i32],
    routines: &'a [Routine],
    matcher: bool,
    partition: bool,
}

fn index(v: i32, at: usize) -> Result<usize, String> {
    usize::try_from(v).map_err(|_| format!("a negative operand at {at}"))
}

/// The list as the body of a JavaScript function, `matcher` saying how a leaf's `test` is called
/// (a matcher is itself the function, called with no receiver).
pub fn translate(list: &[i32], matcher: bool) -> Result<String, String> {
    let (door, regs, walk) = header(list)?;
    let at = |k: usize| -> Result<i32, String> {
        list.get(k)
            .copied()
            .ok_or_else(|| format!("no number at {k}"))
    };
    let step = |k: usize| -> Result<usize, String> {
        let o = at(k)?;
        width(o).ok_or_else(|| format!("not an instruction: {o} at {k}"))
    };
    // The routines: the main one, then one at each call's target, with how often each is called.
    let mut calls = vec![START];
    let mut k = START;
    while k < list.len() {
        if at(k)? == op::CALL {
            calls.push(index(at(k + 2)?, k)?);
        }
        k += step(k)?;
    }
    let mut starts = calls.clone();
    starts.sort_unstable();
    starts.dedup();
    let routines: Vec<Routine> = starts
        .iter()
        .enumerate()
        .map(|(w, &start)| Routine {
            start,
            end: starts.get(w + 1).copied().unwrap_or(list.len()),
            inline: w > 0 && calls.iter().filter(|&&c| c == start).count() == 1,
        })
        .collect();
    let text = Text {
        list,
        routines: &routines,
        matcher,
        partition: door == Asked::Partition,
    };
    let mut out = String::from("\"use strict\";\n");
    for routine in routines.iter().skip(1).filter(|r| !r.inline) {
        let _ = write!(out, "function s{}(e){{\nvar ", routine.start);
        let used = text.registers(routine)?;
        let names: Vec<String> = used.iter().map(|r| format!("r{r}")).collect();
        let _ = writeln!(out, "{};", names.join(","));
        text.statements(routine, None, &mut out)?;
        out.push_str("}\n");
    }
    let main = routines
        .first()
        .ok_or_else(|| "a list with no main routine".to_string())?;
    let names: Vec<String> = (0..regs).map(|r| format!("r{r}")).collect();
    if text.partition {
        let walk = if walk == Walk::Filter {
            "filter"
        } else {
            "each"
        };
        out.push_str("function step(e,i,A,K,X){\n");
        if !names.is_empty() {
            let _ = writeln!(out, "var {};", names.join(","));
        }
        text.statements(main, None, &mut out)?;
        let _ = write!(out, "}}\nreturn [walks.{walk},step];");
    } else if door == Asked::Matched {
        out.push_str("return function run(E,F){\nvar e,f");
        for r in &names {
            let _ = write!(out, ",{r}");
        }
        out.push_str(";\ne=E;f=F;\n");
        text.statements(main, None, &mut out)?;
        out.push_str("};");
    } else {
        out.push_str("return function run(E){\nvar e");
        for r in &names {
            let _ = write!(out, ",{r}");
        }
        out.push_str(";\ne=E;\n");
        text.statements(main, None, &mut out)?;
        out.push_str("};");
    }
    Ok(out)
}

impl Text<'_> {
    /// The routine a call at `k` names: a subroutine that starts after the call.
    fn callee(&self, k: usize) -> Result<&Routine, String> {
        let l = self
            .list
            .get(k + 2)
            .copied()
            .ok_or_else(|| format!("no number at {}", k + 2))?;
        let l = index(l, k)?;
        match self.routines.iter().skip(1).find(|r| r.start == l) {
            Some(r) if l > k => Ok(r),
            _ => Err(format!("a call at {k} to {l}, not a subroutine after it")),
        }
    }

    /// The registers a routine reads or writes, each once, in order: its own, and those of each
    /// subroutine written as a block in it.
    fn registers(&self, routine: &Routine) -> Result<Vec<i32>, String> {
        let mut used = Vec::new();
        let mut todo = vec![routine];
        while let Some(r) = todo.pop() {
            used.extend(registers(self.list, r)?);
            let mut k = r.start;
            while k < r.end {
                let o = self.list.get(k).copied().unwrap_or(-1);
                if o == op::CALL {
                    let callee = self.callee(k)?;
                    if callee.inline {
                        todo.push(callee);
                    }
                }
                k += width(o).ok_or_else(|| format!("not an instruction: {o} at {k}"))?;
            }
        }
        used.sort_unstable();
        used.dedup();
        Ok(used)
    }
}

/// The registers a routine reads or writes, each once, in order.
fn registers(list: &[i32], routine: &Routine) -> Result<Vec<i32>, String> {
    let mut used = Vec::new();
    let mut k = routine.start;
    while k < routine.end {
        let o = list.get(k).copied().unwrap_or(-1);
        let operands: &[usize] = match o {
            op::NOT | op::SPREAD | op::MOV => &[1, 2],
            op::UGET => &[1],
            op::MSET => &[2],
            op::U
            | op::T
            | op::NEW
            | op::BOOL
            | op::JT
            | op::JF
            | op::JIS
            | op::JLEN
            | op::MGET
            | op::REFUSE
            | op::RET
            | op::UNDEC
            | op::CALL
            | op::BACK => &[1],
            _ => &[],
        };
        for j in operands {
            if let Some(r) = list.get(k + j) {
                used.push(*r);
            }
        }
        k += width(o).ok_or_else(|| format!("not an instruction: {o} at {k}"))?;
    }
    used.sort_unstable();
    used.dedup();
    Ok(used)
}

impl Text<'_> {
    /// One routine's statements, each jump target closing the labelled block its jumps break; `back`,
    /// for a subroutine written as a block, the register its `BACK` sets and the block it breaks.
    fn statements(
        &self,
        routine: &Routine,
        back: Option<(i32, usize)>,
        out: &mut String,
    ) -> Result<(), String> {
        let (list, matcher, partition) = (self.list, self.matcher, self.partition);
        let at = |k: usize| -> Result<i32, String> {
            list.get(k)
                .copied()
                .ok_or_else(|| format!("no number at {k}"))
        };
        let mut targets = Vec::new();
        let mut k = routine.start;
        while k < routine.end {
            let o = at(k)?;
            if let Some(l) = label_of(list, k) {
                let l = index(l, k)?;
                if l <= k || l >= routine.end {
                    return Err(format!("a jump at {k} to {l}, outside what follows it"));
                }
                targets.push(l);
            }
            k += width(o).ok_or_else(|| format!("not an instruction: {o} at {k}"))?;
        }
        targets.sort_unstable();
        targets.dedup();
        for t in targets.iter().rev() {
            let _ = writeln!(out, "b{t}:{{");
        }
        let mut k = routine.start;
        while k < routine.end {
            if targets.binary_search(&k).is_ok() {
                out.push_str("}\n");
            }
            let o = at(k)?;
            let a = |j: usize| at(k + j);
            let truth = |j: usize| -> Result<&str, String> {
                Ok(if a(j)? == 1 { "true" } else { "false" })
            };
            let line = match o {
                op::U => named(a(2)?, a(3)?, |l| {
                    Ok(format!("r{}={l}.undecided?.(e)??[];", a(1)?))
                })?,
                op::T if a(3)? == name::MATCH_BY => {
                    named(a(2)?, a(3)?, |l| Ok(format!("r{}={l}(e,f);", a(1)?)))?
                }
                // A matcher is a function by the time a combination calls it (`combine` and `not()`
                // keep only functions as matchers), so no throw names its call: it is called by its
                // place, with no receiver.
                op::T if matcher => format!("r{}=(0,L[{}])(e);", a(1)?, a(2)?),
                op::T => named(a(2)?, a(3)?, |l| Ok(format!("r{}={l}.test(e);", a(1)?)))?,
                op::UGET => named(a(2)?, a(3)?, |l| Ok(format!("r{}={l}.undecided;", a(1)?)))?,
                op::NEW => format!("r{}=[];", a(1)?),
                op::BOOL => format!("r{}={};", a(1)?, truth(2)?),
                op::NOT => format!("r{}=!r{};", a(1)?, a(2)?),
                op::SPREAD => format!("{{const m=r{};r{}.push(...m);}}", a(2)?, a(1)?),
                op::JT => format!("if(r{})break b{};", a(1)?, a(2)?),
                op::JF => format!("if(!r{})break b{};", a(1)?, a(2)?),
                op::JIS => format!("if(r{}==={})break b{};", a(1)?, truth(2)?, a(3)?),
                op::JLEN => format!("if(r{}.length>0)break b{};", a(1)?, a(2)?),
                op::JMP => format!("break b{};", a(1)?),
                op::MGET => format!(
                    "{{const l=S[{}].last;if(l!==undefined&&l.element===e)r{}=l.m;else break b{};}}",
                    a(2)?,
                    a(1)?,
                    a(3)?
                ),
                op::MSET => format!("S[{}].last={{element:e,m:r{}}};", a(1)?, a(2)?),
                op::REFUSE => format!("refuse(r{});", a(1)?),
                op::RET if !partition => format!("return r{};", a(1)?),
                op::ADMIT if partition => "A.push(i);K.push(e);".into(),
                op::UNDEC if partition => format!("X.push(...r{});", a(1)?),
                op::END if partition => "return;".into(),
                op::CALL => {
                    let callee = self.callee(k)?;
                    if callee.inline {
                        let _ = writeln!(out, "c{}:{{", callee.start);
                        self.statements(callee, Some((a(1)?, callee.start)), out)?;
                        "}".into()
                    } else {
                        format!("r{}=s{}(e);", a(1)?, callee.start)
                    }
                }
                op::BACK => match back {
                    Some((d, block)) => format!("r{d}=r{};break c{block};", a(1)?),
                    None => format!("return r{};", a(1)?),
                },
                op::MOV => format!("r{}=r{};", a(1)?, a(2)?),
                _ => return Err(format!("not an instruction of this door: {o} at {k}")),
            };
            out.push_str(&line);
            out.push('\n');
            k += width(o).ok_or_else(|| format!("not an instruction: {o} at {k}"))?;
        }
        Ok(())
    }
}

/// A statement that reads leaf `k` by `n` ([`name`]): `L[k]` itself where it is unnamed, else a
/// block whose `const` of that name is the leaf, so what JavaScript throws there names it so.
fn named(
    k: i32,
    n: i32,
    statement: impl FnOnce(&str) -> Result<String, String>,
) -> Result<String, String> {
    let called = match n {
        name::LEAF => return statement(&format!("L[{k}]")),
        name::PREDICATE => "predicate",
        name::INPUT => "input",
        name::MATCH_BY => "matchBy",
        name::P => "p",
        _ => return Err(format!("not a name: {n}")),
    };
    Ok(format!("{{const {called}=L[{k}];{}}}", statement(called)?))
}

#[cfg(test)]
mod tests {
    use super::super::list::{Asked, compile};
    use super::super::{Node, Op, Program};
    use super::translate;

    fn leaf(leaf: usize, truthy: bool) -> Node {
        Node::Leaf { leaf, truthy }
    }

    fn text(roots: Vec<Node>, door: Asked) -> String {
        let program = Program { roots, slots: 2 };
        translate(&compile(&program, door).unwrap(), false).unwrap()
    }

    /// The text of three small lists, whole: each instruction's statement, its booleans, its `var`s.
    /// Native only (stock has no instruction list); what the text does in Node is proven by the
    /// replays of stock's recorded answers through the binding (`native/conformance/replay/`).
    #[test]
    fn a_list_is_written_statement_by_statement() {
        let lines = |l: &[&str]| l.join("\n");
        // `and(p, q)` two-valued, its own `test`: `every`, as `true` and `false` set by name.
        assert_eq!(
            text(
                vec![Node::Two(Op::All, vec![leaf(0, false), leaf(1, false)])],
                Asked::Test
            ),
            lines(&[
                "\"use strict\";",
                "return function run(E){",
                "var e,r0,r1,r2;",
                "e=E;",
                "b26:{",
                "b23:{",
                "{const p=L[0];r1=p.test(e);}",
                "if(!r1)break b23;",
                "{const p=L[1];r2=p.test(e);}",
                "if(!r2)break b23;",
                "r0=true;",
                "break b26;",
                "}",
                "r0=false;",
                "}",
                "return r0;",
                "};",
            ])
        );
        // One hand-written predicate as `not()` reads its input.
        assert_eq!(
            text(vec![leaf(0, true)], Asked::Negand),
            lines(&[
                "\"use strict\";",
                "return function run(E){",
                "var e,r0,r1,r2,r3,r4,r5;",
                "e=E;",
                "b30:{",
                "b18:{",
                "{const input=L[0];r0=input.undecided;}",
                "if(!r0)break b18;",
                "{const input=L[0];r1=input.undecided?.(e)??[];}",
                "if(r1.length>0)break b30;",
                "}",
                "{const input=L[0];r2=input.test(e);}",
                "r3=!r2;",
                "r4=!r3;",
                "return r4;",
                "}",
                "r5=[];",
                "{const m=r1;r5.push(...m);}",
                "return r5;",
                "};",
            ])
        );
        // A two-valued partition's step, its registers declared.
        assert_eq!(
            text(
                vec![leaf(0, false), Node::Not(Box::new(leaf(1, false)))],
                Asked::Partition
            ),
            lines(&[
                "\"use strict\";",
                "function step(e,i,A,K,X){",
                "var r0,r1,r2;",
                "b22:{",
                "{const p=L[0];r0=p.test(e);}",
                "if(!r0)break b22;",
                "{const input=L[1];r1=input.test(e);}",
                "r2=!r1;",
                "if(!r2)break b22;",
                "A.push(i);K.push(e);",
                "}",
                "return;",
                "}",
                "return [walks.filter,step];",
            ])
        );
    }

    /// Every tree of up to `depth` combinators of the kinds the host's `and()`, `or()` and `not()`
    /// make, over a two-valued and a three-valued leaf.
    fn trees(depth: usize) -> Vec<Node> {
        let mut out = vec![leaf(0, false), leaf(0, true)];
        if depth == 0 {
            return out;
        }
        for t in trees(depth - 1) {
            out.push(Node::Two(Op::All, vec![t.clone(), leaf(1, true)]));
            out.push(Node::Two(Op::Any, vec![t.clone()]));
            out.push(Node::Not(Box::new(t.clone())));
            out.push(Node::Kleene(Op::All, vec![t.clone()], 0));
            out.push(Node::Kleene(Op::Any, vec![leaf(1, false), t.clone()], 1));
            out.push(Node::Negated(Box::new(t)));
        }
        out
    }

    /// The registers `line` names (`r` and a number, not inside a word).
    fn named(line: &str, into: &mut Vec<String>) {
        let b = line.as_bytes();
        for (i, c) in b.iter().enumerate() {
            let starts = *c == b'r' && (i == 0 || !b[i - 1].is_ascii_alphanumeric());
            let digits = b[i + 1..].iter().take_while(|d| d.is_ascii_digit()).count();
            if starts && digits > 0 {
                into.push(line[i..=i + digits].to_string());
            }
        }
    }

    /// One function of the text (`sN`, `step`, `run`): its header, the registers its `var` line
    /// declares and those its statements name (each sorted, once), and how many subroutines are
    /// written in it as blocks (`cN:{`).
    struct Function {
        header: String,
        declared: Vec<String>,
        used: Vec<String>,
        blocks: usize,
    }

    fn functions(js: &str) -> Vec<Function> {
        let mut out: Vec<Function> = Vec::new();
        for line in js.lines() {
            if line.starts_with("function ") || line.starts_with("return function ") {
                out.push(Function {
                    header: line.to_string(),
                    declared: Vec::new(),
                    used: Vec::new(),
                    blocks: 0,
                });
            } else if let Some(f) = out.last_mut() {
                if line.starts_with('c') && line.ends_with(":{") {
                    f.blocks += 1;
                }
                match line.strip_prefix("var ") {
                    Some(vars) if f.declared.is_empty() && f.used.is_empty() => {
                        named(vars, &mut f.declared);
                    }
                    _ => named(line, &mut f.used),
                }
            }
        }
        for Function { declared, used, .. } in &mut out {
            for names in [declared, used] {
                names.sort();
                names.dedup();
            }
        }
        out
    }

    /// Over every tree up to three combinators deep, for every door that takes it: a subroutine's
    /// function declares the registers it and the blocks written in it use, and no other; the main
    /// routine declares every register of the list, so all it uses. In strict mode a register not
    /// declared where it is set is a `ReferenceError`, and one declared in a function a block of
    /// another names is that function's own, not the caller's.
    #[test]
    fn every_function_declares_the_registers_it_uses() {
        let mut checked = 0;
        let mut subroutines = 0;
        let mut inline_in_function = 0;
        let doors: Vec<Asked> = (0..=8).filter_map(|d| Asked::of_number(d).ok()).collect();
        let one = trees(3);
        let mut programs: Vec<Vec<Node>> = one.iter().map(|t| vec![t.clone()]).collect();
        programs.extend(trees(2).into_iter().map(|t| vec![leaf(2, true), t]));
        for roots in programs {
            for door in &doors {
                let program = Program {
                    roots: roots.clone(),
                    slots: 2,
                };
                let Ok(list) = compile(&program, *door) else {
                    continue;
                };
                let js = translate(&list, false).unwrap();
                let regs = usize::try_from(list[2]).unwrap();
                let all: Vec<String> = {
                    let mut v: Vec<String> = (0..regs).map(|r| format!("r{r}")).collect();
                    v.sort();
                    v
                };
                for f in functions(&js) {
                    let Function {
                        header,
                        declared,
                        used,
                        blocks,
                    } = f;
                    if header.starts_with("function s") && header != "function step(e,i,A,K,X){" {
                        subroutines += 1;
                        inline_in_function += usize::from(blocks > 0);
                        assert_eq!(declared, used, "{door:?} {header}:\n{js}");
                    } else {
                        assert_eq!(declared, all, "{door:?} {header}:\n{js}");
                        assert!(
                            used.iter().all(|r| declared.contains(r)),
                            "{door:?} {header}:\n{js}"
                        );
                    }
                }
                checked += 1;
            }
        }
        // The corpus reaches what it is for: functions, and blocks written inside them.
        assert!(checked > 3000, "{checked}");
        assert!(subroutines > 1000, "{subroutines}");
        assert!(inline_in_function > 50, "{inline_in_function}");
    }
}
