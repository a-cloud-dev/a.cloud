import * as v from 'valibot'
import type { Joined, LiveRooms, RoomMessage } from '@/http/liveRooms'
import type { LiveOp } from './host.ts'

const operations = v.object({ after: v.pipe(v.number(), v.safeInteger()), ops: v.array(v.string()), batch: v.optional(v.string()) })
const stored = v.object({ version: v.pipe(v.number(), v.safeInteger()), data: v.string() })

export function surfaceRooms(live: LiveRooms, plugin: string, digest: string) {
  const joined = new Map<string, Joined>()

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
      return null
    }
    if (op === 'send') {
      const { after, ops, batch } = v.parse(operations, data)
      return held(key).send(after, ops, batch)
    }
    if (op === 'presence') return held(key).presence(JSON.stringify(data))
    if (op === 'signal') return held(key).signal(JSON.stringify(data))
    const snapshot = v.parse(stored, data)
    return held(key).snapshot(snapshot.version, snapshot.data)
  }

  const leaveAll = () => {
    joined.forEach((room) => room.leave())
    joined.clear()
  }

  return { act, leaveAll }
}
