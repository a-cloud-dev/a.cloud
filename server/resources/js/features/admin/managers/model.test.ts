import { expect, test } from 'vitest'
import { listOf, offeredAbilities } from './model'

test('a key for single apps is never offered the sources or the server groups', () => {
  expect(offeredAbilities(true)).toEqual(expect.arrayContaining(['sources:write', 'pools:write']))
  expect(offeredAbilities(false)).toEqual(['apps:read', 'apps:write', 'apps:approve'])
})

test('networks are read from lines, commas and spaces', () => {
  expect(listOf(' 192.0.2.0/24,\n2001:db8::/32  ')).toEqual(['192.0.2.0/24', '2001:db8::/32'])
  expect(listOf('')).toEqual([])
})
