---
'@nielspeter/eess-binding': none
'eess-py': none
---

What an import that nothing holds says to do now names the declaration, with its condition: "Install the package that
provides it in this environment, or correct the name, or declare it missing with .expect_missing("MySQLdb") where no
environment that runs these rules has it." Under `not_import(files(…))` it says to give the folder as a root or to forbid
the module by its name, and under `only_import(third_party())` to allow the name too. The declaration is not offered where
the environment holds none of what the project imports. `docs/python.md` has a section on declaring a package missing.
