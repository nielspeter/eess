//! What is Python and no `.py` file (bug 0931). eess-py reads `.py` files: nothing imports the others by the path importlib's
//! finders search, and a notebook or a Cython source is no text Python compiles. So none of them is judged, and each is named
//! among what the walk left out, for a rule is green over code it did not read. A file whose name tells nothing and that cannot
//! be read is named with them: that it holds no Python is not known.
use std::path::Path;

use crate::disk::Reading;

/// How much of a file with no suffix is read for its first line: what the kernel of Linux reads of a `#!` line.
const FIRST_LINE: u64 = 256;

/// What a file is that holds Python and is no `.py` file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unread {
    Notebook,
    Cython,
    Pyw,
    /// A file whose name has no suffix, and whose first line is a `#!` line that names Python.
    Script,
    /// A file whose name has no suffix and that cannot be read: it may be such a script.
    Closed,
}

/// Each of them, in the order a note says them.
pub(crate) const KINDS: [Unread; 5] = [
    Unread::Notebook,
    Unread::Cython,
    Unread::Pyw,
    Unread::Script,
    Unread::Closed,
];

impl Unread {
    /// What the file at `path`, from the project's `root`, is, where it holds Python and is no `.py` file. Known by its name
    /// alone, but for a name with no suffix, whose first line is read.
    pub(crate) fn of(reading: &Reading, root: &Path, path: &str) -> Option<Unread> {
        let name = path.rsplit('/').next().unwrap_or(path);
        match name.rsplit_once('.') {
            Some((_, "ipynb")) => Some(Unread::Notebook),
            Some((_, "pyx")) => Some(Unread::Cython),
            Some((_, "pyw")) => Some(Unread::Pyw),
            Some(_) => None,
            None => Unread::beginning(reading.begins(&root.join(path), FIRST_LINE).as_deref()),
        }
    }

    /// What a file whose name has no suffix is, by what it `begins` with, `None` where that cannot be read.
    fn beginning(begins: Option<&[u8]>) -> Option<Unread> {
        match begins {
            Some(begins) => names_python(begins).then_some(Unread::Script),
            None => Some(Unread::Closed),
        }
    }

    /// `count` of them, in words.
    pub(crate) fn counted(self, count: usize) -> String {
        let (one, many) = match self {
            Unread::Notebook => ("notebook", "notebooks"),
            Unread::Cython => ("Cython source", "Cython sources"),
            Unread::Pyw => ("`.pyw` file", "`.pyw` files"),
            Unread::Script => (
                "script whose first line names Python",
                "scripts whose first line names Python",
            ),
            Unread::Closed => (
                "file with no suffix that cannot be read",
                "files with no suffix that cannot be read",
            ),
        };
        format!("{count} {}", if count == 1 { one } else { many })
    }

    /// One of them, in words.
    pub(crate) fn one(self) -> &'static str {
        match self {
            Unread::Notebook => "a notebook",
            Unread::Cython => "a Cython source",
            Unread::Pyw => "a `.pyw` file",
            Unread::Script => "a script whose first line names Python",
            Unread::Closed => "a file with no suffix that cannot be read",
        }
    }

    /// Why one of them is left out, as `leftOut` says it.
    pub(crate) fn reason(self) -> String {
        format!("{}: eess-py reads only `.py` files", self.one())
    }
}

/// Whether what a file `begins` with is a `#!` line that names Python: `#!/usr/bin/env python3`, `#!/usr/bin/python -I`.
fn names_python(begins: &[u8]) -> bool {
    let line = begins.split(|byte| *byte == b'\n').next();
    let program = line.and_then(|line| line.strip_prefix(b"#!"));
    program.is_some_and(|program| program.windows(6).any(|part| part == b"python"))
}

#[cfg(test)]
mod tests {
    use super::{Unread, names_python};

    #[test]
    fn a_first_line_names_python_after_its_mark() {
        let does: [&[u8]; 4] = [
            b"#!/usr/bin/env python3\nimport os\n",
            b"#! /usr/bin/python2.7 -E",
            b"#!/usr/bin/env -S python3 -I\r\n",
            b"#!/opt/venv/bin/python",
        ];
        for begins in does {
            assert!(names_python(begins), "{begins:?}");
        }
        let does_not: [&[u8]; 5] = [
            b"",
            b"#!/bin/sh\nexec python3 app.py\n",
            b"python\n",
            b"# python\n",
            b"\n#!/usr/bin/env python3\n",
        ];
        for begins in does_not {
            assert!(!names_python(begins), "{begins:?}");
        }
    }

    /// Asked of the bytes, and so whoever runs the tests: the superuser reads a file of any mode.
    #[test]
    fn a_file_that_cannot_be_read_is_not_known_to_hold_no_python() {
        assert_eq!(Unread::beginning(None), Some(Unread::Closed));
        assert_eq!(
            Unread::beginning(Some(b"#!/usr/bin/python3")),
            Some(Unread::Script)
        );
        assert_eq!(Unread::beginning(Some(b"")), None);
    }
}
