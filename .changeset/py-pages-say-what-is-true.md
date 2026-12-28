---
'eess-py': patch
'@nielspeter/eess-md': patch
'@nielspeter/eess-gherkin': patch
'@nielspeter/eess-mermaid': patch
'@nielspeter/eess-crossvalidate': patch
---

eess-py's README says what an adopter of 1.0.0 needed and did not find: which command installs it in a project that uv keeps from a lock (`uv add --dev eess-py`, or `uv add --group test eess-py` where CI installs that group; the next `uv sync` removes what `uv pip install` put there), that `.rule()` takes `docs=` and where it is shown, that a glob takes alternatives in braces (`do_not_reside_in("app/{db,migrations}.py")`), what the line "the rule that looked at least" is for, and what a waiver with no reason and a waiver left over a clean line do. The package's code is unchanged. It is a `patch` and not `none` because the README is the page PyPI shows, and it is the page that misled the first adopter: with `none` it would stay up until something else shipped.

The Python packages say what "Beta" promises, where they said "in the making: what a rule says may still change": a fix can turn a run that was wrongly green red in any release, and each such change is named in the changelog; anything else that changes what a rule says is a major version. That is on the pages PyPI shows for `eess-py`, `eess-md`, `eess-gherkin`, `eess-mermaid` and `eess-crossvalidate`, and each one's summary line says "Beta". Nothing an npm consumer of the four `@nielspeter` packages can observe changes: the bump is for their Python pages.
