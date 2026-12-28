import type { DeviceStoresRequest, DeviceStoresView } from '@/types/api'
import { call } from '@/http/client'
import { DEVICE_MARKS_ASKED } from '../../limits.ts'
import { after, atOnce, clearPerson, clearStore, PARTS, PRESENT, reread, storeKey, type Bound, type Kept, type Parts } from './database.ts'
import { dropTrace, dropTraces, holdsNothing } from './traces.ts'

export type Held = { kept: Kept; bound?: Bound }

const reading = (part: Parts) => ({ stores: part('stores').getAll(), names: part('bound').getAllKeys(), bound: part('bound').getAll() })

const keyOf = ({ kept }: Held): string => String(storeKey(kept))

function heldIn(read: ReturnType<typeof reading>): Held[] {
  const stores: Kept[] = read.stores.result
  const bound: Bound[] = read.bound.result
  const at = new Map(read.names.result.map((key, index) => [String(key), bound[index]]))
  return stores.map((kept) => ({ kept, bound: at.get(String(storeKey(kept))) }))
}

async function held(): Promise<Held[]> {
  const read = await atOnce(['stores', 'bound', 'usage'], 'readonly', (part) => ({ ...reading(part), used: part('usage').getAllKeys() }))
  const stores = heldIn(read)
  const living = new Set(stores.map(({ kept: { person, app, epoch } }) => String([person, app, epoch])))
  const orphans = read.used.result.filter((key) => !living.has(String(key)))
  if (orphans.length > 0) await sweep(orphans)
  return stores
}

const sweep = (orphans: IDBValidKey[]) =>
  atOnce(['usage', 'values'], 'readwrite', (part) => {
    for (const key of orphans) {
      if (!Array.isArray(key)) continue
      part('usage').delete(key)
      part('values').delete(after(key))
    }
  })

export function isOver({ kept, bound }: Held, { signIn, ended, apps }: DeviceStoresView): boolean {
  if (bound && ended.includes(bound.signIn)) return true
  if (signIn?.person !== kept.person) return false
  const app = apps[kept.app]
  return app !== undefined && (app.reach === 'gone' || app.reach === 'denied' || app.installed !== kept.installed)
}

export type Verdict = 'clear' | 'bind' | 'leave'

export function verdictsOn(seen: Held[], view: DeviceStoresView): (now: Held) => Verdict {
  const before = new Map(seen.map((store) => [keyOf(store), store]))
  return (now) => {
    const then = before.get(keyOf(now))
    if (then?.kept.epoch !== now.kept.epoch || then.bound?.signIn !== now.bound?.signIn) return 'leave'
    if (isOver(then, view)) return 'clear'
    return view.signIn?.person === now.kept.person ? 'bind' : 'leave'
  }
}

const some = (all: string[]): string[] => [...new Set(all)].slice(0, DEVICE_MARKS_ASKED)

async function settleNow(wanted: string[]): Promise<DeviceStoresView> {
  const seen = await held()
  const asked: DeviceStoresRequest = {
    signIns: some(seen.flatMap(({ bound }) => bound?.signIn ?? [])),
    apps: some([...wanted, ...seen.map(({ kept }) => kept.app)]),
  }
  const view = await call<DeviceStoresView>('post', '/device-stores', asked)
  const verdictOn = verdictsOn(seen, view)
  const { cleared, isEmpty } = await reread(PARTS, reading, (read, part) => {
    const stores = heldIn(read)
    const over = stores.filter((store) => {
      const verdict = verdictOn(store)
      if (verdict === 'clear') clearStore(part, store.kept)
      if (verdict === 'bind' && view.signIn) part('bound').put({ signIn: view.signIn.mark }, storeKey(store.kept))
      return verdict === 'clear'
    })
    if (view.signIn) part('about').put(view.signIn.person, PRESENT)
    else part('about').delete(PRESENT)
    return { cleared: over, isEmpty: over.length === stores.length }
  })
  cleared.forEach(({ kept }) => dropTrace(kept.person, kept.app))
  if (isEmpty && wanted.length === 0) holdsNothing()
  return view
}

let last: Promise<unknown> = Promise.resolve()

export function settle(wanted: string[] = []): Promise<DeviceStoresView> {
  const next = last.then(() => settleNow(wanted), () => settleNow(wanted))
  last = next
  return next
}

export async function emptyPerson(person: number): Promise<void> {
  await atOnce(PARTS, 'readwrite', (part) => clearPerson(part, person))
  dropTraces(person)
}
