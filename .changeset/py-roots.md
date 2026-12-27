---
'eess-py': none
---

eess-py derives a project's source roots, each with its reason (plan 0686, tasks 50 and 51; ADR-026
clause 2): what its build backend's editable install puts on the path, for the project and each
member of a uv workspace, and what pytest puts there in each run of it, a workspace's members each a
run of their own. Nothing is published.
