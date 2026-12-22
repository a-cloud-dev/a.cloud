import { expect, test } from 'vitest'
import { granteeOf, groupTargets, keyOf, personTargets } from './targets'

test('a key names a person or a group and leads back to it', () => {
  expect(granteeOf(keyOf({ kind: 'user', id: 7 }))).toEqual({ kind: 'user', id: 7 })
  expect(granteeOf(keyOf({ kind: 'group', id: 7 }))).toEqual({ kind: 'group', id: 7 })
  expect(granteeOf('user-')).toBeNull()
  expect(granteeOf('link-1')).toBeNull()
})

test('whoever has access already is not offered again, and a person is not mistaken for the group with the same number', () => {
  const people = [{ id: 1, username: 'ada', displayName: 'Ada' }, { id: 2, username: 'bob', displayName: 'Bob' }]
  expect(personTargets(people, new Set(['user-1', 'group-2'])).map((target) => target.name)).toEqual(['Bob'])
  expect(groupTargets([{ id: 1, name: 'Team', memberCount: 3 }], new Set(['user-1']), (count) => `${count} members`)).toEqual([{ key: 'group-1', name: 'Team', note: '3 members', picture: 'group' }])
})
