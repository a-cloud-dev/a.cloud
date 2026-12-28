import { useEffect, useRef, useState, useSyncExternalStore } from 'react'
import { later } from './timers'
import { notificationState, showNotification } from './dom/browserNotifications'

type Arrival = { id: string; read: boolean }

const KEPT = 200
const WATCHING = 'acloud.notices.watching'

const shownKey = (owner: string) => `acloud.notices.shown.${owner}`

function shownBefore(owner: string): string[] {
  const stored: unknown = JSON.parse(localStorage.getItem(shownKey(owner)) ?? '[]')
  return Array.isArray(stored) ? stored.filter((id) => typeof id === 'string') : []
}

function take(owner: string, ids: readonly string[]): string[] {
  const before = shownBefore(owner)
  const fresh = ids.filter((id) => !before.includes(id))
  if (fresh.length > 0) localStorage.setItem(shownKey(owner), JSON.stringify([...before, ...fresh].slice(-KEPT)))
  return fresh
}

function claim(owner: string, ids: readonly string[]): Promise<string[]> {
  if (!navigator.locks) return Promise.resolve(take(owner, ids))
  return navigator.locks.request(shownKey(owner), () => take(owner, ids))
}

async function anotherTabIsWatched(): Promise<boolean> {
  if (!navigator.locks) return false
  const { held = [] } = await navigator.locks.query()
  return held.some((lock) => lock.name === WATCHING)
}

function useHidden(): boolean {
  return useSyncExternalStore(
    (changed) => {
      document.addEventListener('visibilitychange', changed)
      return () => document.removeEventListener('visibilitychange', changed)
    },
    () => document.visibilityState === 'hidden',
    () => false,
  )
}

function useWatchedLock(hidden: boolean): void {
  useEffect(() => {
    if (hidden || !navigator.locks) return
    let release = () => {}
    const until = new Promise<void>((done) => {
      release = done
    })
    void navigator.locks.request(WATCHING, { mode: 'shared' }, () => until)
    return () => release()
  }, [hidden])
}

type Options<T> = { owner: string; items: readonly T[] | undefined; hiddenWaitMs: number; quiet: (item: T) => boolean; isHere: (item: T) => boolean; say: (items: T[]) => { title: string; body: string } }

export function useArrivals<T extends Arrival>({ owner, items, hiddenWaitMs, quiet, isHere, say }: Options<T>) {
  const hidden = useHidden()
  useWatchedLock(hidden)
  const known = useRef<Set<string> | null>(null)
  const [waiting, setWaiting] = useState<readonly string[]>([])
  const heard = useRef({ say, isHere })
  useEffect(() => {
    heard.current = { say, isHere }
  })
  const hushed = (items ?? []).filter((item) => waiting.includes(item.id) && quiet(item)).map((item) => item.id)
  if (hushed.length > 0) setWaiting(waiting.filter((id) => !hushed.includes(id)))
  useEffect(() => {
    if (!items) return
    const seen = (known.current ??= new Set(items.map((item) => item.id)))
    const fresh = items.filter((item) => !item.read && !seen.has(item.id))
    if (fresh.length === 0 || (hidden && notificationState() !== 'granted')) return
    const show = async () => {
      if (hidden && (await anotherTabIsWatched())) return
      fresh.forEach((item) => seen.add(item.id))
      const mine = await claim(owner, fresh.map((item) => item.id))
      const news = fresh.filter((item) => mine.includes(item.id))
      if (news.length === 0) return
      const { say: speak, isHere: standsHere } = heard.current
      if (!hidden) {
        const shown = news.filter((item) => !standsHere(item)).map((item) => item.id)
        return setWaiting((before) => [...before, ...shown])
      }
      const said = speak(news)
      showNotification(said.title, said.body)
    }
    return later(() => void show(), hidden ? hiddenWaitMs : 0)
  }, [items, hidden, owner, hiddenWaitMs])
  return {
    cards: (items ?? []).filter((item) => !item.read && waiting.includes(item.id)),
    dismiss: () => setWaiting([]),
  }
}
