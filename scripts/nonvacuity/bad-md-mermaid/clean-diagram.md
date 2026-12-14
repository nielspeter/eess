# NON-VACUITY FIXTURE

The clean-direction control for the `md↔mermaid` gate — see
`scripts/nonvacuity/bad-md-mermaid.mjs`. `docs/architecture.mmd`'s real
content, embedded verbatim, so a gate stuck permanently red cannot pass for a
working diagram either. This is a **third** hand-maintained copy of the kernel
diagram (alongside the standalone `.mmd` and `docs/architecture.md`'s embed) —
same no-automated-sync caveat applies.

```mermaid
classDiagram
class RuleBuilder {
  <<kernel>>
  +that()
  +should()
  +check()
  +violations()
}

class TerminalBuilder {
  <<kernel>>
  +check()
  +warn()
  +violations()
}

class CorrespondenceBuilder {
  <<kernel>>
  +should()
  +beComplete()
  +preserveRelations()
}

class Baseline {
  <<kernel>>
}

class DiffFilter {
  <<kernel>>
}

class ArchRuleError {
  <<kernel>>
}

class ArchConfigError {
  <<kernel>>
}

class RunScheduler {
  <<kernel>>
}

%% The family's one mechanism for answers the engine computed and a dialect keeps with what they are
%% about (packages/core/src/kept-answers.ts, bug 0698).
class KeptAnswers {
  <<kernel>>
}

class NativeSignalError {
  <<kernel>>
}

class NativeFaultError {
  <<kernel>>
}

class NativeNodeError {
  <<kernel>>
}

class NativeHostError {
  <<kernel>>
}

TerminalBuilder <|-- CorrespondenceBuilder
RuleBuilder ..> ArchRuleError : throws
TerminalBuilder ..> ArchRuleError : throws
RuleBuilder ..> ArchConfigError : throws
```
