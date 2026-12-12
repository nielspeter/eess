//! The keys of eess-ts's violation objects, in order, as each of its constructors writes them
//! (finding 4496). The host builds a finding with exactly these keys, so what a test runner prints
//! of a failing check (vitest's `Serialized Error`) is eess-ts's. A key ending in `?` is written only
//! when the finding has a value for it; what the filters stamp on later is added after them
//! ([`eess_kernel::violation::add_key`]). A finding with no shape is in `createViolation`'s form.
//! Pinned by the recorded cases' `keys` (`tests/conformance.rs`).

/// A finding about a module, a call or a function written as a literal: `{ rule, element, file,
/// line, message, because }` (`createCallViolation`, `edgeViolation`, `exports.ts`,
/// `reverse-dependency.ts`, `body-analysis-function.ts`, `module-body` without a match), with the
/// `identity` a caller spreads on after it where it has one.
pub const SUBJECT: &[&str] = &[
    "rule",
    "element",
    "file",
    "line",
    "message",
    "because",
    "identity?",
];

/// [`SUBJECT`] with a remedy of its own spread on after it (`{ ...violation, suggestion }`: a
/// type-only edge that is not an `import`).
pub const SUBJECT_REMEDY: &[&str] = &[
    "rule",
    "element",
    "file",
    "line",
    "message",
    "because",
    "identity?",
    "suggestion",
];

/// `{ rule, element, file, line, identity, message, because }`: `importViolation` (an aliased
/// import), `dependOn`, and a slice's dependency or cycle edge (`slice.ts`).
pub const IDENTITY_FIRST: &[&str] = &[
    "rule", "element", "file", "line", "identity", "message", "because",
];

/// `{ rule, element, file, line, message, identity, because }`: a match in a module's body
/// (`body-analysis-module.ts`), and an inconsistent sibling; the module-body finding that a
/// required node is missing has no `identity`.
pub const IDENTITY_AFTER_MESSAGE: &[&str] = &[
    "rule",
    "element",
    "file",
    "line",
    "message",
    "identity?",
    "because",
];

/// `haveMaxExports`: `{ rule, element, file, line, message, because, identity, measured,
/// measuredUnit }`.
pub const MAX_EXPORTS: &[&str] = &[
    "rule",
    "element",
    "file",
    "line",
    "message",
    "because",
    "identity",
    "measured",
    "measuredUnit",
];

/// A duplicate body (`duplicate-report.ts`): `{ rule, element, file, line, relatedFiles, message,
/// identity, because }`.
pub const DUPLICATE: &[&str] = &[
    "rule",
    "element",
    "file",
    "line",
    "relatedFiles",
    "message",
    "identity",
    "because",
];

/// The rule's own configuration findings in `vacuity-diagnosis.ts` (a dead glob, an empty project,
/// a declaration contradicted, `.expectNonEmpty()` on `.notExist()`): `{ rule, ruleId, element,
/// file, line, message, suggestion, bypassFilters }`.
pub const VACUITY: &[&str] = &[
    "rule",
    "ruleId",
    "element",
    "file",
    "line",
    "message",
    "suggestion",
    "bypassFilters",
];

/// `walkExhaustedViolation` (`vacuity-diagnosis.ts`): as [`VACUITY`], with `because` before
/// `bypassFilters`.
pub const WALK_EXHAUSTED: &[&str] = &[
    "rule",
    "ruleId",
    "element",
    "file",
    "line",
    "message",
    "suggestion",
    "because",
    "bypassFilters",
];

/// `assertionLessFinding` (`vacuity-diagnosis.ts`): as [`VACUITY`], with `docs` before
/// `bypassFilters`.
pub const ASSERTS_NOTHING: &[&str] = &[
    "rule",
    "ruleId",
    "element",
    "file",
    "line",
    "message",
    "suggestion",
    "docs",
    "bypassFilters",
];

/// `RuleBuilder`'s finding for a rule over no subjects (`rule-builder.ts`), and an inert detector
/// (`inconsistent-siblings.ts`'s `inertViolation`): `{ rule, ruleId, element, file, line, message,
/// suggestion, because, bypassFilters }`.
pub const INERT: &[&str] = &[
    "rule",
    "ruleId",
    "element",
    "file",
    "line",
    "message",
    "suggestion",
    "because",
    "bypassFilters",
];

/// A finding with every member but `codeFrame`: a GraphQL schema condition
/// (`schema-conditions.ts`) and a correspondence finding (`correspondence-findings.ts`).
pub const NO_FRAME: &[&str] = &[
    "rule",
    "ruleId",
    "element",
    "file",
    "line",
    "message",
    "because",
    "suggestion",
    "docs",
];

/// A tsconfig finding (`tsconfig-builder.ts`): `{ rule, element, file, line, message, suggestion }`.
pub const TSCONFIG: &[&str] = &["rule", "element", "file", "line", "message", "suggestion"];

/// A slice rule's finding about the rule itself (`slice-discovery-message.ts`): `{ rule, ruleId,
/// element, file, line, message, because, suggestion, docs, bypassFilters }`.
pub const SLICE_META: &[&str] = &[
    "rule",
    "ruleId",
    "element",
    "file",
    "line",
    "message",
    "because",
    "suggestion",
    "docs",
    "bypassFilters",
];

/// A pair condition's finding (`cross-layer.ts`): `{ rule, element, file, line, message, because,
/// ruleId, suggestion, docs }`.
pub const CROSS_LAYER: &[&str] = &[
    "rule",
    "element",
    "file",
    "line",
    "message",
    "because",
    "ruleId",
    "suggestion",
    "docs",
];

/// A pair condition's finding about an empty layer (`cross-layer.ts`): `{ rule, element, file, line,
/// message, because, ruleId, suggestion, bypassFilters }`.
pub const CROSS_LAYER_EMPTY: &[&str] = &[
    "rule",
    "element",
    "file",
    "line",
    "message",
    "because",
    "ruleId",
    "suggestion",
    "bypassFilters",
];
