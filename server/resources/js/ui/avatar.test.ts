import { expect, test } from 'vitest'
import { initialsOf } from './Avatar'

test.each([
  ["Ada O'Berg (Harbour)", 'AO'],
  ['Mira Holm [Guest]', 'MH'],
  ['(Harbour)', 'H'],
  ['"Kim" Sand', 'KS'],
  ['Leo (', 'L'],
  ['Zoë van der Berg', 'ZB'],
  ['7th Pier', '7P'],
  ['!!', '?'],
])('only letters and digits count, and what stands in brackets does not: %s', (name, initials) => {
  expect(initialsOf(name)).toBe(initials)
})
