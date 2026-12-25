import * as v from 'valibot'
import type { LiveRooms } from './liveRooms'

export type Watching = { url: string; key: string; watches: boolean }

export type Reload = (only: readonly string[] | null) => Promise<void>

const again = v.object({ only: v.array(v.string()) })
type Later = (run: () => void, ms: number) => () => void

const REFUSED_MS = 5000
const ENDED_MS = 1000
const SPREAD_MS = 4000

export function follow(address: () => Watching | null | undefined, load: Reload, later: Later, rooms: LiveRooms): () => void {
  let source: EventSource | null = null
  let name: string | null = null
  let cancelRetry = () => {}
  let waiting: Set<string> | 'all' | null = null
  let isLoading = false
  let isDone = false
  const next = () => {
    if (isLoading || isDone || waiting === null) return
    const only = waiting === 'all' ? null : [...waiting]
    waiting = null
    isLoading = true
    void load(only).finally(() => {
      isLoading = false
      next()
    })
  }
  const gather = (only: readonly string[]) => {
    waiting = waiting === 'all' || only.length === 0 ? 'all' : new Set([...(waiting ?? []), ...only])
    next()
  }
  const hear = (data: unknown) => {
    const parsed = v.safeParse(v.pipe(v.string(), v.parseJson()), data)
    if (!parsed.success || rooms.receive(parsed.output)) return
    const read = v.safeParse(again, parsed.output)
    if (read.success) gather(read.output.only)
  }
  const close = () => {
    source?.close()
    source = null
    cancelRetry()
    rooms.disconnected(name)
    name = null
  }
  const isUnseen = () => document.hidden && !rooms.wanted()
  const open = () => {
    const found = address()
    const isWanted = found !== null && found !== undefined && (found.watches || rooms.wanted())
    if (isDone || source !== null || isUnseen() || !isWanted) return
    const opened = new EventSource(found.url)
    source = opened
    opened.addEventListener('hello', (event: MessageEvent<unknown>) => {
      if (typeof event.data !== 'string' || (isDone && rooms.isConnected() && name === null)) return
      name = event.data
      rooms.connected(name)
    })
    opened.onmessage = (event: MessageEvent<unknown>) => hear(event.data)
    opened.onerror = () => {
      if (isDone) return
      const isRefused = opened.readyState === EventSource.CLOSED
      const isStale = isRefused || address()?.watches === true
      close()
      const again = () => (isStale ? void load(null).finally(open) : open())
      cancelRetry = later(again, (isRefused ? REFUSED_MS : ENDED_MS) + Math.random() * SPREAD_MS)
    }
  }
  const seen = () => {
    if (isUnseen()) return close()
    if (document.hidden) return
    if (address()?.watches) void load(null).finally(open)
    else open()
  }
  rooms.onWake(open)
  document.addEventListener('visibilitychange', seen)
  open()
  return () => {
    isDone = true
    document.removeEventListener('visibilitychange', seen)
    rooms.whenLeft(close)
  }
}
