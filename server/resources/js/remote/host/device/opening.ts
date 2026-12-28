import type { DeviceStoresView } from '@/types/api'
import { atOnce, clearStore, leftKey, PARTS, PRESENT, storeKey, usageKey, type Bound, type Kept, type Parts } from './database.ts'
import { StoreRefused } from './refused.ts'
import { newKey, type Place } from './sealing.ts'
import { settle } from './settling.ts'
import { leavesTrace, leaveTrace } from './traces.ts'

export type Owner = Omit<Place, 'epoch'>
type Admitted = { installed: number; bound: Bound }

export function admitted({ signIn, apps }: DeviceStoresView, { person, app }: Owner): Admitted {
  if (signIn === null) throw new StoreRefused('unavailable', 'nobody is signed in')
  const mine = apps[app]
  if (signIn.person !== person || mine === undefined || mine.installed === null || mine.reach === 'gone') throw new StoreRefused('ended')
  if (mine.reach === 'off') throw new StoreRefused('unavailable', 'the app cannot be opened here')
  return { installed: mine.installed, bound: { signIn: signIn.mark, keptUntil: signIn.keptUntil } }
}

export const standing = (part: Parts, owner: Owner) => ({ kept: part('stores').get(storeKey(owner)), present: part('about').get(PRESENT) })

export function stillOurs({ kept, present }: ReturnType<typeof standing>, place: Place): Kept {
  const found: Kept | undefined = kept.result
  if (found?.epoch === place.epoch && present.result === place.person) return found
  throw new StoreRefused(!found && leavesTrace(place.person, place.app) ? 'emptied' : 'ended')
}

async function create(owner: Owner, { installed, bound }: Admitted, left: unknown, anew: boolean): Promise<string> {
  const made: Kept = { ...owner, epoch: crypto.randomUUID(), key: await newKey(), installed }
  const seen = await atOnce(PARTS, 'readwrite', (part) => {
    if (anew) clearStore(part, owner)
    part('stores').add(made, storeKey(owner)).onerror = (event) => {
      event.preventDefault()
      event.stopPropagation()
    }
    part('bound').put(bound, storeKey(owner))
    part('usage').put({ bytes: 0, count: 0 }, usageKey(made))
    return { kept: part('stores').get(storeKey(owner)), left: part('about').get(leftKey(owner.person)) }
  })
  if (seen.left.result !== left) {
    await atOnce(PARTS, 'readwrite', (part) => clearStore(part, owner))
    throw new StoreRefused('ended')
  }
  leaveTrace(owner.person, owner.app)
  const kept: Kept = seen.kept.result
  return kept.epoch
}

export async function begin(owner: Owner, known: string | undefined, anew: boolean): Promise<string> {
  const { person, app } = owner
  const before = await atOnce(['about'], 'readonly', (part) => part('about').get(leftKey(person)))
  const allowed = admitted(await settle([app]), owner)
  if (anew) return create(owner, allowed, before.result, true)
  const found = await atOnce(['stores', 'bound', 'about'], 'readonly', (part) => ({ ...standing(part, owner), bound: part('bound').get(storeKey(owner)) }))
  if (known !== undefined) return stillOurs(found, { ...owner, epoch: known }).epoch
  const kept: Kept | undefined = found.kept.result
  if (!kept && leavesTrace(person, app)) throw new StoreRefused('emptied')
  if (!kept) return create(owner, allowed, before.result, false)
  const earlier: Bound | undefined = found.bound.result
  if (!earlier || allowed.bound.keptUntil >= earlier.keptUntil) await atOnce(['bound'], 'readwrite', (part) => part('bound').put(allowed.bound, storeKey(owner)))
  leaveTrace(person, app)
  return kept.epoch
}
