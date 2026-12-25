import { http } from '@inertiajs/react'
import { HttpResponseError } from '@inertiajs/core'
import * as v from 'valibot'
import { readXsrfToken } from './xsrf'

export type RoomName = { plugin: string; digest: string; kind: string; id: string }

const op = v.object({ seq: v.number(), by: v.string(), batch: v.string(), data: v.string() })
const room = v.object({ kind: v.string(), id: v.string() })
const member = v.object({ member: v.string(), person: v.string(), name: v.string(), state: v.nullable(v.string()) })
const snapshot = v.object({ version: v.number(), data: v.nullable(v.string()) })

export const roomMessage = v.variant('t', [
  v.object({ t: v.literal('joined'), room, member: v.string(), version: v.number(), write: v.boolean(), snapshot: v.nullable(snapshot), ops: v.array(op) }),
  v.object({ t: v.literal('ops'), room, ops: v.array(op) }),
  v.object({ t: v.literal('presence'), room, members: v.array(member) }),
  v.object({ t: v.literal('signal'), room, from: v.string(), data: v.string() }),
  v.object({ t: v.literal('rights'), room, write: v.boolean() }),
  v.object({ t: v.literal('ask'), room }),
  v.object({ t: v.literal('closed'), room, reason: v.picklist(['revoked', 'updated', 'reverted', 'full']) }),
])

type Heard = v.InferOutput<typeof roomMessage>
export type RoomMessage = Exclude<Heard, { t: 'ask' }>
export type Listener = (message: RoomMessage) => void
export type Post = (url: string, body: Record<string, unknown>) => Promise<unknown>
export type Beacon = (url: string, body: Record<string, unknown>) => void

export type Joined = {
  send: (after: number, ops: readonly string[], batch?: string) => Promise<{ outcome: 'stored' | 'behind' | 'full'; version: number; batch: string }>
  presence: (state: string) => Promise<void>
  signal: (data: string) => Promise<void>
  hurry: (after: number, ops: readonly string[], batch: string) => void
  snapshot: (version: number, data: string) => Promise<void>
  leave: () => void
}

type Held = { name: RoomName; listen: Listener; id: string | null; member: Promise<string>; settle: (member: string) => void; seen: number | null }

const appended = v.object({ outcome: v.picklist(['stored', 'behind', 'full']), version: v.number() })

const FORBIDDEN = 403
const CONFLICT = 409
const GONE = 410
const TOO_MANY = 429

const hasStatus = (failure: unknown, status: number): boolean => failure instanceof HttpResponseError && failure.response.status === status

export const isRefused = (failure: unknown): boolean => hasStatus(failure, CONFLICT)

const inertiaPost: Post = async (url, data) => {
  const response = await http.getClient().request({ method: 'post', url, data, headers: { Accept: 'application/json' } })
  const text: unknown = response.data
  return typeof text === 'string' && text !== '' ? JSON.parse(text) : {}
}

const closingPost: Beacon = (url, body) => {
  const headers = { Accept: 'application/json', 'Content-Type': 'application/json', 'X-XSRF-TOKEN': readXsrfToken() ?? '' }
  void fetch(url, { method: 'POST', keepalive: true, headers, body: JSON.stringify(body) }).catch(() => undefined)
}

const keyOf = ({ kind, id }: { kind: string; id: string }) => `${kind}/${id}`

const address = ({ plugin, kind, id }: RoomName, action: string) =>
  `/apps/${plugin}/live/${encodeURIComponent(kind)}/${encodeURIComponent(id)}/${action}`

function held(name: RoomName, listen: Listener): Held {
  let settle: (member: string) => void = () => {}
  const member = new Promise<string>((resolve) => (settle = resolve))
  return { name, listen, id: null, member, settle, seen: null }
}

export function createLiveRooms(post: Post, newBatch: () => string, beacon: Beacon = () => undefined) {
  const rooms = new Map<string, Held>()
  const seats = new Set<Held>()
  let ends: readonly { of: ReadonlySet<Held>; run: () => void }[] = []
  let stream: string | null = null
  let wake = () => {}

  const stand = (entry: Held) => {
    seats.delete(entry)
    const over = ends.filter(({ of }) => ![...of].some((other) => seats.has(other)))
    ends = ends.filter((end) => !over.includes(end))
    over.forEach(({ run }) => run())
  }

  const enter = async (entry: Held) => {
    if (stream === null) return
    const body = { stream, digest: entry.name.digest, after: entry.seen }
    try {
      await post(address(entry.name, 'join'), body)
    } catch (failure) {
      const reason = hasStatus(failure, TOO_MANY) ? 'full' : hasStatus(failure, FORBIDDEN) ? 'revoked' : null
      if (reason === null || !seats.has(entry)) throw failure
      const { kind, id } = entry.name
      take(entry, { t: 'closed', room: { kind, id }, reason })
    }
  }

  const to = async (entry: Held, action: string, body: Record<string, unknown>) =>
    post(address(entry.name, action), { ...body, member: await entry.member })

  const answer = async (entry: Held) => {
    const { id } = entry
    if (id === null) return
    try {
      await post(address(entry.name, 'presence'), { member: id })
    } catch (failure) {
      if (hasStatus(failure, GONE) && entry.id === id && seats.has(entry)) await enter(entry)
    }
  }

  const join = (name: RoomName, listen: Listener): Joined => {
    const entry = held(name, listen)
    let unanswered: { ops: string; batch: string } | null = null
    const send = async (after: number, ops: readonly string[], named?: string) => {
      const written = JSON.stringify(ops)
      const batch = named ?? (unanswered?.ops === written ? unanswered.batch : newBatch())
      unanswered = { ops: written, batch }
      const answer = v.parse(appended, await to(entry, 'ops', { after, batch, ops }))
      unanswered = null
      return { ...answer, batch }
    }
    rooms.set(keyOf(name), entry)
    seats.add(entry)
    if (stream === null) wake()
    else void enter(entry)
    return {
      send,
      presence: async (state) => void (await to(entry, 'presence', { state })),
      signal: async (data) => void (await to(entry, 'signal', { data })),
      hurry: (after, ops, batch) => {
        if (entry.id !== null) beacon(address(name, 'ops'), { after, batch, ops, member: entry.id })
      },
      snapshot: async (version, data) => void (await to(entry, 'snapshot', { version, data })),
      leave: () => {
        if (rooms.get(keyOf(name)) === entry) rooms.delete(keyOf(name))
        if (entry.id === null) return stand(entry)
        void to(entry, 'leave', {})
          .catch(() => undefined)
          .finally(() => stand(entry))
      },
    }
  }

  const take = (entry: Held, message: RoomMessage) => {
    if (message.t === 'joined') {
      entry.settle(message.member)
      entry.id = message.member
      entry.member = Promise.resolve(message.member)
      entry.seen = message.ops.at(-1)?.seq ?? message.snapshot?.version ?? entry.seen
    }
    if (message.t === 'ops') entry.seen = message.ops.at(-1)?.seq ?? entry.seen
    if (message.t === 'closed') {
      rooms.delete(keyOf(entry.name))
      stand(entry)
    }
    entry.listen(message)
  }

  return {
    join,
    wanted: () => rooms.size > 0,
    onWake: (run: () => void) => {
      wake = run
    },
    connected: (name: string) => {
      stream = name
      rooms.forEach((entry) => void enter(entry))
    },
    isConnected: () => stream !== null,
    disconnected: (name: string | null) => {
      if (stream === name) stream = null
    },
    whenLeft: (run: () => void) => {
      if (seats.size === 0) run()
      else ends = [...ends, { of: new Set(seats), run }]
    },
    receive: (data: unknown): boolean => {
      const read = v.safeParse(roomMessage, data)
      if (!read.success) return false
      const entry = rooms.get(keyOf(read.output.room))
      if (!entry) return true
      if (read.output.t === 'ask') void answer(entry).catch(() => undefined)
      else take(entry, read.output)
      return true
    },
  }
}

export type LiveRooms = ReturnType<typeof createLiveRooms>

export const liveRooms = createLiveRooms(inertiaPost, () => crypto.randomUUID(), closingPost)
