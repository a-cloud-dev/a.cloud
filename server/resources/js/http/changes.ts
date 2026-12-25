import * as v from 'valibot'
import { comingBack, type Later, type LiveRooms } from './liveRooms'

export type Watching = { url: string; key: string; watches: boolean }

export type Reload = (only: readonly string[] | null) => Promise<void>

const again = v.object({ only: v.array(v.string()) })
const pause = v.object({ url: v.string(), isBusy: v.boolean() })
type Pause = { url: string; isBusy: boolean; tried: number }

const REFUSED_MS = 5000
const ENDED_MS = 1000
const SPREAD_MS = 4000
const BUSY_MS = 60_000
const BUSY_SPREAD_MS = 30_000
const MOST_TRIES = 5
const CALM_MS = 60_000

export function follow(address: () => Watching | null | undefined, load: Reload, later: Later, rooms: LiveRooms): () => void {
  let source: EventSource | null = null
  let name: string | null = null
  let cancelRetry = () => {}
  let waiting: Set<string> | 'all' | null = null
  let isLoading = false
  let isDone = false
  let paused: Pause | null = null
  let tried = 0
  let greetedAt = 0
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
  const comeLater = (next: Pause) => {
    paused = next
    close()
    cancelRetry = later(open, next.isBusy ? BUSY_MS + Math.random() * BUSY_SPREAD_MS : comingBack(next.tried))
  }
  const askedToWait = (data: unknown) => {
    const read = v.safeParse(v.pipe(v.string(), v.parseJson(), pause), data)
    if (!read.success || isDone) return
    if (Date.now() - greetedAt > CALM_MS) tried = 0
    tried += 1
    comeLater({ ...read.output, tried })
  }
  const open = () => {
    const found = address()
    const isWanted = found !== null && found !== undefined && (found.watches || rooms.wanted())
    if (isDone || source !== null || isUnseen() || !isWanted) return
    const opened = new EventSource(paused?.url ?? found.url)
    source = opened
    opened.addEventListener('hello', (event: MessageEvent<unknown>) => {
      if (typeof event.data !== 'string' || (isDone && rooms.isConnected() && name === null)) return
      name = event.data
      paused = null
      greetedAt = Date.now()
      rooms.connected(name)
    })
    opened.addEventListener('later', (event: MessageEvent<unknown>) => askedToWait(event.data))
    opened.onmessage = (event: MessageEvent<unknown>) => hear(event.data)
    opened.onerror = () => {
      if (isDone) return
      if (paused !== null && paused.tried < MOST_TRIES) return comeLater({ ...paused, tried: paused.tried + 1 })
      paused = null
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
    paused = null
    if (address()?.watches) void load(null).finally(open)
    else open()
  }
  rooms.onWake(open, later)
  document.addEventListener('visibilitychange', seen)
  open()
  return () => {
    isDone = true
    document.removeEventListener('visibilitychange', seen)
    rooms.whenLeft(close)
  }
}
