---
'@nielspeter/eess': major
---

`TerminalBuilder` and `RuleBuilder` are documented as no extension contract (ADR-025 clause 9). They stay exported, because eess's own dialects build on them, but a builder written outside eess that subclasses them is not supported, and their protected members, abstract methods and `RuleBuilder`'s `<T, P>` signature may change in any release without a breaking changeset. The kernel's tests that played such an outside dialect are removed with the contract. Nothing a rule built with eess's own builders reports changes.
