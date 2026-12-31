// eess-exclude demo/no-forbidden: out of reach — this covers the NEXT line only,
// and the finding is further down, so it waives nothing (bug 0255), on purpose: ADR-028.

export function forbiddenFn(): void {}

export function usesForbidden(): void {
  forbiddenFn()
}
