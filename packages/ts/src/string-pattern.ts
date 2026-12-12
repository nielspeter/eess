/**
 * A string pattern a rule takes (`haveNameMatching('…')`, `haveReturnType('…')`,
 * `withArgMatching(i, '…')`), made a `RegExp` where eess-ts makes it: a pattern JavaScript refuses
 * throws its own `SyntaxError` at the call that takes it, as stock's `new RegExp(pattern)` throws
 * it (finding 5656), so a rule file that holds one fails to load with stock's words. The engine
 * matches with the pattern; nothing here matches or judges.
 */
export function refusedAsJavaScriptRefuses(pattern: RegExp | string): void {
  if (typeof pattern === 'string') void new RegExp(pattern)
}
