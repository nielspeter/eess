---
'@nielspeter/eess': major
'@nielspeter/eess-ts': major
'@nielspeter/eess-md': major
'@nielspeter/eess-mermaid': major
'@nielspeter/eess-crossvalidate': major
'@nielspeter/eess-gherkin': major
---

**Breaking:** legacy names and compatibility copies are removed. None of them did anything the form
named below does not:

- **@nielspeter/eess-ts:** `/presets` no longer re-exports the kernel's preset seam. Import
  `dispatchRule`, `finishPreset`, `validateOverrides` and the types `PresetReportOptions`,
  `ReportMode`, `CollectResult`, `RuleSeverity`, `PresetBaseOptions` and `PresetDelivery` from
  `@nielspeter/eess-ts`; the presets themselves stay on `@nielspeter/eess-ts/presets`.
- **@nielspeter/eess-md:** the type `TableRowContext` is removed; write `MdRow`, which it was.
  `/internal` no longer exports `unterminatedFence`, `SetAside` or `ParseMemoStats`.
- **@nielspeter/eess-mermaid:**
  - `fromDiagram()` and its types `BridgeOptions`, `BridgeOutput`, `BridgeRule`,
    `BridgeRuleAllowedEdge`, `BridgeRuleForbiddenEdge` and `BridgeRuleInheritance` are removed. Bind
    a diagram to code with eess-crossvalidate's `diagramMatchesCode`.
  - `MermaidUnitParseError` is `MermaidParseError`, and its message starts
    `eess-mermaid parse failed:` where it started `MermaidUnit parse failed:` (so do the findings
    that quote it, in eess-mermaid and eess-crossvalidate). It is exported from the root only.
  - The command line no longer looks for `mermaidunit.config.ts` or `mermaidunit.config.js`; name
    the file `eess-mermaid.config.ts` or `eess-mermaid.config.js`.
- **@nielspeter/eess:** `/internal` no longer exports 14 names nothing in the family imports
  (`commentSuppressionNotice`, `suppressionNotice`, `SharedCliConfig`, `assertHomogeneous`, `kleene`,
  `negatedTest`, `negatedTwoValued`, `combinedTest`, `matcherOf`, `Door`, `nativeFiltered`,
  `nativeExecuted`, `NativeRunState`, `NativeFilterContext`), nor the 41 helpers the TypeScript
  engine shared through it, whose work the native kernel now does: `activeNotice`, `assertionLessViolation`, `bold`, `commentSuppressions`, `countDeclaredGlobs`, `cyan`, `dim`, `disambiguateIdentities`, `discoverIdentityRoot`, `discoverNamedRepository`, `escapeGitHub`, `evaluateConditions`, `globTextFault`, `gray`, `hashViolation`, `identityCollisions`, `isAnchored`, `isFaultPosition`, `isProjectRelative`, `isSilent`, `marksAssertsCardinality`, `normalizeIdentityText`, `notExistCondition`, `pathSuffixIndex`, `portableSubjectOf`, `portableTokens`, `recordCommentSuppression`, `recordEdgeCoverage`, `red`, `remedyRepeatsMessage`, `repoRelativeCorrection`, `resetDiffDisclosureForTests`, `resetIdentityCollisions`, `severityFor`, `toPortablePath`, `toPosix`, `undecidedViolations`, `uniqueByCondition`, `UNSUPPRESSABLE_MECHANISMS`, `walkFiles` and `yellow`.
- **@nielspeter/eess-crossvalidate:** a diagram that does not parse is reported with the new
  message above.
- **@nielspeter/eess-crossvalidate** and **@nielspeter/eess-gherkin** ship these breaks to whoever
  installs them, through their dependencies on the packages above.

To migrate: a rule file or tool that imports one of them fails to load or compile, naming it;
change the import or the name as above. Verdicts do not change.
