// @ts-expect-error -- the alias is this fixture's own (its tsconfig's `paths`); the package's program has none
import { staffLayout } from '@/app/(staff)/layout.js'

export const layout = staffLayout
