"""Rules over this repository's documents, feature files and diagram, written in Python: eess-md, eess-gherkin,
eess-mermaid and eess-crossvalidate judging from Python alone, with no Node (ADR-027). `arch_rules.py` is the
same for eess-py. From the repository's root, where the dialects are installed: `eess check corpus_rules.py`."""

from eess_crossvalidate import scenario_citations_resolve
from eess_gherkin import features, scenarios
from eess_md import corpus, docs
from eess_mermaid import classes, diagram

specs = features(roots=["**/*.feature"], cwd="packages/crossvalidate/specs")

# eess-crossvalidate judges as it is called: a story that cites a scenario no feature file has stops this file.
scenario_citations_resolve(corpus(roots=["docs/crossvalidate.md"]), specs)

RULES = [
    docs(corpus(roots=["adr/**"]))
    .should().have_section("Enforcement", depth=2)
    .rule(
        id="adr/enforcement-section",
        because="every ADR ends with the table that says what checks each of its clauses (CLAUDE.md, the Enforcement table)",
        suggestion="add `## Enforcement` with a row for each clause: Clause, Tier, Mechanism, Status",
    ),
    scenarios(specs)
    .should().have_unique_titles()
    .rule(
        id="specs/unique-titles",
        because="a test cites a scenario by its title, so two of one title cannot be told apart",
        suggestion="give each scenario a title of its own",
    ),
    classes(diagram("docs/architecture.mmd"))
    .should().have_stereotype("kernel")
    .rule(
        id="diagram/kernel-stereotype",
        because="the architecture diagram depicts kernel classes only (plan 0060 charter)",
        suggestion="mark the class `<<kernel>>`, or draw it in a diagram of its own",
    ),
]
