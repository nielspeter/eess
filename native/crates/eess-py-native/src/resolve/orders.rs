//! The orders the roots can come in, and which of them can decide an answer. Which root comes first is the
//! runner's to say (pytest puts each test folder first in turn), and the host sends them in one order only,
//! so an answer that turns on it is not known.
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use crate::project::normal;

use super::{Found, Resolver, first_name};

/// An order of the roots: these first, each by its index, then the others as they are given.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Order([Option<usize>; 3]);

impl Order {
    fn of(first: &[usize]) -> Order {
        let mut order = Order::default();
        for (slot, root) in order.0.iter_mut().zip(first) {
            *slot = Some(*root);
        }
        order
    }

    /// The first of this order, then `roots`, each by its index.
    pub(super) fn over(self, roots: &BTreeSet<usize>) -> impl Iterator<Item = usize> {
        let first = self.0.into_iter().flatten();
        let others = roots.iter().copied();
        first.chain(others.filter(move |at| !self.0.contains(&Some(*at))))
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
    pub(super) fn question(&self, name: &str) -> Option<Arc<Question>> {
        if let Some(question) = self.questions.borrow().get(name) {
            return question.clone();
        }
        let question = self.deciding(name).map(Arc::new);
        self.questions
            .borrow_mut()
            .insert(name.to_owned(), question.clone());
        question
    }

    fn deciding(&self, name: &str) -> Option<Question> {
        let mut folders: Vec<(usize, std::path::PathBuf)> = self
            .roots_with(&first_name(name))
            .into_iter()
            .filter_map(|at| Some((at, self.roots.get(at)?.path.clone())))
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
        let questions: Vec<Arc<Question>> = asked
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
        let reading = std::sync::Arc::new(crate::disk::Reading::new());
        let resolver = Resolver::new(
            reading,
            Environment::default(),
            roots,
            crate::PyVersion::Py312,
        );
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

    /// Bug 0934: a top-level name is looked for in the roots where a finder could find it, by a folder of the name or a file of the
    /// name and a loader's suffix, which need not begin with a dot (`_d.pyd`, of a debug build on Windows); and in a root that
    /// is no folder, where Python looks inside an archive: a search that comes to it first is declined, wherever else the name
    /// is. What says so weighs with what the resolver keeps.
    #[test]
    fn a_name_is_looked_for_in_each_root_that_could_answer_and_in_no_other() {
        let dir = std::env::temp_dir().join(format!("eess-py-roots-with-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = |at: &str| dir.join(at);
        let folders = [
            "none",
            "file",
            "space/one",
            "package/one",
            "beside",
            "debug",
        ];
        for folder in folders {
            std::fs::create_dir_all(root(folder)).unwrap();
        }
        let files = [
            "none/other.py",
            "file/one.py",
            "package/one/__init__.py",
            "beside/one.txt",
            "debug/one_d.pyd",
            "archive",
        ];
        for file in files {
            std::fs::write(root(file), "").unwrap();
        }
        let given = [
            "none", "file", "space", "package", "beside", "debug", "archive",
        ];
        let roots = given.map(|at| Root {
            path: root(at),
            reason: "given".to_owned(),
        });
        let environment = Environment {
            extension_suffixes: vec!["_d.pyd".to_owned()],
            ..Environment::default()
        };
        let resolver = Resolver::new(
            std::sync::Arc::new(crate::disk::Reading::new()),
            environment,
            roots.to_vec(),
            crate::PyVersion::Py312,
        );
        let weighed = resolver.weight();
        let looked_in: Vec<usize> = resolver.roots_with("one").into_iter().collect();
        let weighs = resolver.weight() - weighed;
        let found = |first: &[usize]| match resolver.find_by_finders("one", Order::of(first)) {
            Found::File { path, .. } => path.strip_prefix(&dir).unwrap().display().to_string(),
            found => format!("{found:?}"),
        };
        let answers = [&[][..], &[2], &[3], &[4], &[5], &[2, 3], &[6]].map(found);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(looked_in, [1, 2, 3, 5, 6]);
        let [_, file, package, _, debug, _] = files;
        assert_eq!(answers[..6], [file, file, package, file, debug, package]);
        assert!(answers[6].contains("ZipPathEntry"), "{answers:?}");
        assert_eq!(weighs, 2 * crate::resolve::KEPT_ANSWER, "`one` and `other`");
    }

    /// Bug 0934: the root a file is of is the longest root over it, whatever entry of the interpreter's path lies between the
    /// two, as an editable install's does; its module is named from there.
    #[test]
    fn the_root_a_file_is_of_is_the_longest_root_and_no_entry_of_the_path() {
        let roots = ["/p", "/p/libs"].map(|at| Root {
            path: at.into(),
            reason: "given".to_owned(),
        });
        let environment = Environment {
            sys_path: vec!["/p/libs/inner".into()],
            ..Environment::default()
        };
        let resolver = Resolver::new(
            std::sync::Arc::new(crate::disk::Reading::new()),
            environment,
            roots.to_vec(),
            crate::PyVersion::Py312,
        );
        let own = |file: &str| resolver.own(file.as_ref());
        assert_eq!(own("/p/libs/inner/a.py"), Some(("inner.a".to_owned(), 1)));
        assert_eq!(own("/p/a.py"), Some(("a".to_owned(), 0)));
        assert_eq!(own("/q/a.py"), None);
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
                    let orders = tried
                        .orders
                        .iter()
                        .map(|order| order.over(&(0..5).collect()).collect());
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
