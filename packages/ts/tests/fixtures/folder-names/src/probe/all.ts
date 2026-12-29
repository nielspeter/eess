import { thing as slug } from '../app/[slug]/thing.js'
import { thing as rest } from '../app/[...rest]/thing.js'
import { thing as opt } from '../app/[[...opt]]/thing.js'
import { thing as braces } from '../app/{a,b}/thing.js'
import { thing as photo } from '../app/(.)photo/thing.js'
import { thing as slot } from '../app/@slot/thing.js'
import { thing as one } from '../app/(.)[q]/thing.js'
import type { backend } from '../core/http/backend.js'

export const all: [
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  typeof backend | undefined,
] = [slug, rest, opt, braces, photo, slot, one, undefined]
