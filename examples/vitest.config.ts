import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    // The cross-dialect family, plus the published-surface fixture.
    //
    // `public-surface.test.ts` earns its place for a reason the others do not:
    // its real assertion is that it COMPILES — `tsc -p examples/tsconfig.json`
    // reds if any type it names stops being reachable from a published entry
    // point, which is the one thing no runtime test can check, because
    // TypeScript erases types. Its runtime half additionally proves the value
    // exports resolve from the published specifier rather than from source.
    //
    // The other example files remain unrun on purpose — see bug 0222 for the
    // scope question, which this does not settle.
    // `md/*`: the document-shape examples, top level only; a nested one is a finding of
    // check:nonvacuity's load-bearing row, built from eess-md's public blocks only (plan 0458).
    // `api-contract.test.ts` runs the rule file beside it through `eess-ts check`.
    include: [
      'cross-dialect.*.test.ts',
      'api-contract.test.ts',
      'public-surface.test.ts',
      'md/*.test.ts',
    ],
  },
})
