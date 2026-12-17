//! The orders the roots can come in, and which of them can decide an answer. Which root comes first is the
//! runner's to say (pytest puts each test folder first in turn), and the host sends them in one order only,
//! so an answer that turns on it is not known.
use std::collections::BTreeSet;
use std::path::Path;
use std::rc::Rc;

use crate::project::normal;

use super::{Found, Resolver};

/// An order of the roots: these first, each by its index, then the others as they are given.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Order([Option<usize>; 3]);

impl Order {
    fn of(first: &[usize]) -> Order {
        let mut order = Order::default();
        for (slot, root) in order.0.iter_mut().zip(first) {
            *slot = Some(*root);
        }
        order
    }

    /// The order with this root first, by its index.
    pub(crate) fn led_by(root: usize) -> Order {
        Order::of(&[root])
    }

    /// The indices of `roots` roots, in this order.
    pub(super) fn over(self, roots: usize) -> impl Iterator<Item = usize> {
        let first = self.0.into_iter().flatten();
        first.chain((0..roots).filter(move |at| !self.0.contains(&Some(*at))))
    }
}

/// A module more than one root holds as a file of its own: what is found under its name is the first of
/// them's. A name under it is decided with it.
#[derive(Debug)]
pub(super) struct Question {
    name: String,
    roots: Vec<usize>,
}

impl Question {
    pub(super) fn name(&self) -> &str {
        &self.name
    }
}

/// Some orders of the roots, the one given first, and whether no other could answer otherwise.
pub(crate) struct Orders {
    pub orders: Vec<Order>,
    pub every: bool,
}

/// The most pairs of roots tried for two questions at once.
const MOST_PAIRS: usize = 256;

impl Resolver {
    /// What decides the module `name` among the roots, if their order does: the first of the names it starts
    /// with that more than one root holds as a module, no root holding one above it.
    pub(super) fn question(&self, name: &str) -> Option<Rc<Question>> {
        if let Some(question) = self.questions.borrow().get(name) {
            return question.clone();
        }
        let question = self.deciding(name).map(Rc::new);
        self.questions
            .borrow_mut()
            .insert(name.to_owned(), question.clone());
        question
    }

    fn deciding(&self, name: &str) -> Option<Question> {
        let mut folders: Vec<(usize, std::path::PathBuf)> = self
            .roots
            .iter()
            .enumerate()
            .map(|(at, root)| (at, root.path.clone()))
            .collect();
        let mut asked = String::new();
        for part in name.split('.') {
            if !asked.is_empty() {
                asked.push('.');
            }
            asked.push_str(part);
            let (mut files, mut inside) = (Vec::new(), Vec::new());
            for (at, folder) in folders {
                match self.search(part, std::iter::once((folder.as_path(), None))) {
                    Found::File { .. } => files.push(at),
                    Found::Namespace { portions } => {
                        inside.extend(portions.into_iter().map(|portion| (at, portion)));
                    }
                    _ => {}
                }
            }
            match files.len() {
                0 if inside.len() > 1 => folders = inside,
                0 | 1 => return None,
                _ => {
                    return Some(Question {
                        name: asked,
                        roots: files,
                    });
                }
            }
        }
        None
    }

    /// The root that is the folder Python puts first for `file`, by its index: the nearest over it that is no package, as
    /// pytest reads it; `None` where that is no root.
    pub(crate) fn root_first_for(&self, file: &Path) -> Option<usize> {
        let mut folders = file.parent()?.ancestors();
        let first = folders.find(|folder| !folder.join("__init__.py").is_file())?;
        let is_first = |at: &usize| normal(&self.roots[*at].path) == normal(first);
        (0..self.roots.len()).find(is_first)
    }

    /// Whether the root of that index answers each of the questions `asked`, so that no other root decides one where it
    /// comes first.
    pub(crate) fn decides(&self, root: usize, asked: &BTreeSet<String>) -> bool {
        let holds = |question: Rc<Question>| question.roots.contains(&root);
        asked
            .iter()
            .all(|name| self.question(name).is_none_or(holds))
    }

    /// The names more than one root holds of what was found since this was asked last.
    pub(crate) fn turned_on(&self) -> BTreeSet<String> {
        std::mem::take(&mut *self.turned_on.borrow_mut())
    }

    /// The orders of the roots that can decide what `name` is found as.
    pub(crate) fn orders_deciding(&self, name: &str) -> Vec<Order> {
        let asked = self.question(name).map(|question| question.name.clone());
        self.orders_over(None, &asked.into_iter().collect()).orders
    }

    /// The orders of the roots that can decide the modules `asked`, for the module `own`, which the root of
    /// that index holds. Each question is answered by whichever of its roots comes first, so an order is told
    /// by those: with one question, by each of its roots; with two, by each pair. A root that holds another
    /// module of `own`'s name never comes before `own`'s, so that one leads where it must.
    pub(crate) fn orders_over(
        &self,
        own: Option<(&str, usize)>,
        asked: &BTreeSet<String>,
    ) -> Orders {
        let shadowed = own.and_then(|(own, root)| Some((self.question(own)?, root)));
        let questions: Vec<Rc<Question>> = asked
            .iter()
            .filter(|name| {
                let of_own = shadowed.as_ref().is_some_and(|(own, _)| own.name == **name);
                !of_own
            })
            .filter_map(|name| self.question(name))
            .collect();
        let lead = shadowed.as_ref().map(|(_, root)| *root);
        let mut roots: BTreeSet<usize> = questions.iter().flat_map(|q| q.roots.clone()).collect();
        let mut orders = vec![Order::default()];
        let mut add = |first: &[usize]| {
            let order = Order::of(first);
            if !orders.contains(&order) {
                orders.push(order);
            }
        };
        if let Some((own, _)) = &shadowed {
            roots.extend(own.roots.iter().copied());
        }
        if roots.len() <= 3 {
            let each: Vec<usize> = roots.into_iter().collect();
            for a in &each {
                add(&[*a]);
                for b in each.iter().filter(|b| *b != a) {
                    add(&[*a, *b]);
                }
            }
            return Orders {
                orders,
                every: true,
            };
        }
        let mut add_led = |first: &[usize]| {
            add(first);
            // `own`'s root may hold what they decide too, so it is tried in each place among them.
            for at in lead.iter().flat_map(|_| 0..=first.len()) {
                let mut led = first.to_vec();
                led.splice(at..at, lead);
                add(&led);
            }
        };
        add_led(&[]);
        for root in questions.iter().flat_map(|question| &question.roots) {
            add_led(&[*root]);
        }
        let every = match questions.as_slice() {
            [] | [_] => true,
            [a, b] if a.roots.len() * b.roots.len() <= MOST_PAIRS => {
                for a in &a.roots {
                    for b in b.roots.iter().filter(|b| *b != a) {
                        add_led(&[*a, *b]);
                        add_led(&[*b, *a]);
                    }
                }
                true
            }
            _ => false,
        };
        Orders { orders, every }
    }

    /// Those of `orders` that load `file` as the module it is, for it runs as no other; every one for a file
    /// that is no module.
    pub(crate) fn that_load(&self, file: &Path, mut orders: Vec<Order>) -> Vec<Order> {
        if let Some((own, _)) = self.module_of(file) {
            orders.retain(|order| self.loads(&own, file, *order));
        }
        orders
    }

    /// Whether the module `own`, found in `order`, is the file `file`.
    fn loads(&self, own: &str, file: &Path, order: Order) -> bool {
        // An extension built beside its source hides it, and both are the module.
        let is = |path: &Path| {
            normal(path) == normal(file)
                || self
                    .source_beside(path)
                    .is_some_and(|source| normal(&source) == normal(file))
        };
        matches!(self.find_by_finders(own, order), Found::File { path, .. } if is(&path))
    }

    /// The module `file` is and the root it is read from, by its index.
    pub(crate) fn own(&self, file: &Path) -> Option<(String, usize)> {
        Some((self.module_of(file)?.0, self.root_of(file)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolve::{Environment, Root};
    use std::path::PathBuf;

    /// A resolver over five roots, each holding some of a few modules by the bits of `seed`.
    fn roots(seed: u64) -> (PathBuf, Resolver) {
        let dir =
            std::env::temp_dir().join(format!("eess-py-orders-{}-{seed}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let files = [
            "own.py",
            "one.py",
            "two/__init__.py",
            "two/in.py",
            "space/three.py",
        ];
        let mut bits = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let roots = (0..5).map(|at| {
            let root = dir.join(at.to_string());
            std::fs::create_dir_all(root.join("two")).unwrap();
            std::fs::create_dir_all(root.join("space")).unwrap();
            for file in files {
                bits = bits.rotate_left(7).wrapping_mul(0x2545_f491_4f6c_dd1d);
                if bits >> 63 == 1 {
                    std::fs::write(root.join(file), "").unwrap();
                }
            }
            Root {
                path: root,
                reason: "given".to_owned(),
            }
        });
        let roots = roots.collect();
        let resolver = Resolver::new(Environment::default(), roots, crate::PyVersion::Py312);
        (dir, resolver)
    }

    fn permutations(of: &[usize]) -> Vec<Vec<usize>> {
        if of.is_empty() {
            return vec![Vec::new()];
        }
        of.iter()
            .flat_map(|first| {
                let rest: Vec<usize> = of.iter().copied().filter(|at| at != first).collect();
                permutations(&rest).into_iter().map(move |mut rest| {
                    rest.insert(0, *first);
                    rest
                })
            })
            .collect()
    }

    /// The file each of `names` is under `first`, the first root that holds it being the one that answers.
    fn answers(dir: &Path, first: &[usize], names: &[&str]) -> Vec<Option<usize>> {
        let holds = |name: &str, at: &usize| dir.join(at.to_string()).join(name).is_file();
        names
            .iter()
            .map(|name| first.iter().copied().find(|at| holds(name, at)))
            .collect()
    }

    #[test]
    fn the_orders_tried_give_every_answer_that_all_orders_give() {
        let files = ["own.py", "one.py", "two/__init__.py", "space/three.py"];
        let (mut complete, mut cut) = (0, 0);
        for seed in 1..=60 {
            let (dir, resolver) = roots(seed);
            let every = permutations(&[0, 1, 2, 3, 4]);
            for asked in [
                vec![1],
                vec![2],
                vec![3],
                vec![1, 2],
                vec![2, 3],
                vec![1, 2, 3],
            ] {
                let names: BTreeSet<String> = asked
                    .iter()
                    .map(|at| ["own", "one", "two", "space.three"][*at].to_owned())
                    .collect();
                for own in (0..5).filter(|at| dir.join(at.to_string()).join("own.py").is_file()) {
                    let read: Vec<&str> = std::iter::once(0)
                        .chain(asked.iter().copied())
                        .map(|at| files[at])
                        .collect();
                    let of = |orders: Vec<Vec<usize>>| -> BTreeSet<Vec<Option<usize>>> {
                        let answers = orders.iter().map(|order| answers(&dir, order, &read));
                        answers.filter(|answer| answer[0] == Some(own)).collect()
                    };
                    let tried = resolver.orders_over(Some(("own", own)), &names);
                    let orders = tried.orders.iter().map(|order| order.over(5).collect());
                    let (tried_give, all_give) = (of(orders.collect()), of(every.clone()));
                    if tried.every {
                        complete += 1;
                        assert_eq!(tried_give, all_give, "seed {seed}, own {own}, {names:?}");
                    } else {
                        cut += 1;
                        assert!(tried_give.is_subset(&all_give));
                    }
                }
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
        assert!(complete > 500 && cut > 20, "{complete} complete, {cut} cut");
    }
}
