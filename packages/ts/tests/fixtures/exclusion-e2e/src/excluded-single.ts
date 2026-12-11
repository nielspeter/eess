// Fixture: the same forbidden call, sanctioned by an inline exclusion comment on
// the line directly above the call, where the function's finding is anchored (bug
// 0304, fixed in the native release: it was the function's own line). This is the
// exact regression case — notContain() builds its violation without stamping
// ruleId, so before the applyFilters fix (which stamps the rule's id onto un-tagged
// violations) this comment matched nothing and the rule still threw.
export function handler(): void {
  // eess-exclude test/no-forbidden-call: sanctioned for the e2e test
  forbiddenFn()
}
