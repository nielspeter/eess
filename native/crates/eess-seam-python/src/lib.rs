//! eess's native engines for Python, as the extension `eess_binding._native` of the `eess-binding`
//! distribution: the loader, `python/eess_binding/__init__.py`, imports it and is what a caller
//! imports (plan 0686, task 46). The whole surface is the seam's: `judge(request) -> answer`,
//! `version()`, and an `Engine` handle that keeps loaded projects and corpora between requests.
//! Strings cross the boundary; nothing here reads them (finding 4150). Beside them, `Predicates`:
//! a caller's combinations, compiled by the kernel and run here with the caller's Python functions
//! called from Rust (ADR-025 amendment 3, option E).
//!
//! Every judging call releases the interpreter, so other Python threads run meanwhile (finding
//! 4162); the loader's `judge_async` is that call on a worker thread, for asyncio.
//!
//! `#[pyfunction]`, `#[pyclass]` and `#[pymodule]` generate the CPython glue, which is `unsafe` of
//! PyO3's, not ours.
use eess_seam::predicates::{Asked, Host, Ran, Stop, compile, run};
use pyo3::exceptions::{PyAttributeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyList, PyString, PyTuple};

/// One request on a fresh engine: nothing is kept. Other Python threads run meanwhile.
#[pyfunction]
fn judge(py: Python<'_>, request: &str) -> String {
    py.detach(|| eess_seam::judge(request))
}

/// `{"binding", "reads", "dialects", "unwinds", "planted"}`: what this library is and which plan
/// formats it reads.
#[pyfunction]
fn version() -> String {
    eess_seam::version()
}

/// Whether the library has started threads that stay: a process forked from this one has none of
/// them (bug 0887). It takes no lock, so it may be asked there.
#[pyfunction]
fn threads_started() -> bool {
    eess_seam::threads_started()
}

/// How many Python projects this process has read, on whichever handle: for eess-py's own tests of what one run
/// reads (bug 1083). Not part of what `eess_binding` offers.
#[pyfunction]
fn python_projects_read() -> u64 {
    eess_seam::python_projects_read()
}

/// A handle: projects and corpora stay loaded between its requests until `clear()` or collection.
/// Any Python thread may use it, and other Python threads run while it judges (finding 4154); a
/// call made while another judges waits for it, except where that one is inside a function of its
/// caller's: it is then judged on another handle, which reads the project a second time
/// ([`eess_seam::Handles`], which says what that costs and what it cannot do). The loader wraps it
/// to add `judge_async`.
///
/// The functions of `judge_with` and `judge_texts_with` run on the thread that asked, in its
/// context: one text in, one text out. What one raises is raised by the call as it was raised, and
/// the answer is dropped; an engine asks nothing after a call that was not answered.
///
/// `Engine(threads=n)` gives the handle a pool of its own of `n` threads (1 to the machine's cores;
/// any other number raises `ValueError`); left out, it judges in the library's pool of at most two
/// threads, shared by every handle (finding 4286).
#[pyclass(frozen, subclass)]
struct Engine {
    inner: eess_seam::Handles,
}

/// What the engine is told of a function that raised, or answered no text: the caller is given what
/// was raised, never an answer that holds this.
const RAISED: &str = "the caller's function raised";

impl Engine {
    /// A request whose functions are `host`'s.
    fn asking(
        &self,
        py: Python<'_>,
        request: &str,
        texts: Option<Vec<String>>,
        host: &Bound<'_, PyAny>,
    ) -> PyResult<String> {
        let host = host.as_unbound();
        let mut raised: Option<PyErr> = None;
        let mut asked = |call: String| {
            Python::attach(|py| answered_by(host.bind(py), call)).map_err(|error| {
                raised = Some(error);
                RAISED.to_owned()
            })
        };
        let answer = py.detach(|| self.inner.judge(request, texts, Some(&mut asked)));
        raised.map_or(Ok(answer), Err)
    }
}

/// What the caller's function answers `call` with: a text, or what it raised.
fn answered_by(host: &Bound<'_, PyAny>, call: String) -> PyResult<String> {
    let said = host.call1((call,))?;
    let said = said.cast::<PyString>().map_err(|_| {
        PyTypeError::new_err(format!(
            "a function the engine calls answers a text, and answered {}",
            said.get_type()
                .name()
                .map_or_else(|_| "something else".to_owned(), |name| name.to_string())
        ))
    })?;
    said.extract()
}

#[pymethods]
impl Engine {
    #[new]
    #[pyo3(signature = (threads = None))]
    fn new(threads: Option<i64>) -> PyResult<Self> {
        let inner = match threads {
            None => eess_seam::Engine::new(),
            Some(n) => eess_seam::Engine::with_threads(n).map_err(PyValueError::new_err)?,
        };
        Ok(Engine {
            inner: eess_seam::Handles::new(inner),
        })
    }

    /// How many threads the handle judges on.
    #[getter]
    fn threads(&self) -> usize {
        self.inner.threads()
    }

    fn judge(&self, py: Python<'_>, request: &str) -> String {
        py.detach(|| self.inner.judge(request, None, None))
    }

    /// `judge`, `host(text) -> text` called for each of the rule's functions.
    fn judge_with(
        &self,
        py: Python<'_>,
        request: &str,
        host: &Bound<'_, PyAny>,
    ) -> PyResult<String> {
        self.asking(py, request, None, host)
    }

    /// `judge`, the texts the request names (`{"$text": i}`) handed beside it.
    fn judge_texts(&self, py: Python<'_>, request: &str, texts: Vec<String>) -> String {
        py.detach(|| self.inner.judge(request, Some(texts), None))
    }

    /// `judge_with`, the texts handed as `judge_texts` takes them.
    fn judge_texts_with(
        &self,
        py: Python<'_>,
        request: &str,
        texts: Vec<String>,
        host: &Bound<'_, PyAny>,
    ) -> PyResult<String> {
        self.asking(py, request, Some(texts), host)
    }

    fn clear(&self, py: Python<'_>) {
        py.detach(|| self.inner.clear());
    }
}

/// A caller's combination (the trees its `and_()`, `or_()` and `not_()` made, as
/// `undecided::Program`'s numbers) compiled by the kernel for one door (ADR-025 amendment 3): 0
/// `partition`, 1 `membership` all, 2 `membership` any, 3 the root's `test`, 4 its `undecided`,
/// and 5 to 8 one hand-written predicate's (`eess_seam::predicates`); a program or door that is not
/// one raises `ValueError`; `matcher`: its leaves are matchers, called as functions. Compile it once per combination and
/// door, and `run` it on each call: the kernel runs its instruction list and calls the caller's
/// functions itself, reading each value with Python's operators (`bool()`, `len() > 0`,
/// `list.extend`, `is`). eess-py has no stock to match: the kernel's semantics are eess-py's.
#[pyclass(frozen)]
struct Predicates {
    list: Vec<i32>,
    door: Asked,
    matcher: bool,
}

#[pymethods]
impl Predicates {
    #[new]
    #[pyo3(signature = (program, door, matcher = false))]
    fn new(program: &Bound<'_, PyAny>, door: i32, matcher: bool) -> PyResult<Self> {
        let program: Vec<i32> = program.extract()?;
        let list = compile(&program, door).map_err(PyValueError::new_err)?;
        let door = Asked::of_number(door).map_err(PyValueError::new_err)?;
        Ok(Predicates {
            list,
            door,
            matcher,
        })
    }

    /// The door on `elements` (a partition's list of elements; any other door's one element):
    /// `leaves` the caller's predicates (or matchers) the program numbers, `slots` each `kleene`'s
    /// memo (an object whose `last` is `None` or `(element, membership)`, the element compared by
    /// identity), `refuse(causes)` the DSL's refusal, raised when it refuses. A partition answers
    /// `(admitted places, causes)`; any other door its value. What a caller's function raised is
    /// raised as it raised it.
    fn run<'py>(
        &self,
        py: Python<'py>,
        leaves: Vec<Bound<'py, PyAny>>,
        slots: Vec<Bound<'py, PyAny>>,
        elements: Bound<'py, PyAny>,
        refuse: Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let elements: Vec<Bound<'py, PyAny>> = if self.door == Asked::Partition {
            elements.try_iter()?.collect::<PyResult<_>>()?
        } else {
            vec![elements]
        };
        let mut host = PyHost {
            py,
            leaves,
            slots,
            elements,
            matcher: self.matcher,
            refuse,
        };
        match run(&self.list, &mut host) {
            Ok(Ran::Value(v)) => Ok(v),
            Ok(Ran::Partition {
                admitted,
                undecided,
            }) => Ok(
                PyTuple::new(py, [PyList::new(py, admitted)?.into_any(), undecided])?.into_any(),
            ),
            Err(Stop::Host(e)) => Err(e),
            Err(Stop::Broken(why)) => Err(PyValueError::new_err(why)),
        }
    }
}

/// The caller's functions and values, as the kernel's run of the list asks for them.
struct PyHost<'py> {
    py: Python<'py>,
    leaves: Vec<Bound<'py, PyAny>>,
    slots: Vec<Bound<'py, PyAny>>,
    elements: Vec<Bound<'py, PyAny>>,
    matcher: bool,
    refuse: Bound<'py, PyAny>,
}

impl<'py> PyHost<'py> {
    fn leaf(&self, leaf: usize) -> PyResult<&Bound<'py, PyAny>> {
        self.leaves
            .get(leaf)
            .ok_or_else(|| PyValueError::new_err(format!("no leaf {leaf}")))
    }

    fn element(&self, e: usize) -> PyResult<&Bound<'py, PyAny>> {
        self.elements
            .get(e)
            .ok_or_else(|| PyValueError::new_err(format!("no element {e}")))
    }

    fn slot(&self, slot: usize) -> PyResult<&Bound<'py, PyAny>> {
        self.slots
            .get(slot)
            .ok_or_else(|| PyValueError::new_err(format!("no memo slot {slot}")))
    }
}

impl<'py> Host for PyHost<'py> {
    type Value = Bound<'py, PyAny>;
    type Error = PyErr;

    /// The elements as they were collected when the door was asked: a Python list holds no hole, and
    /// eess-py's semantics are the kernel's (ADR-025 amendment 3).
    fn length(&mut self) -> PyResult<usize> {
        Ok(self.elements.len())
    }

    fn present(&mut self, e: usize) -> PyResult<bool> {
        Ok(e < self.elements.len())
    }

    /// `getattr(leaf, 'undecided', None)`, read at each call: `[]` when it is `None` or answers
    /// `None`.
    fn undecided(&mut self, leaf: usize, e: usize) -> PyResult<Self::Value> {
        let p = self.leaf(leaf)?;
        let f = match p.getattr("undecided") {
            Ok(f) => f,
            Err(err) if err.is_instance_of::<PyAttributeError>(self.py) => {
                self.py.None().into_bound(self.py)
            }
            Err(err) => return Err(err),
        };
        if f.is_none() {
            return Ok(PyList::empty(self.py).into_any());
        }
        let v = f.call1((self.element(e)?,))?;
        Ok(if v.is_none() {
            PyList::empty(self.py).into_any()
        } else {
            v
        })
    }

    /// `getattr(leaf, 'undecided', None)`, as it is.
    fn undecided_member(&mut self, leaf: usize) -> PyResult<Self::Value> {
        match self.leaf(leaf)?.getattr("undecided") {
            Ok(f) => Ok(f),
            Err(err) if err.is_instance_of::<PyAttributeError>(self.py) => {
                Ok(self.py.None().into_bound(self.py))
            }
            Err(err) => Err(err),
        }
    }

    fn test(&mut self, leaf: usize, e: usize) -> PyResult<Self::Value> {
        let (p, e) = (self.leaf(leaf)?, self.element(e)?);
        if self.matcher {
            p.call1((e,))
        } else {
            p.call_method1("test", (e,))
        }
    }

    fn list(&mut self) -> PyResult<Self::Value> {
        Ok(PyList::empty(self.py).into_any())
    }

    fn boolean(&mut self, b: bool) -> PyResult<Self::Value> {
        Ok(PyBool::new(self.py, b).to_owned().into_any())
    }

    fn truthy(&mut self, v: &Self::Value) -> PyResult<bool> {
        v.is_truthy()
    }

    fn is_boolean(&mut self, v: &Self::Value, b: bool) -> PyResult<bool> {
        Ok(v.is(PyBool::new(self.py, b)))
    }

    fn has_items(&mut self, v: &Self::Value) -> PyResult<bool> {
        Ok(v.len()? > 0)
    }

    fn spread(&mut self, into: &mut Self::Value, from: &Self::Value) -> PyResult<()> {
        into.call_method1("extend", (from,)).map(drop)
    }

    fn remembered(&mut self, slot: usize, e: usize) -> PyResult<Option<Self::Value>> {
        let last = self.slot(slot)?.getattr("last")?;
        if last.is_none() {
            return Ok(None);
        }
        let last = last.cast_into::<PyTuple>()?;
        Ok(if last.get_item(0)?.is(self.element(e)?) {
            Some(last.get_item(1)?)
        } else {
            None
        })
    }

    fn remember(&mut self, slot: usize, e: usize, v: &Self::Value) -> PyResult<()> {
        let last = PyTuple::new(self.py, [self.element(e)?.clone(), v.clone()])?;
        self.slot(slot)?.setattr("last", last)
    }

    fn refuse(&mut self, v: &Self::Value) -> PyResult<()> {
        self.refuse.call1((v,)).map(drop)
    }
}

/// The extension module, `eess_binding._native`: the loader is the package around it.
#[pymodule]
#[pyo3(name = "_native")]
fn eess_binding(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(judge, m)?)?;
    m.add_function(wrap_pyfunction!(version, m)?)?;
    m.add_function(wrap_pyfunction!(threads_started, m)?)?;
    m.add_function(wrap_pyfunction!(python_projects_read, m)?)?;
    m.add_class::<Engine>()?;
    m.add_class::<Predicates>()?;
    Ok(())
}
