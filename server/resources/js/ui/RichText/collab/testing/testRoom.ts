import * as Y from 'yjs'
import type { CollabJoin, CollabMessage, CollabOp } from '../room'
import { CollabSession } from '../session'
import { later } from '../../../timers'

type Seat = { id: string; listen: (message: CollabMessage) => void; isOnline: boolean; canWrite: boolean; seen: number; state: string }

export class TestRoom {
  version = 0
  snapshotAt = 0
  snapshotData: string | null = null
  snapshotBy = ''
  ops: CollabOp[] = []
  seats: Seat[] = []
  saves: string[] = []
  echoMs = 0
  answerMs = 0
  brokenSnapshots = 0

  join(id: string, canWrite = true): CollabJoin {
    return (listen) => {
      const seat: Seat = { id, listen, isOnline: true, canWrite, seen: 0, state: '' }
      this.seats.push(seat)
      void Promise.resolve().then(() => this.welcome(seat))
      const store = (after: number, ops: readonly string[], batch: string) => {
        const last = this.ops.filter((op) => op.batch === batch).at(-1)
        if (last) return { outcome: 'stored' as const, version: last.seq }
        if (after !== this.version) return { outcome: 'behind' as const, version: this.version }
        this.ops = [...this.ops, ...ops.map((data) => ({ seq: ++this.version, batch, data }))]
        this.after(this.echoMs, () => this.deliver())
        return { outcome: 'stored' as const, version: this.version }
      }
      return {
        send: async (after, ops, batch) => {
          if (!seat.isOnline || !this.seats.includes(seat)) throw new Error('offline')
          const answer = store(after, ops, batch)
          if (this.answerMs > 0) await new Promise<void>((resolve) => later(resolve, this.answerMs))
          return answer
        },
        hurry: (after, ops, batch) => void store(after, ops, batch),
        presence: async (state) => {
          seat.state = state
          this.gather()
        },
        snapshot: async (version, data) => {
          if (!seat.isOnline || this.brokenSnapshots > 0) {
            this.brokenSnapshots -= 1
            throw new Error('offline')
          }
          if (version <= this.snapshotAt) return false
          this.snapshotAt = version
          this.snapshotData = data
          this.snapshotBy = id
          return true
        },
        leave: () => {
          this.seats = this.seats.filter((other) => other !== seat)
          this.gather()
        },
      }
    }
  }

  private after(ms: number, run: () => void): void {
    if (ms === 0) void Promise.resolve().then(run)
    else later(run, ms)
  }

  private gather(): void {
    const members = this.seats.map(({ id, state }) => ({ member: id, person: id, name: id, state }))
    this.seats.forEach((seat) => void Promise.resolve().then(() => seat.listen({ t: 'presence', members })))
  }

  welcome(seat: Seat): void {
    const isFull = seat.seen === 0 || seat.seen < this.snapshotAt
    const from = isFull ? this.snapshotAt : seat.seen
    const snapshot = isFull ? { version: this.snapshotAt, data: this.snapshotData } : null
    const ops = this.ops.filter((op) => op.seq > from)
    seat.seen = this.version
    seat.listen({ t: 'joined', member: seat.id, version: this.version, write: seat.canWrite, snapshot, ops })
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

export function openRoom(room: TestRoom, id: string, { write = true, text = 'start', caughtUp = () => {} } = {}) {
  const session = new CollabSession({ place: 'draft/1', join: room.join(id, write), seed: seedOf(text), save: () => room.saves.push(id), caughtUp, newName: () => `${id}${++names}` })
  session.start()
  if (write) session.announce('{"w":true}')
  return session
}

export const textOf = (session: CollabSession) => session.doc.getText('body').toString()
export const type = (session: CollabSession, words: string) => session.doc.getText('body').insert(textOf(session).length, words)
