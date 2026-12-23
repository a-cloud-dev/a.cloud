import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest'
import * as Y from 'yjs'
import type { CollabJoin, CollabMessage, CollabOp } from './room'
import { CollabSession } from './session'

type Seat = { id: string; listen: (message: CollabMessage) => void; isOnline: boolean; canWrite: boolean; seen: number }

class Room {
  version = 0
  snapshotAt = 0
  snapshotData: string | null = null
  ops: CollabOp[] = []
  seats: Seat[] = []
  saves: string[] = []

  join(id: string, canWrite = true): CollabJoin {
    return (listen) => {
      const seat: Seat = { id, listen, isOnline: true, canWrite, seen: 0 }
      this.seats.push(seat)
      queueMicrotask(() => this.welcome(seat))
      return {
        send: async (after, ops, batch) => {
          if (!seat.isOnline) throw new Error('offline')
          if (this.ops.some((op) => op.batch === batch)) return { outcome: 'stored', version: this.version }
          if (after !== this.version) return { outcome: 'behind', version: this.version }
          this.ops = [...this.ops, ...ops.map((data) => ({ seq: ++this.version, batch, data }))]
          queueMicrotask(() => this.deliver())
          return { outcome: 'stored', version: this.version }
        },
        presence: async () => undefined,
        snapshot: async (version, data) => {
          if (!seat.isOnline || version <= this.snapshotAt) throw new Error('refused')
          this.snapshotAt = version
          this.snapshotData = data
        },
        leave: () => (this.seats = this.seats.filter((other) => other !== seat)),
      }
    }
  }

  welcome(seat: Seat): void {
    const isFull = seat.seen === 0 || seat.seen < this.snapshotAt
    const from = isFull ? this.snapshotAt : seat.seen
    const snapshot = isFull ? { version: this.snapshotAt, data: this.snapshotData } : null
    seat.listen({ t: 'joined', member: seat.id, version: this.version, write: seat.canWrite, snapshot, ops: this.ops.filter((op) => op.seq > from) })
    seat.seen = this.version
  }

  deliver(): void {
    this.seats.filter((seat) => seat.isOnline).forEach((seat) => {
      const ops = this.ops.filter((op) => op.seq > seat.seen)
      seat.seen = this.version
      if (ops.length > 0) seat.listen({ t: 'ops', ops })
    })
  }

  seat(id: string): Seat {
    const found = this.seats.find((seat) => seat.id === id)
    if (!found) throw new Error(id)
    return found
  }
}

const seedOf = (text: string) => () => {
  const doc = new Y.Doc()
  doc.getText('body').insert(0, text)
  return Y.encodeStateAsUpdate(doc)
}

let names = 0

function open(room: Room, id: string, { write = true, text = 'start' } = {}) {
  const session = new CollabSession({ join: room.join(id, write), seed: seedOf(text), save: () => room.saves.push(id), newName: () => `${id}${++names}` })
  session.start()
  return session
}

const textOf = (session: CollabSession) => session.doc.getText('body').toString()
const type = (session: CollabSession, words: string) => session.doc.getText('body').insert(textOf(session).length, words)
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
