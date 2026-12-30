import { expect, test } from 'vitest'
import { inOtherApp } from './linkOf.ts'

test('the address another app gave leads into that app and nowhere else', () => {
  expect(inOtherApp('planner', '/apps/letters/3?at=2#text')).toBe('/apps/letters/3?at=2#text')
  expect(inOtherApp('planner', '/apps/letters')).toBe('/apps/letters')
  for (const to of ['/3', '/apps', '/apps/planner/3', '/apps/letters/%2e%2e/admin', '/admin/users', '//other.example/apps/letters']) expect(inOtherApp('planner', to)).toBeNull()
  expect(inOtherApp('planner', '/apps/letters/../../admin')).toBeNull()
})
