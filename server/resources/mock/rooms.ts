import type { IncomingMessage, ServerResponse } from 'node:http'
import * as v from 'valibot'
import type { RoomMessage } from '../js/http/liveRooms.ts'

type Op = { seq: number; by: string; batch: string; data: string }
type Member = { member: string; stream: string; state: string | null }
type Room = { ops: Op[]; version: number; snapshot: { version: number; data: string } | null; members: Member[] }

const LIVE = /^\/apps\/[a-z]+\/live\/([^/]+)\/([^/]+)\/(join|ops|presence|signal|snapshot|leave)$/
const text = v.fallback(v.string(), '')
const body = v.object({
  stream: text,
  digest: text,
  member: text,
  batch: text,
  data: text,
  state: text,
  after: v.fallback(v.number(), 0),
  version: v.fallback(v.number(), 0),
  ops: v.fallback(v.array(v.string()), []),
})

let rooms = new Map<string, Room>()
let streams = new Map<string, ServerResponse>()
let count = 0
let echoes = 0
let line = 0
let joinedWith = new Set<string>()
let outdated: ReadonlySet<string> = new Set()

export function resetRooms(): void {
  loseStreams()
  rooms = new Map()
  echoes = 0
  line = 0
  joinedWith = new Set()
  outdated = new Set()
}

export const onTheLine = (path: string): Promise<void> => new Promise((resolve) => (line > 0 && LIVE.test(path) ? setTimeout(resolve, line) : resolve()))

export function openWatch(request: IncomingMessage, response: ServerResponse, path: string): boolean {
  if (path === '/__mock/rooms/slow') {
    const asked = new URL(request.url ?? '/', 'http://local').searchParams
    echoes = Number(asked.get('echo') ?? 0)
    line = Number(asked.get('line') ?? 0)
    response.writeHead(204).end()
    return true
  }
  if (path === '/__mock/rooms/stored') {
    const [room] = rooms.values()
    response.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify({ version: room?.version ?? 0, stored: room?.snapshot?.version ?? 0 }))
    return true
  }
  if (path !== '/watch/mock') return false
  count += 1
  const name = `s${count}`
  streams.set(name, response)
  response.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-store' })
  response.write(`event: hello\ndata: ${name}\n\n`)
  request.on('close', () => {
    streams.delete(name)
    setTimeout(() => rooms.forEach((room, key) => rooms.set(key, { ...room, members: room.members.filter((member) => member.stream !== name) })), line)
  })
  return true
}

const send = (stream: string, message: RoomMessage): void => void streams.get(stream)?.write(`data: ${JSON.stringify(message)}\n\n`)

const shown = (room: Room) => room.members.map(({ member, state }) => ({ member, person: '1', name: 'Anna', state }))

export const loadAgain = (): void => streams.forEach((response) => response.write(`data: ${JSON.stringify({ only: [] })}\n\n`))

export function loseStreams(): void {
  streams.forEach((response) => response.end())
  streams = new Map()
}

export function closeRooms(reason: 'revoked' | 'updated'): void {
  if (reason === 'updated') outdated = new Set(joinedWith)
  rooms.forEach((room, key) => {
    const [kind = '', id = ''] = key.split('/')
    room.members.forEach(({ stream }) => send(stream, { t: 'closed', room: { kind, id }, reason }))
    rooms.set(key, { ...room, members: [] })
  })
}

export function liveRoom(path: string, given: unknown): { status: number; body: object } | null {
  const [, kind = '', id = '', action] = LIVE.exec(path) ?? []
  if (!action) return null
  const key = `${kind}/${id}`
  const room = rooms.get(key) ?? { ops: [], version: 0, snapshot: null, members: [] }
  const asked = v.parse(body, given)
  const named = { kind, id }
  const all = (next: Room, message: RoomMessage) => next.members.forEach((member) => send(member.stream, message))
  const keep = (next: Room) => void rooms.set(key, next)
  if (action === 'join') {
    if (outdated.has(asked.digest)) return { status: 409, body: {} }
    joinedWith.add(asked.digest)
    count += 1
    const member = `m${count}`
    const next = { ...room, members: [...room.members, { member, stream: asked.stream, state: null }] }
    keep(next)
    const ops = room.ops.filter((op) => op.seq > (room.snapshot?.version ?? 0))
    send(asked.stream, { t: 'joined', room: named, member, version: room.version, write: true, snapshot: room.snapshot, ops })
    all(next, { t: 'presence', room: named, members: shown(next) })
    return { status: 200, body: {} }
  }
  if (!room.members.some(({ member }) => member === asked.member)) return { status: 410, body: {} }
  if (action === 'ops') {
    const before = room.ops.findLast((op) => op.batch === asked.batch)
    if (before) return { status: 200, body: { outcome: 'stored', version: before.seq } }
    if (asked.after !== room.version) return { status: 200, body: { outcome: 'behind', version: room.version } }
    const added = asked.ops.map((data, at) => ({ seq: room.version + at + 1, by: asked.member, batch: asked.batch, data }))
    const next = { ...room, ops: [...room.ops, ...added], version: room.version + added.length }
    keep(next)
    setTimeout(() => all(rooms.get(key) ?? next, { t: 'ops', room: named, ops: added }), echoes)
    return { status: 200, body: { outcome: 'stored', version: next.version } }
  }
  if (action === 'snapshot') {
    if (asked.version <= (room.snapshot?.version ?? 0)) return { status: 409, body: {} }
    keep({ ...room, snapshot: { version: asked.version, data: asked.data } })
    return { status: 200, body: {} }
  }
  if (action === 'signal') {
    all(room, { t: 'signal', room: named, from: asked.member, data: asked.data })
    return { status: 200, body: {} }
  }
  const members = action === 'leave' ? room.members.filter(({ member }) => member !== asked.member) : room.members.map((member) => (member.member === asked.member ? { ...member, state: asked.state } : member))
  const next = { ...room, members }
  keep(next)
  all(next, { t: 'presence', room: named, members: shown(next) })
  return { status: 200, body: {} }
}
