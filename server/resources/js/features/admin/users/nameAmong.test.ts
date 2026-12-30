import { expect, test } from 'vitest'
import { nameAmong } from './nameAmong'

test('only people who share a name are told apart by title and user name', () => {
  const people = [
    { id: 1, displayName: 'Anna Weber', username: 'anna', title: 'Cook' },
    { id: 2, displayName: 'Anna Weber', username: 'anna2', title: '' },
    { id: 3, displayName: 'Ben Fischer', username: 'ben', title: 'Seller' },
  ]
  expect(people.map((person) => nameAmong(people, person))).toEqual(['Anna Weber (Cook, anna)', 'Anna Weber (anna2)', 'Ben Fischer'])
})
