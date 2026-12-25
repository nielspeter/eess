---
'@nielspeter/eess': none
'@nielspeter/eess-md': none
'@nielspeter/eess-gherkin': none
'@nielspeter/eess-mermaid': none
'@nielspeter/eess-crossvalidate': none
'@nielspeter/eess-binding': none
'eess-py': none
---

How the Python packages are built, checked and released (plan 0686, tasks 66 to 69, 89 and 90). `wheels.py` builds the
wheel of every Python distribution (`eess`, `eess-md`, `eess-gherkin`, `eess-mermaid`, `eess-py`, `eess-crossvalidate`),
each refused where its manifest says another version than its `package.json`, and each but eess-py, which had one, now
with the page PyPI shows of it. The platform jobs build the fallback wheel too and install eess-py from the files alone
on Python 3.12 and 3.15; a job on an image without Node judges a rule of every dialect, written in Python; and a tag's
`publish-pypi` job holds the folder it uploads to be the release (`wheels.py --release`) and uploads by trusted
publishing; `publish-testpypi.yml`, started by hand, rehearses it against TestPyPI. Nothing changes for TypeScript, no Node library changes, and nothing is published until a release tag.
