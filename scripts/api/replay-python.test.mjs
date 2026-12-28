// The case replay in Python (plan 0686, task 82): every plan recorded of a dialect Python has builders for, but those
// counted here with why, written as a Python author would, makes the same plan (`replay-law.mjs`). It needs an interpreter
// with eess's packages for Python installed, named by `EESS_PYTHON`: `node --test scripts/api/replay-python.test.mjs`.
import { holds } from './replay-law.mjs'
import { python } from './replay-python.mjs'

holds(
  python,
  new Map([
    [
      'eess-md',
      {
        plans: 1_459,
        corpora: 1_154,
        // Refused by the types of Python's builder, where TypeScript's compiler refuses them and the engine did as well.
        typed: 23,
        refused: 38,
        left: {
          // Python's own.
          'a predicate that says more than what it tests, which only TypeScript writes': 18,
          // A recorded `select()`: offered since plan 1075. Its filters are written and sent, and not compared here (plan 1062, group I).
          "a selection, whose `select` is no step of Python's: the filters before it are not replayed": 8,
          "a call Python's builders leave out, each with why (`python-layout.mjs`)": 41,
          "steps in an order that Python's stages do not have": 8,
          // No author writes these, in any language.
          "a list of the test's own class, which a plan writes as an empty one": 1,
          'a function that reads what only its test holds, asked as it was written': 1,
          'a predicate asked of an element, which its plan does not hold': 1,
          'a value that is `undefined`, which its refusal names': 1,
          'a corpus the test built by hand': 1,
          'a function of eess that no entry point exports': 3,
          'an object that is no data': 1,
        },
      },
    ],
    ['eess-gherkin', { plans: 14, corpora: 0, refused: 0, left: {} }],
    ['eess-mermaid', { plans: 30, corpora: 0, refused: 0, left: {} }],
  ]),
)
