import { http } from '@inertiajs/react'
import * as v from 'valibot'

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
  v.object({ t: v.literal('closed'), room, reason: v.picklist(['revoked', 'updated', 'reverted']) }),
])

export type RoomMessage = v.InferOutput<typeof roomMessage>
export type Listener = (message: RoomMessage) => void
export type Post = (url: string, body: Record<string, unknown>) => Promise<unknown>

export type Joined = {
  send: (after: number, ops: readonly string[], batch?: string) => Promise<{ outcome: 'stored' | 'behind' | 'full'; version: number; batch: string }>
  presence: (state: string) => Promise<void>
  signal: (data: string) => Promise<void>
  snapshot: (version: number, data: string) => Promise<void>
  leave: () => void
}

type Held = { name: RoomName; listen: Listener; member: Promise<string>; settle: (member: string) => void; seen: number | null }

const appended = v.object({ outcome: v.picklist(['stored', 'behind', 'full']), version: v.number() })

const inertiaPost: Post = async (url, data) => {
  const response = await http.getClient().request({ method: 'post', url, data, headers: { Accept: 'application/json' } })
  const text: unknown = response.data
  return typeof text === 'string' && text !== '' ? JSON.parse(text) : {}
}

const keyOf = ({ kind, id }: { kind: string; id: string }) => `${kind}/${id}`

const address = ({ plugin, kind, id }: RoomName, action: string) =>
  `/apps/${plugin}/live/${encodeURIComponent(kind)}/${encodeURIComponent(id)}/${action}`

function held(name: RoomName, listen: Listener): Held {
  let settle: (member: string) => void = () => {}
  const member = new Promise<string>((resolve) => (settle = resolve))
  return { name, listen, member, settle, seen: null }
}

export function createLiveRooms(post: Post, newBatch: () => string) {
  const rooms = new Map<string, Held>()
  let stream: string | null = null
  let wake = () => {}

  const enter = async (entry: Held) => {
    if (stream === null) return
    const body = { stream, digest: entry.name.digest, after: entry.seen }
    await post(address(entry.name, 'join'), body)
  }

  const to = async (entry: Held, action: string, body: Record<string, unknown>) =>
    post(address(entry.name, action), { ...body, member: await entry.member })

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
    if (stream === null) wake()
    else void enter(entry)
    return {
      send,
      presence: async (state) => void (await to(entry, 'presence', { state })),
      signal: async (data) => void (await to(entry, 'signal', { data })),
      snapshot: async (version, data) => void (await to(entry, 'snapshot', { version, data })),
      leave: () => {
        if (rooms.get(keyOf(name)) !== entry) return
        rooms.delete(keyOf(name))
        void to(entry, 'leave', {})
      },
    }
  }

  const take = (entry: Held, message: RoomMessage) => {
    if (message.t === 'joined') {
      entry.settle(message.member)
      entry.member = Promise.resolve(message.member)
      entry.seen = message.ops.at(-1)?.seq ?? message.snapshot?.version ?? entry.seen
    }
    if (message.t === 'ops') entry.seen = message.ops.at(-1)?.seq ?? entry.seen
    if (message.t === 'closed') rooms.delete(keyOf(entry.name))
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
    disconnected: () => {
      stream = null
    },
    receive: (data: unknown): boolean => {
      const read = v.safeParse(roomMessage, data)
      if (!read.success) return false
      const entry = rooms.get(keyOf(read.output.room))
      if (entry) take(entry, read.output)
      return true
    },
  }
}

export type LiveRooms = ReturnType<typeof createLiveRooms>

export const liveRooms = createLiveRooms(inertiaPost, () => crypto.randomUUID())
