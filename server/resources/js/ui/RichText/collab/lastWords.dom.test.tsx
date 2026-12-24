import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest'
import { hasUnsentWords } from './leaving'
import { openRoom, TestRoom, textOf, type } from './testing/testRoom'

const later = (ms = 1000) => vi.advanceTimersByTimeAsync(ms)

beforeEach(() => vi.useFakeTimers())
afterEach(async () => {
  await later(600_000)
  vi.useRealTimers()
})

const arrivesAt = async (room: TestRoom): Promise<string> => {
  const next = openRoom(room, 'next')
  await later()
  const text = textOf(next)
  next.stop()
  return text
}

describe('the last words of somebody who leaves', () => {
  test('reach the room when an earlier batch is still on its way', async () => {
    const room = new TestRoom()
    const writer = openRoom(room, 'a')
    await later()
    room.answerMs = 300

    type(writer, ' first')
    await later(50)
    type(writer, ' last')
    writer.stop()
    await later(5000)

    expect(room.seats).toHaveLength(0)
    expect(await arrivesAt(room)).toBe('start first last')
  })

  test('are in the stored text although the echo never came', async () => {
    const room = new TestRoom()
    const writer = openRoom(room, 'a')
    await later()
    room.echoMs = 60_000

    type(writer, ' last')
    writer.stop()
    await later()

    expect(room.snapshotAt).toBe(room.version)
  })

  test('wait for the connection and hold the window until they are sent', async () => {
    const room = new TestRoom()
    const writer = openRoom(room, 'a')
    await later()
    const seat = room.seat('a')
    seat.isOnline = false

    type(writer, ' last')
    writer.stop()
    await later(20_000)
    expect(hasUnsentWords()).toBe(true)
    seat.isOnline = true
    await later(5000)

    expect(hasUnsentWords()).toBe(false)
    expect(await arrivesAt(room)).toBe('start last')
  })

  test('go on with the same person who comes back before they were sent', async () => {
    const room = new TestRoom()
    const writer = openRoom(room, 'a')
    await later()
    room.seat('a').isOnline = false
    type(writer, ' last')
    writer.stop()
    await later(100)

    const back = openRoom(room, 'b')
    await later(5000)

    expect(textOf(back)).toBe('start last')
    expect(hasUnsentWords()).toBe(false)
    expect(room.seats.map((seat) => seat.id)).toEqual(['b'])
    back.stop()
  })

  test('are left to those who stay, so that the app of one of them hears of them', async () => {
    const room = new TestRoom()
    const [writer, other] = [openRoom(room, 'a'), openRoom(room, 'b')]
    await later()

    type(writer, ' last')
    writer.stop()
    await later(10_000)

    expect(room.saves).toContain('b')
    other.stop()
  })

  test('are sent at once when the window closes, also after a batch without an answer', async () => {
    const room = new TestRoom()
    const writer = openRoom(room, 'a')
    await later()
    room.answerMs = 60_000

    type(writer, ' first')
    await later(50)
    type(writer, ' last')
    writer.hurry()
    room.seats = []

    expect(await arrivesAt(room)).toBe('start first last')
  })
})

describe('storing now', () => {
  test('answers when the text is stored, although the echo of the last letter is still out', async () => {
    const room = new TestRoom()
    const writer = openRoom(room, 'a')
    await later()
    room.echoMs = 60_000

    type(writer, ' last')
    const stored = writer.flush()
    await later(200)

    await expect(stored).resolves.toBe(true)
    expect(room.snapshotAt).toBe(room.version)
    expect(room.saves).toEqual(['a'])
    writer.stop()
  })

  test('waits for the words of others that are on their way', async () => {
    const room = new TestRoom()
    const [first, second] = [openRoom(room, 'a'), openRoom(room, 'b')]
    await later()
    room.echoMs = 400
    type(second, ' theirs')
    await later(100)
    type(first, ' mine')

    const stored = first.flush()
    await later(1000)

    await expect(stored).resolves.toBe(true)
    expect(textOf(first)).toContain(' theirs')
    first.stop()
    second.stop()
  })

  test('answers no when there is no connection', async () => {
    const room = new TestRoom()
    const writer = openRoom(room, 'a')
    await later()
    room.seat('a').isOnline = false

    type(writer, ' last')
    const stored = writer.flush()
    await later(30_000)

    await expect(stored).resolves.toBe(false)
    room.seat('a').isOnline = true
    writer.stop()
  })
})

describe('the app behind the text', () => {
  test('is told to compare once after joining, not by somebody who may only read', async () => {
    const room = new TestRoom()
    const first = openRoom(room, 'a')
    await later()
    type(first, ' last')
    first.stop()
    await later()

    const [writes, reads] = [vi.fn(), vi.fn()]
    const next = [openRoom(room, 'b', { caughtUp: writes }), openRoom(room, 'c', { write: false, caughtUp: reads })]
    await later()

    expect(writes).toHaveBeenCalledTimes(1)
    expect(reads).not.toHaveBeenCalled()
    next.forEach((session) => session.stop())
  })

  test('hears of a change whose first storing failed', async () => {
    const room = new TestRoom()
    const writer = openRoom(room, 'a')
    await later()
    room.brokenSnapshots = 1

    type(writer, ' last')
    await later(10_000)

    expect(room.saves).toEqual(['a'])
    writer.stop()
  })
})

test('somebody who leaves before the echo of the last letter still stores the text', async () => {
  const room = new TestRoom()
  room.echoMs = 300
  const session = openRoom(room, 'ada')
  await later()
  type(session, ' last words')
  session.stop()
  await later()

  expect(room.seats).toHaveLength(0)
  expect(room.snapshotAt).toBe(room.version)
})
