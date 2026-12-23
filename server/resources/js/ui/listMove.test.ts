import { describe, expect, test } from 'vitest'
import { moveTo, stepMove, withRange } from './listMove'

const lists = [
  { key: 'sprint', label: 'Sprint', items: ['a', 'b'] },
  { key: 'backlog', label: 'Backlog', items: ['c', 'd', 'e'] },
  { key: 'later', label: 'Later', items: [] },
]

describe('moving rows between lists', () => {
  test('puts several rows in front of another one', () => {
    expect(moveTo(lists, ['a', 'e'], 'backlog', 'd')).toEqual({ items: ['a', 'e'], list: 'backlog', before: 'd' })
  })

  test('names the next row that stays when the target moves itself', () => {
    expect(moveTo(lists, ['c', 'd'], 'backlog', 'd')).toBeNull()
    expect(moveTo(lists, ['a', 'c'], 'backlog', 'c')).toEqual({ items: ['a', 'c'], list: 'backlog', before: 'd' })
  })

  test('is nothing when nothing changes', () => {
    expect(moveTo(lists, ['a'], 'sprint', 'b')).toBeNull()
    expect(moveTo(lists, ['b'], 'sprint', null)).toBeNull()
  })

  test('goes into an empty list at the end', () => {
    expect(moveTo(lists, ['a'], 'later', null)).toEqual({ items: ['a'], list: 'later', before: null })
  })

  test('steps over the edge of a list into its neighbour', () => {
    expect(stepMove(lists, ['c'], 'up')).toEqual({ items: ['c'], list: 'sprint', before: null })
    expect(stepMove(lists, ['b'], 'down')).toEqual({ items: ['b'], list: 'backlog', before: 'c' })
    expect(stepMove(lists, ['c'], 'down')).toEqual({ items: ['c'], list: 'backlog', before: 'e' })
    expect(stepMove(lists, ['a'], 'up')).toBeNull()
  })

  test('checks a range from the last one checked', () => {
    expect(withRange(['a', 'b', 'c', 'd'], ['a'], 'a', 'c', true)).toEqual(['a', 'b', 'c'])
    expect(withRange(['a', 'b', 'c'], ['a', 'b', 'c'], 'c', 'b', false)).toEqual(['a'])
  })
})
