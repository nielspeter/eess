//! The least answers of questions that turn on one another, some of them on themselves (plan 0686, task 93; spike 0759).
//!
//! An answer only ever grows, so a question that is asked again while it is being answered is given what is known of it so
//! far, and whoever was given less than its last answer is asked again. Nothing is kept until nothing changes: an answer kept
//! sooner would turn on which question was asked first. What waits is a list and not the stack, for a source can write a
//! chain of any length.
use std::collections::{BTreeSet, HashMap};
use std::hash::Hash;

/// Questions that are answered from the answers to others.
pub(crate) trait Questions {
    type Question: Clone + Eq + Hash;
    /// What grows; `default()` is what is known of a question before it is asked.
    type Answer: Clone + Default + PartialEq;

    /// The answer to a question that was settled before.
    fn kept(&self, question: &Self::Question) -> Option<Self::Answer>;

    /// The answer to `question`, from what is known of the others it turns on, each asked of `known`.
    fn answer(
        &self,
        question: &Self::Question,
        known: &mut dyn FnMut(&Self::Question) -> Self::Answer,
    ) -> Self::Answer;

    /// Keeps an answer that nothing changes any more.
    fn keep(&self, question: Self::Question, answer: Self::Answer);

    /// Whether `new` holds all that `old` does: an answer may only grow, or which question is asked first could change what
    /// is kept. Asked of every change in a build with debug assertions, so that each test holds the claim; a build without them
    /// has no such check, and so none of this code.
    #[cfg(debug_assertions)]
    fn grows(old: &Self::Answer, new: &Self::Answer) -> bool;
}

/// One question that is not settled.
struct Open<Q: Questions + ?Sized> {
    question: Q::Question,
    answer: Q::Answer,
    /// The questions that were given its answer.
    asked_by: BTreeSet<usize>,
    waits: bool,
}

/// The answer to `question`, with every other that it turns on settled and kept.
pub(crate) fn settle<Q: Questions + ?Sized>(questions: &Q, question: &Q::Question) -> Q::Answer {
    if let Some(kept) = questions.kept(question) {
        return kept;
    }
    let mut open: Vec<Open<Q>> = Vec::new();
    let mut places: HashMap<Q::Question, usize> = HashMap::new();
    let mut waiting = Vec::new();
    let mut place_of = |question: &Q::Question, open: &mut Vec<Open<Q>>, new: &mut Vec<usize>| {
        *places.entry(question.clone()).or_insert_with(|| {
            open.push(Open {
                question: question.clone(),
                answer: Q::Answer::default(),
                asked_by: BTreeSet::new(),
                waits: true,
            });
            new.push(open.len() - 1);
            open.len() - 1
        })
    };
    let first = place_of(question, &mut open, &mut waiting);
    while let Some(at) = waiting.pop()
        && let Some(asked) = open.get_mut(at)
    {
        let mut new = Vec::new();
        asked.waits = false;
        let question = asked.question.clone();
        let answer = questions.answer(&question, &mut |other| {
            if let Some(kept) = questions.kept(other) {
                return kept;
            }
            let other = place_of(other, &mut open, &mut new);
            open.get_mut(other)
                .map_or_else(Q::Answer::default, |other| {
                    other.asked_by.insert(at);
                    other.answer.clone()
                })
        });
        let mut again = BTreeSet::new();
        if let Some(asked) = open.get_mut(at) {
            if asked.answer != answer {
                #[cfg(debug_assertions)]
                debug_assert!(Q::grows(&asked.answer, &answer), "an answer that shrank");
                asked.answer = answer;
                again.clone_from(&asked.asked_by);
            }
            // It waits for what it asked for the first time, and for all of that at once.
            if !new.is_empty() {
                asked.waits = true;
                waiting.push(at);
            }
        }
        for by in again {
            if let Some(by_it) = open.get_mut(by).filter(|open| !open.waits) {
                by_it.waits = true;
                waiting.push(by);
            }
        }
        waiting.extend(new);
    }
    let answer = open.get(first).map(|open| open.answer.clone());
    for settled in open {
        questions.keep(settled.question, settled.answer);
    }
    answer.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::{BTreeMap, BTreeSet, HashMap};

    use super::{Questions, settle};

    /// Which letters each of some numbers reaches: its own, and those of the numbers it leads to.
    struct Reached {
        leads: BTreeMap<u32, Vec<u32>>,
        kept: RefCell<HashMap<u32, BTreeSet<u32>>>,
        answered: RefCell<usize>,
    }

    impl Reached {
        fn of(leads: &[(u32, &[u32])]) -> Self {
            Reached {
                leads: leads.iter().map(|(at, to)| (*at, to.to_vec())).collect(),
                kept: RefCell::default(),
                answered: RefCell::default(),
            }
        }
    }

    impl Questions for Reached {
        type Question = u32;
        type Answer = BTreeSet<u32>;

        fn kept(&self, at: &u32) -> Option<BTreeSet<u32>> {
            self.kept.borrow().get(at).cloned()
        }

        fn answer(&self, at: &u32, known: &mut dyn FnMut(&u32) -> BTreeSet<u32>) -> BTreeSet<u32> {
            *self.answered.borrow_mut() += 1;
            let mut all = BTreeSet::from([*at]);
            for to in self.leads.get(at).into_iter().flatten() {
                all.extend(known(to));
            }
            all
        }

        fn keep(&self, at: u32, answer: BTreeSet<u32>) {
            self.kept.borrow_mut().insert(at, answer);
        }

        #[cfg(debug_assertions)]
        fn grows(old: &BTreeSet<u32>, new: &BTreeSet<u32>) -> bool {
            old.is_subset(new)
        }
    }

    #[test]
    fn questions_that_turn_on_each_other_have_one_answer_whichever_is_asked_first() {
        // Two circles that share a number, and a way out of one of them.
        let leads: [(u32, &[u32]); 6] = [
            (0, &[1]),
            (1, &[2]),
            (2, &[0, 3]),
            (3, &[4]),
            (4, &[2, 5]),
            (5, &[]),
        ];
        let all: BTreeSet<u32> = (0..6).collect();
        for first in 0..5 {
            let reached = Reached::of(&leads);
            assert_eq!(settle(&reached, &first), all, "asked of {first}");
            // Each that was settled on the way has the answer that it has where it is asked itself.
            for at in 0..5 {
                assert_eq!(settle(&reached, &at), all, "{at}, after {first}");
            }
            assert_eq!(settle(&reached, &5), BTreeSet::from([5]));
        }
    }

    #[test]
    fn a_question_is_answered_twice_however_many_it_leads_to() {
        let leads: Vec<(u32, Vec<u32>)> = (0..1_000)
            .map(|at| (at, vec![at + 2_000, at + 1]))
            .collect();
        let leads: Vec<(u32, &[u32])> = leads.iter().map(|(at, to)| (*at, &**to)).collect();
        let reached = Reached::of(&leads);
        assert_eq!(settle(&reached, &0).len(), 2_001);
        // Each that leads on, before what it leads to is known and after; and each that leads nowhere.
        assert_eq!(*reached.answered.borrow(), 2 * 1_000 + 1_001);
    }

    #[test]
    fn what_is_settled_is_not_answered_again() {
        let reached = Reached::of(&[(0, &[1]), (1, &[0])]);
        settle(&reached, &0);
        let answered = *reached.answered.borrow();
        settle(&reached, &1);
        assert_eq!(*reached.answered.borrow(), answered);
    }
}
