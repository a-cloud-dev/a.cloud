import type { DeviceStoresRequest, DeviceStoresView } from '@/types/api'
import { call } from '@/http/client'
import { DEVICE_MARKS_ASKED } from '../../limits.ts'
import { after, atOnce, clearPerson, clearStore, PARTS, PRESENT, storeKey, type Bound, type Kept } from './database.ts'
import { dropTrace, dropTraces, holdsNothing } from './traces.ts'

type Held = { kept: Kept; bound?: Bound }

async function held(): Promise<Held[]> {
  const read = await atOnce(['stores', 'bound', 'usage'], 'readonly', (part) => ({
    stores: part('stores').getAll(),
    names: part('bound').getAllKeys(),
    bound: part('bound').getAll(),
    used: part('usage').getAllKeys(),
  }))
  const stores: Kept[] = read.stores.result
  const bound: Bound[] = read.bound.result
  const at = new Map(read.names.result.map((key, index) => [String(key), bound[index]]))
  const living = new Set(stores.map(({ person, app, epoch }) => String([person, app, epoch])))
  const orphans = read.used.result.filter((key) => !living.has(String(key)))
  if (orphans.length > 0) await sweep(orphans)
  return stores.map((kept) => ({ kept, bound: at.get(String(storeKey(kept))) }))
}

const sweep = (orphans: IDBValidKey[]) =>
  atOnce(['usage', 'values'], 'readwrite', (part) => {
    for (const key of orphans) {
      if (!Array.isArray(key)) continue
      part('usage').delete(key)
      part('values').delete(after(key))
    }
  })

export function isOver({ kept, bound }: Held, { now, signIn, standing, apps }: DeviceStoresView): boolean {
  if (!bound) return true
  if (!standing.includes(bound.signIn) && now < bound.keptUntil) return true
  if (signIn?.person !== kept.person) return false
  const app = apps[kept.app]
  return app !== undefined && (app.reach === 'gone' || app.installed !== kept.installed)
}

const some = (all: string[]): string[] => [...new Set(all)].slice(0, DEVICE_MARKS_ASKED)

async function settleNow(wanted: string[]): Promise<DeviceStoresView> {
  const stores = await held()
  const asked: DeviceStoresRequest = {
    signIns: some(stores.flatMap(({ bound }) => bound?.signIn ?? [])),
    apps: some([...wanted, ...stores.map(({ kept }) => kept.app)]),
  }
  const view = await call<DeviceStoresView>('post', '/device-stores', asked)
  const over = stores.filter((store) => (!store.bound || asked.signIns.includes(store.bound.signIn)) && isOver(store, view)).map(({ kept }) => kept)
  const person = view.signIn?.person
  await atOnce(PARTS, 'readwrite', (part) => {
    over.forEach((kept) => clearStore(part, kept))
    if (person !== undefined) part('about').put(person, PRESENT)
  })
  over.forEach((kept) => dropTrace(kept.person, kept.app))
  if (over.length === stores.length && wanted.length === 0) holdsNothing()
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
