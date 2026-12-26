import { expect, test } from 'vitest'
import { amongAll, around, sideways, vertical } from './keys'

test('an arrow is a step on its own axis only', () => {
  expect(['ArrowUp', 'ArrowDown', 'ArrowLeft', 'Enter'].map(vertical)).toEqual([-1, 1, 0, 0])
  expect(['ArrowLeft', 'ArrowRight', 'ArrowUp', 'Enter'].map(sideways)).toEqual([-1, 1, 0, 0])
})

test('a list without an end goes on at its other side', () => {
  expect([around(-1, 3), around(3, 3), around(1, 3)]).toEqual([2, 0, 1])
})

test('a row of tabs steps around, jumps to its ends and leaves other keys alone', () => {
  const tabs = ['a', 'b', 'c']
  expect([amongAll(tabs, 2, 'ArrowRight'), amongAll(tabs, 0, 'ArrowLeft'), amongAll(tabs, 1, 'Home'), amongAll(tabs, 1, 'End')]).toEqual(['a', 'c', 'a', 'c'])
  expect([amongAll(tabs, 1, 'ArrowDown'), amongAll(tabs, -1, 'ArrowRight')]).toEqual([undefined, undefined])
})
