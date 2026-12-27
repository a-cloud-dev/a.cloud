import * as v from 'valibot'
import type { Joined, LiveRooms, RoomMessage } from '@/http/liveRooms'
import { whenPageEnds } from '@/ui/dom/beforeUnload'
import type { LiveOp } from './host.ts'

type Sent = { after: number; ops: string[]; batch: string }

const operations = v.object({ after: v.pipe(v.number(), v.safeInteger()), ops: v.array(v.string()), batch: v.optional(v.string()) })
const stored = v.object({ version: v.pipe(v.number(), v.safeInteger()), data: v.string() })

export function surfaceRooms(live: LiveRooms, plugin: string, digest: string) {
  const joined = new Map<string, Joined>()
  const unanswered = new Map<string, Sent>()
  const stopListening = whenPageEnds(() => unanswered.forEach(({ after, ops, batch }, key) => joined.get(key)?.hurry(after, ops, batch)))

  const send = async (key: string, room: Joined, { after, ops, batch }: v.InferOutput<typeof operations>) => {
    if (batch === undefined) return room.send(after, ops)
    const sent = { after, ops, batch }
    unanswered.set(key, sent)
    const answer = await room.send(after, ops, batch)
    if (unanswered.get(key) === sent) unanswered.delete(key)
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
      joined.get(key)?.leave()
      joined.set(key, live.join({ plugin, digest, kind, id }, tell))
      return null
    }
    if (op === 'leave') {
      joined.get(key)?.leave()
      joined.delete(key)
      unanswered.delete(key)
      return null
    }
    if (op === 'send') return send(key, held(key), v.parse(operations, data))
    if (op === 'presence') return held(key).presence(JSON.stringify(data))
    if (op === 'signal') return held(key).signal(JSON.stringify(data))
    const snapshot = v.parse(stored, data)
    return held(key).snapshot(snapshot.version, snapshot.data)
  }

  const leaveAll = () => {
    joined.forEach((room) => room.leave())
    joined.clear()
    unanswered.clear()
    stopListening()
  }

  return { act, leaveAll }
}
