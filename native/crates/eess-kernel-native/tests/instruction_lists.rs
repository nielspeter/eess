//! An instruction list that is not one the kernel compiles is refused by name by both back ends,
//! the kernel's `run` and the JavaScript `translate`, before or instead of a caller's function being
//! called (finding 5954). `run` is the seam's too (`eess_seam::kernel::predicates`), so a host may
//! hand it any list: these are written here, not recorded (stock has no instruction list).
use eess_kernel::undecided::javascript::translate;
use eess_kernel::undecided::list::{Host, Stop, VERSION, op, run};

/// `.0` elements, whose leaves answer `true`; every value a boolean, every list empty; `.1` what
/// each memo was told to remember, in order.
struct Elements(usize, Vec<(usize, bool)>);

impl Host for Elements {
    type Value = bool;
    type Error = String;
    fn length(&mut self) -> Result<usize, String> {
        Ok(self.0)
    }
    fn present(&mut self, _: usize) -> Result<bool, String> {
        Ok(true)
    }
    fn undecided(&mut self, _: usize, _: usize) -> Result<bool, String> {
        Ok(false)
    }
    fn test(&mut self, _: usize, _: usize) -> Result<bool, String> {
        Ok(true)
    }
    fn undecided_member(&mut self, _: usize) -> Result<bool, String> {
        Ok(false)
    }
    fn list(&mut self) -> Result<bool, String> {
        Ok(false)
    }
    fn boolean(&mut self, b: bool) -> Result<bool, String> {
        Ok(b)
    }
    fn truthy(&mut self, v: &bool) -> Result<bool, String> {
        Ok(*v)
    }
    fn is_boolean(&mut self, v: &bool, b: bool) -> Result<bool, String> {
        Ok(*v == b)
    }
    fn has_items(&mut self, _: &bool) -> Result<bool, String> {
        Ok(false)
    }
    fn spread(&mut self, _: &mut bool, _: &bool) -> Result<(), String> {
        Ok(())
    }
    fn remembered(&mut self, _: usize, _: usize) -> Result<Option<bool>, String> {
        Ok(None)
    }
    fn remember(&mut self, slot: usize, _: usize, v: &bool) -> Result<(), String> {
        self.1.push((slot, *v));
        Ok(())
    }
    fn refuse(&mut self, _: &bool) -> Result<(), String> {
        Ok(())
    }
}

/// A list of the root's own `test` door (3), one element, `regs` registers, then `body`.
fn test_door(regs: i32, body: &[i32]) -> Vec<i32> {
    let mut list = vec![VERSION, 3, regs, 0];
    list.extend_from_slice(body);
    list
}

/// `run`'s refusal of `list` holds `why`.
fn run_refuses(list: &[i32], why: &str) {
    let said = run(list, &mut Elements(1, Vec::new()));
    assert!(
        matches!(&said, Err(Stop::Broken(s)) if s.contains(why)),
        "{list:?} not refused by {why:?}: {said:?}"
    );
}

/// `translate`'s refusal of `list` holds `why`.
fn translate_refuses(list: &[i32], why: &str) {
    let said = translate(list, false);
    assert!(
        said.as_ref().is_err_and(|s| s.contains(why)),
        "{list:?} not refused by {why:?}: {said:?}"
    );
}

#[test]
fn a_header_that_is_not_the_kernels_is_refused_by_both_back_ends() {
    for (list, why) in [
        (vec![], "an empty instruction list"),
        (vec![VERSION - 1], "an instruction list of version"),
        (vec![VERSION, 9, 1, 0], "not a door: 9"),
        (vec![VERSION, 3, 1, 7], "not a walk: 7"),
        (vec![VERSION, 0, 1, 0], "a walk One for the door Partition"),
        (vec![VERSION, 3, -1, 0], "a register count of -1"),
    ] {
        run_refuses(&list, why);
        translate_refuses(&list, why);
    }
}

#[test]
fn a_list_the_kernel_would_not_run_is_refused_by_its_run() {
    use op::{BACK, BOOL, CALL, END, JMP, RET, SPREAD, T};
    for (body, why) in [
        (vec![], "no number at 4"),
        (vec![T, -1, 0, 0], "a negative operand at 5"),
        (vec![RET, 0], "register 0 read before it is set"),
        (vec![BOOL, 5, 1], "no register 5"),
        (vec![99], "not an instruction: 99 at 4"),
        (vec![JMP], "no label at 4"),
        (vec![JMP, -3], "a negative label at 4"),
        (vec![JMP, 2], "a jump back at 4"),
        (vec![CALL, 0, 2], "a call back at 4"),
        (vec![BACK, 0], "a return with no call at 4"),
        (
            vec![BOOL, 1, 1, SPREAD, 0, 1],
            "register 0 read before it is set",
        ),
        (vec![END], "a door that answered nothing"),
    ] {
        run_refuses(&test_door(2, &body), why);
    }
    // A door of one element asked of more.
    assert_eq!(
        run(
            &test_door(1, &[op::BOOL, 0, 1, op::RET, 0]),
            &mut Elements(2, Vec::new())
        ),
        Err(Stop::Broken("a door of one element asked of 2".into()))
    );
}

#[test]
fn a_list_the_kernel_would_not_translate_is_refused_by_its_translation() {
    use op::{CALL, JMP, T};
    for (body, why) in [
        (vec![CALL, 0], "no number at 6"),
        (vec![CALL, 0, -5], "a negative operand at 4"),
        (vec![99], "not an instruction: 99 at 4"),
        (
            vec![CALL, 0, 4],
            "a call at 4 to 4, not a subroutine after it",
        ),
        (vec![JMP, 2], "a jump at 4 to 2, outside what follows it"),
        (vec![JMP, -3], "a negative operand at 4"),
        (vec![T, 0, 0, 9], "not a name: 9"),
        (vec![op::ADMIT], "not an instruction of this door: 15 at 4"),
        (
            vec![op::UNDEC, 0],
            "not an instruction of this door: 16 at 4",
        ),
        (vec![op::END], "not an instruction of this door: 17 at 4"),
        // A subroutine (at 9, called twice, so a function) that calls itself.
        (
            vec![CALL, 0, 9, op::RET, 0, CALL, 0, 9, op::BACK, 0],
            "a call at 9 to 9, not a subroutine after it",
        ),
    ] {
        translate_refuses(&test_door(1, &body), why);
    }
    // A partition answers by `ADMIT`, `UNDEC` and `END`, never by `RET`.
    translate_refuses(
        &[VERSION, 0, 1, 1, op::RET, 0],
        "not an instruction of this door: 14 at 4",
    );
}

/// `MSET slot s` remembers R[s], whatever the instruction before it set.
#[test]
fn a_memo_remembers_the_register_it_names() {
    use op::{BOOL, MSET, RET};
    let list = test_door(2, &[BOOL, 0, 1, BOOL, 1, 0, MSET, 1, 0, RET, 0]);
    let mut host = Elements(1, Vec::new());
    assert!(run(&list, &mut host).is_ok());
    assert_eq!(host.1, vec![(1, true)]);
}
