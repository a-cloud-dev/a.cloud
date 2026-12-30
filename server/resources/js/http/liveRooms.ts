import { http } from '@inertiajs/react'
import { HttpResponseError } from '@inertiajs/core'
import * as v from 'valibot'
import { noticeSignOut } from './signedOut'
import { readXsrfToken } from './xsrf'

type RoomName = { plugin: string; digest: string; kind: string; id: string }

const op = v.object({ seq: v.number(), by: v.string(), batch: v.string(), data: v.string() })
const room = v.object({ kind: v.string(), id: v.string() })
const member = v.object({ member: v.string(), person: v.string(), name: v.string(), state: v.nullable(v.string()) })
const snapshot = v.object({ version: v.number(), data: v.nullable(v.string()) })

const roomMessage = v.variant('t', [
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
type Listener = (message: RoomMessage) => void
type Post = (url: string, body: Record<string, unknown>) => Promise<unknown>
export type Later = (run: () => void, ms: number) => () => void
type Beacon = (url: string, body: Record<string, unknown>) => void

export type Joined = {
  send: (after: number, ops: readonly string[], batch?: string) => Promise<{ outcome: 'stored' | 'behind' | 'full'; version: number; batch: string }>
  presence: (state: string) => Promise<void>
  signal: (data: string) => Promise<void>
  hurry: (after: number, ops: readonly string[], batch: string) => void
  snapshot: (version: number, data: string) => Promise<void>
  leave: () => void
}

type Held = { name: RoomName; listen: Listener; id: string | null; member: Promise<string>; settle: (member: string) => void; seen: number | null; hadNoSeat: boolean; missed: number }

const appended = v.object({ outcome: v.picklist(['stored', 'behind', 'full']), version: v.number() })

const FORBIDDEN = 403
const NOT_FOUND = 404
const TIMED_OUT = 408
const CONFLICT = 409
const GONE = 410
const TOO_MANY = 429
const SERVER_FAILED = 500
const TOKEN_REFUSED = 'x-csrf-error'
const SETS_A_TOKEN = '/about'
const LOST_SEATS_ARE_FREE_MS = 46_000
const SOONEST_MS = 2_000
const LATEST_MS = 20_000
const SLOWEST = 3

export const comingBack = (tried: number): number => (SOONEST_MS + Math.random() * (LATEST_MS - SOONEST_MS)) * Math.min(tried, SLOWEST)

const hasStatus = (failure: unknown, status: number): boolean => failure instanceof HttpResponseError && failure.response.status === status

export const isRefused = (failure: unknown): boolean => hasStatus(failure, CONFLICT)

const isPassing = (failure: unknown): boolean => !(failure instanceof HttpResponseError) || failure.response.status >= SERVER_FAILED || failure.response.status === TIMED_OUT

const isTokenRefused = (failure: unknown): boolean => failure instanceof HttpResponseError && failure.response.status === FORBIDDEN && TOKEN_REFUSED in failure.response.headers

const isWithdrawn = (failure: unknown): boolean => (hasStatus(failure, FORBIDDEN) && !isTokenRefused(failure)) || hasStatus(failure, NOT_FOUND)

const fetchToken = async () => void (await http.getClient().request({ method: 'get', url: SETS_A_TOKEN }))

export const withFreshToken = (post: Post, renew: () => Promise<void>): Post => async (url, body) => {
  try {
    return await post(url, body)
  } catch (failure) {
    if (!isTokenRefused(failure)) throw failure
    await renew().catch((cause: unknown) => {
      throw isPassing(cause) ? cause : failure
    })
    return post(url, body)
  }
}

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

const part = (text: string) => (/^\.{1,2}$/.test(text) ? '-' : encodeURIComponent(text))

const address = ({ plugin, kind, id }: RoomName, action: string) =>
  `/apps/${plugin}/live/${part(kind)}/${part(id)}/${action}`

function held(name: RoomName, listen: Listener): Held {
  let settle: (member: string) => void = () => {}
  const member = new Promise<string>((resolve) => (settle = resolve))
  return { name, listen, id: null, member, settle, seen: null, hadNoSeat: false, missed: 0 }
}

export function createLiveRooms(post: Post, newBatch: () => string, beacon: Beacon = () => undefined) {
  const rooms = new Map<string, Held>()
  const seats = new Set<Held>()
  let ends: readonly { of: ReadonlySet<Held>; run: () => void }[] = []
  let stream: string | null = null
  let wake = () => {}
  let later: Later = () => () => undefined

  const stand = (entry: Held) => {
    seats.delete(entry)
    const over = ends.filter(({ of }) => ![...of].some((other) => seats.has(other)))
    ends = ends.filter((end) => !over.includes(end))
    over.forEach(({ run }) => run())
  }

  const tryAgain = (entry: Held, ms: number) => {
    const at = stream
    const isStillWanted = () => at !== null && stream === at && seats.has(entry)
    later(() => {
      if (isStillWanted()) void enter(entry)
    }, ms)
  }

  const findNoSeat = (entry: Held) => {
    const { kind, id } = entry.name
    if (entry.hadNoSeat) return take(entry, { t: 'closed', room: { kind, id }, reason: 'full' })
    entry.hadNoSeat = true
    tryAgain(entry, LOST_SEATS_ARE_FREE_MS + Math.random() * SOONEST_MS)
  }

  const enter = async (entry: Held) => {
    if (stream === null) return
    const body = { stream, digest: entry.name.digest, after: entry.seen }
    try {
      await post(address(entry.name, 'join'), body)
    } catch (failure) {
      if (!seats.has(entry)) return
      const { kind, id } = entry.name
      if (hasStatus(failure, TOO_MANY)) return findNoSeat(entry)
      if (!isPassing(failure)) {
        if (failure instanceof HttpResponseError) noticeSignOut(failure.response.status)
        return take(entry, { t: 'closed', room: { kind, id }, reason: isWithdrawn(failure) ? 'revoked' : 'updated' })
      }
      entry.missed += 1
      tryAgain(entry, comingBack(entry.missed))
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
      if ((hasStatus(failure, GONE) || isWithdrawn(failure)) && entry.id === id && seats.has(entry)) await enter(entry)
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
      entry.hadNoSeat = false
      entry.missed = 0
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
    onWake: (run: () => void, timer: Later) => {
      wake = run
      later = timer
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
      else if (read.output.t === 'closed' && read.output.reason === 'full') findNoSeat(entry)
      else take(entry, read.output)
      return true
    },
  }
}

export type LiveRooms = ReturnType<typeof createLiveRooms>

export const liveRooms = createLiveRooms(withFreshToken(inertiaPost, fetchToken), () => crypto.randomUUID(), closingPost)
