import * as v from 'valibot'
import type { Joined, LiveRooms, RoomMessage } from '@/http/liveRooms'
import { beforeUnload, whenPageEnds } from '@/ui/dom/beforeUnload'
import type { LiveOp } from './host.ts'

const CLOSING_BYTES = 60_000

type Sent = { after: number; ops: string[]; batch: string }

const operations = v.object({ after: v.pipe(v.number(), v.safeInteger()), ops: v.array(v.string()), batch: v.optional(v.string()) })
const more = v.array(v.string())
const stored = v.object({ version: v.pipe(v.number(), v.safeInteger()), data: v.string() })

const bytesOf = (ops: readonly string[]): number => new TextEncoder().encode(JSON.stringify(ops)).length

export function surfaceRooms(live: LiveRooms, plugin: string, digest: string) {
  const joined = new Map<string, Joined>()
  const unanswered = new Map<string, Sent>()
  const last = new Map<string, string[]>()
  const known = new Map<string, number>()

  const canClose = (key: string): boolean => {
    const rest = last.get(key) ?? []
    return bytesOf([...(unanswered.get(key)?.ops ?? []), ...rest, ...rest]) <= CLOSING_BYTES
  }

  const hurry = (room: Joined, key: string) => {
    const sent = unanswered.get(key)
    const rest = canClose(key) ? (last.get(key) ?? []) : []
    if (sent) room.hurry(sent.after, [...sent.ops, ...rest], sent.batch)
    if (rest.length > 0) room.hurry(sent ? sent.after + sent.ops.length : (known.get(key) ?? 0), rest, crypto.randomUUID())
  }
  const stops = [whenPageEnds(() => joined.forEach(hurry)), beforeUnload(() => [...joined.keys()].some((key) => !canClose(key)))]

  const saw = (key: string, version = 0) => known.set(key, Math.max(version, known.get(key) ?? 0))

  const forget = (key: string) => {
    joined.get(key)?.leave()
    for (const kept of [joined, unanswered, last, known]) kept.delete(key)
  }

  const listening = (key: string, tell: (message: RoomMessage) => void) => (message: RoomMessage) => {
    if (message.t === 'joined') saw(key, message.version)
    if (message.t === 'ops') saw(key, message.ops.at(-1)?.seq)
    tell(message)
  }

  const send = async (key: string, room: Joined, { after, ops, batch }: v.InferOutput<typeof operations>) => {
    last.delete(key)
    if (batch === undefined) return room.send(after, ops)
    const sent = { after, ops, batch }
    unanswered.set(key, sent)
    const answer = await room.send(after, ops, batch)
    if (unanswered.get(key) === sent) unanswered.delete(key)
    if (answer.outcome === 'stored') saw(key, answer.version)
    return answer
  }

  const held = (key: string): Joined => {
    const found = joined.get(key)
    if (!found) throw new Error('the room was not joined')
    return found
  }

  const act = async (op: LiveOp, kind: string, id: string, data: unknown, tell: (message: RoomMessage) => void): Promise<unknown> => {
    const key = `${kind}/${id}`
    if (op === 'join') {
      forget(key)
      joined.set(key, live.join({ plugin, digest, kind, id }, listening(key, tell)))
      return null
    }
    if (op === 'leave') {
      forget(key)
      return null
    }
    if (op === 'send') return send(key, held(key), v.parse(operations, data))
    if (op === 'last') {
      held(key)
      last.set(key, v.parse(more, data))
      return null
    }
    if (op === 'presence') return held(key).presence(JSON.stringify(data))
    if (op === 'signal') return held(key).signal(JSON.stringify(data))
    const snapshot = v.parse(stored, data)
    return held(key).snapshot(snapshot.version, snapshot.data)
  }

  const leaveAll = () => {
    joined.forEach((_, key) => forget(key))
    stops.forEach((stop) => stop())
  }

  return { act, leaveAll }
}
