import type { surfaceRooms } from '../surface/rooms.ts'
import type { StoreOp } from './device/store.ts'
import type { Session } from './session.ts'
import type { surfaceStore } from './surfaceStore.ts'

type Rooms = Pick<ReturnType<typeof surfaceRooms>, 'act'>
type Store = Pick<ReturnType<typeof surfaceStore>, 'act'>

const WRITES: ReadonlySet<StoreOp> = new Set(['change', 'clear', 'beforeSignOut'])

export function surfaceHeld({ begun }: Pick<Session, 'begun'>, rooms: Rooms, store: Store) {
  let isLeft = false
  const leaves = new Map<string, number>()
  const leavesOf = (room: string): number => leaves.get(room) ?? 0

  const whenFree = async (run: () => Promise<unknown>, room = ''): Promise<unknown> => {
    const before = leavesOf(room)
    await begun.free()
    if (isLeft || leavesOf(room) !== before) throw new Error('the surface was left before the person did something in the form')
    return run()
  }

  return {
    live: (...given: Parameters<Rooms['act']>): Promise<unknown> => {
      const [op, kind, id] = given
      const room = `${kind}/${id}`
      if (op === 'leave') leaves.set(room, leavesOf(room) + 1)
      return op === 'leave' || !begun.holdsBack() ? rooms.act(...given) : whenFree(() => rooms.act(...given), room)
    },
    store: (op: StoreOp, data: unknown): Promise<unknown> => (WRITES.has(op) && begun.holdsBack() ? whenFree(() => store.act(op, data)) : store.act(op, data)),
    leave: () => {
      isLeft = true
    },
  }
}
