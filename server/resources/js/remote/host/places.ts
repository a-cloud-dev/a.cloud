import { call } from '@/http/client'
import { createStore } from '@/store'
import { later } from '@/ui/timers'

export type FilePlace = { id: number; top: 'own' | 'shared' | 'team'; folders: string[] }

const MOST_AT_ONCE = 200
const TOGETHER_MS = 30

const inParts = (ids: readonly number[]): number[][] => Array.from({ length: Math.ceil(ids.length / MOST_AT_ONCE) }, (_, at) => ids.slice(at * MOST_AT_ONCE, (at + 1) * MOST_AT_ONCE))

export function createPlaces() {
  const known = createStore<ReadonlyMap<number, FilePlace>>(new Map())
  const wanted = new Set<number>()

  const fetchPart = async (ids: readonly number[]) => {
    const found = await call<FilePlace[]>('get', `/files/locations?ids=${ids.join()}`).catch(() => null)
    if (found === null) return
    const next = new Map(known.get())
    ids.forEach((id) => next.delete(id))
    found.forEach((place) => next.set(place.id, place))
    known.set(next)
  }

  const fetchWanted = () => {
    const ids = [...wanted]
    wanted.clear()
    inParts(ids).forEach((part) => void fetchPart(part))
  }

  return {
    get: known.get,
    subscribe: known.subscribe,
    ask: (id: number): void => {
      if (wanted.size === 0) later(fetchWanted, TOGETHER_MS)
      wanted.add(id)
    },
  }
}
