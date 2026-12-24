import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest'
import { openRoom as open, TestRoom as Room, textOf, type } from './testing/testRoom'

const later = (ms = 1000) => vi.advanceTimersByTimeAsync(ms)

beforeEach(() => vi.useFakeTimers())
afterEach(() => vi.useRealTimers())

describe('editing together', () => {
  test('one seeds an empty room, a second gets that text instead of its own', async () => {
    const room = new Room()
    const first = open(room, 'a')
    const second = open(room, 'b', { text: 'other' })
    await later()

    expect([textOf(first), textOf(second)]).toEqual(['start', 'start'])
  })

  test('what both type at the same time reaches both', async () => {
    const room = new Room()
    const [first, second] = [open(room, 'a'), open(room, 'b')]
    await later()

    type(first, ' one')
    type(second, ' two')
    await later()

    expect(textOf(first)).toBe(textOf(second))
    expect(textOf(first)).toContain(' one')
    expect(textOf(first)).toContain(' two')
  })

  test('what is typed without a connection arrives once after coming back', async () => {
    const room = new Room()
    const [first, second] = [open(room, 'a'), open(room, 'b')]
    await later()

    room.seat('b').isOnline = false
    type(second, ' away')
    type(first, ' here')
    await later(60_000)
    room.seat('b').isOnline = true
    room.welcome(room.seat('b'))
    await later(10_000)

    expect(textOf(first)).toBe(textOf(second))
    expect(textOf(first).match(/away/g)).toHaveLength(1)
    expect(textOf(second).match(/here/g)).toHaveLength(1)
  })

  test('one change is saved once, not once by each person', async () => {
    const room = new Room()
    const [first] = [open(room, 'a'), open(room, 'b'), open(room, 'c')]
    await later()

    type(first, ' more')
    await later(20_000)

    expect(room.saves).toHaveLength(1)
  })

  test('who may only read follows and sends nothing', async () => {
    const room = new Room()
    const writer = open(room, 'a')
    const reader = open(room, 'b', { write: false })
    await later()

    type(writer, ' seen')
    await later()

    expect(textOf(reader)).toBe('start seen')
    expect(reader.current().canWrite).toBe(false)
  })

  test('a room that was emptied and filled again replaces the old text instead of merging it', async () => {
    const room = new Room()
    const stale = open(room, 'a')
    await later()

    room.seat('a').isOnline = false
    room.version += 1
    room.snapshotAt = room.version
    room.snapshotData = null
    room.ops = []
    open(room, 'b', { text: 'new' })
    await later()
    room.seat('a').isOnline = true
    room.welcome(room.seat('a'))
    await later()

    expect(textOf(stale)).toBe('new')
  })

  test('a text larger than one batch arrives whole', async () => {
    const room = new Room()
    const big = 'x'.repeat(150_000)
    open(room, 'a', { text: big })
    await later()
    const second = open(room, 'b')
    await later()

    expect(textOf(second)).toHaveLength(big.length)
    expect(room.ops.every((op) => op.data.length < 64_000)).toBe(true)
  })
})
