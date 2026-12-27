# Bug 0898: a rule that names a method of a class passes over every object

## Status

- **State:** Fixed — 2026-12-23, on the branch `eess-py-method-names`: a name that an object has, and a name that a class does not
  have, is a finding of the rule, where the class's source says so.
- **Severity:** High. A false green, by the name of what the rule forbids, and nothing tells its author. It is on what people can already
  try.
- **Origin:** self-found · building task 105 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23
- **Scope:** eess-py's four steps that take a dotted name of a definition: `not_call`, `not_read`, `have_decorator`, and `call`, which is on
  a branch of its own and asks the same place.

## Symptom

```python
# app/run.py
import subprocess

process = subprocess.Popen(["a"])
process.wait()
print(process.pid)
```

```python
p = project(".")
calls(p).should().not_call("subprocess.Popen.wait").check()        # passes
references(p).should().not_read("subprocess.Popen.pid").check()    # passes
calls(p).should().not_call("subprocess.Popen.runn").check()        # passes: there is no such name
```

Each was accepted because `subprocess` has a `Popen`, and what lies under that was asked of nobody. The rule then looks for a call of
the dotted name `subprocess.Popen.wait`. Code writes `process.wait()`, and which class `process` is of is not read.

## How often

Python 3.12.15, its standard library, and 20 packages (requests, urllib3, httpx, aiohttp, flask, werkzeug, jinja2, django, fastapi,
starlette, pydantic, sqlalchemy, celery, redis, click, rich, attrs, pyyaml, pandas, numpy), each class asked of the interpreter:

| public names in the bodies of public classes | the standard library | the packages |
| -------------------------------------------- | -------------------- | ------------ |
| ordinary methods                             | 4,495                | 14,174       |
| properties                                   | 696                  | 3,104        |
| called through the class                     | 553                  | 1,510        |
| values and other descriptors                 | 856                  | 6,155        |

What people ask of such a rule: 284 public projects on GitHub whose `pyproject.toml` lists `banned-api` for Ruff name 551 things. **9 of
the 551 lie under a class, and each of the 9 is a class method** (`datetime.datetime.utcnow`, `pathlib.Path.home`, `pandas.Timestamp.now`,
…). None is a method of an object. Ruff does not find those either, so this says what people ask, not what they would like. It is why to read
which class an object is of was not weighed here.

## Root cause

`defined.rs`, the one place that says what is wrong with a name a rule asks for, asked a module for the first part of the name past it, and
no more: its own first words said that "what is in that, no module's source says". The source of a class does say it.

## Fix

**`classes.rs`** answers what a name under a class is, and `defined.rs` asks it for every step:

- **What an object has** is a finding: "this rule's target not_call('subprocess.Popen.wait') passes over every object:
  `subprocess.Popen.wait` is a method of `subprocess.Popen`'s objects, and eess-py does not follow which class an object is of". That is a method whose first parameter is `self`, a
  property, and an attribute: a slot, an annotation alone, and what a method sets (`self.pid = …`).
- **What a class does not have** is a finding, as it is for a module: "names nothing: the source of `subprocess.Popen` gives it no `runn`".
- **What is called through the class** is a name as before: a class method, a static method, a nested class, a value of the class, and a
  name with two underscores on each side (`Thread.__init__(self)` is how a class calls the one above it).
- **What the source does not say for certain** is accepted as before: a compiled class, a base that is not read, a decorator that nobody
  knows, a metaclass, a first parameter of another name, a name that an assignment gives, a class that its module hands to a function or
  puts in a list, and `__getattr__`. [Bug 0899](../0899-a-method-of-a-class-whose-source-does-not-say-it-is-still-accepted.md) has
  how much that is.

A name of a base is the class's, and the class is followed where the module takes it from.

**What to write instead** is the object, where a module binds it: `not_call("app.db.session.commit")` finds the call in every module, and
`have_decorator("app.web.app.route")` finds the functions. The finding says so. For an object that no module binds (a parameter, `self.session`)
eess-py has no rule, and the finding says that too.

`subprocess.Popen.wait(process)` was found before. The finding still goes against the name: of 320,582 calls through an attribute in the 20
packages, 246 are written so.

## Verification

- [x] `test_a_method_of_an_object_is_a_finding_for_the_rule_would_pass_over_each`, in `packages/py/tests/test_fail_closed.py`: each step, a
      method, a property, an attribute, an inherited method and a misspelt name, and no `.excluding()` takes the finding away. It was red
      before (no finding).
- [x] `test_the_object_that_a_finding_says_to_name_is_found_wherever_the_code_calls_it`: with the object's name written instead, the
      finding about the name goes, and the call is red.
- [x] `test_what_is_called_through_a_class_is_a_name_a_rule_may_ask_for`: `datetime.datetime.now`, `pathlib.Path.cwd`, `uuid.UUID`.
- [x] Each shape above, in `native/crates/eess-py-native/src/classes/tests.rs`, and a sabotage row for each branch that decides.
- [x] Nine rules and the remedy recorded in `native/conformance/cases/py-rules/remedies` on Python 3.12, 3.13, 3.14 and 3.15, over classes of the fixture's own
      (`objects/`). None is of the standard library: a recording has none of its source, so the engine would say nothing there. The first test above asks it of `subprocess.Popen`, through the public door.
- [x] Held against the interpreter, which knows what each name is: of 16,651 public names under the public classes of the
      standard library (Python 3.12.15), and of 26,631 under a fifth of those of the installed packages, none is refused that Python reads through the class. Of the
      standard library's 12,008 methods 9,244 are refused; what is left is
      [bug 0899](../0899-a-method-of-a-class-whose-source-does-not-say-it-is-still-accepted.md).
