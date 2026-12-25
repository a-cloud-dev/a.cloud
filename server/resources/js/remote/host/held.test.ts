import { describe, expect, test } from 'vitest'
import { follow, hold, nothingHeld, same, shownOf, type Held, type Kind, type Now } from './held.ts'

const QUIET = { ack: 9, isBusy: false, isHere: true, isTyping: false }
const typed = (...values: string[]) => values.reduce<Held<string>>((held, value, at) => hold(held, value, at + 1), nothingHeld(''))
const step = (held: Held<string>, now: Partial<Now<string>> & { value: string }, kind: Kind = 'typed') => {
  const next = follow(held, { ...QUIET, ...now }, kind)
  return { next, shown: shownOf(next, now.value) }
}

describe('typed words', () => {
  test('stay while the server has not answered, and while its older answers arrive', () => {
    const first = step(typed('a', 'ab', 'abc'), { value: '', isBusy: true })
    expect(first.shown).toBe('abc')
    const second = step(first.next, { value: 'a', isBusy: true })
    expect(second.shown).toBe('abc')
    const third = step(second.next, { value: 'abc', isBusy: true })
    expect([third.shown, third.next.sent]).toEqual(['abc', []])
    expect(step(third.next, { value: '' }).shown).toBe('')
  })

  test('stay when an answer was left out', () => {
    expect(step(typed('a', 'ab', 'abc'), { value: 'ab', isBusy: true }).next.sent).toEqual([{ value: 'abc', seq: 3 }])
  })

  test('stay when the same words were there before', () => {
    const first = step(typed('a', 'ab', 'a'), { value: 'a', isBusy: true })
    const second = step(first.next, { value: 'ab', isBusy: true })
    expect([first.shown, second.shown]).toEqual(['a', 'a'])
    expect(step(second.next, { value: 'a' }).next.sent).toEqual([])
  })

  test('stay in a field that saves later or was refused, also when the person has left it', () => {
    expect(step(typed('a'), { value: '' }).shown).toBe('a')
    expect(step(typed('a'), { value: '', isHere: false }).shown).toBe('a')
  })

  test('let a newer value wait until everything is answered and the person pauses', () => {
    const waiting = step(typed('a'), { value: 'theirs', isBusy: true })
    const typing = step(waiting.next, { value: 'theirs', isTyping: true })
    expect([waiting.shown, typing.shown, step(typing.next, { value: 'theirs' }).shown]).toEqual(['a', 'a', 'theirs'])
  })

  test('are corrected at once by a page that keeps the text itself', () => {
    const own = step(hold(nothingHeld(''), '1', 1), { value: '1', ack: 1 })
    expect(own.next.isOwn).toBe(true)
    expect(step(hold(own.next, '1x', 2), { value: '1', ack: 1 }).shown).toBe('1x')
    expect(step(hold(own.next, '1x', 2), { value: '1', ack: 2, isTyping: true }).shown).toBe('1')
    expect(step(hold(own.next, 'x', 2), { value: 'X', ack: 2, isTyping: true }).shown).toBe('X')
  })

  test('that were not sent yet stay until there is something newer', () => {
    const search = hold(nothingHeld(''), 'pier', null)
    expect(step(search, { value: '', isHere: false }).shown).toBe('pier')
    expect(step(search, { value: 'dues', isHere: false }).shown).toBe('dues')
    expect(step(search, { value: 'dues', isTyping: true }).shown).toBe('pier')
  })
})

test('a choice waits for its answer, and falls back when it was refused', () => {
  expect(step(typed('b'), { value: '', isBusy: true }, 'choice').shown).toBe('b')
  expect(step(typed('b'), { value: '' }, 'choice').shown).toBe('')
})

test('what was committed and refused stays to be corrected', () => {
  expect(step(typed('b'), { value: '', isHere: false }, 'committed').shown).toBe('b')
  expect(step(typed('b'), { value: 'c', isHere: false }, 'committed').shown).toBe('c')
})

test('a document is the same in any order of its names', () => {
  expect(same({ type: 'doc', content: [{ a: 1, b: null }] }, { content: [{ b: null, a: 1 }], type: 'doc' })).toBe(true)
  expect(same({ a: 1 }, { b: 1 })).toBe(false)
  expect(same([1, 2], [1])).toBe(false)
})
