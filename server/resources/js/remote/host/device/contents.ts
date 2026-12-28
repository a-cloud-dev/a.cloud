import { DEVICE_STORE_BYTES, DEVICE_STORE_VALUES } from '../../limits.ts'
import type { Change } from './asked.ts'
import { atOnce, usageKey, valueKey, valuesOf, type Usage } from './database.ts'
import { standing, stillOurs } from './opening.ts'
import { StoreRefused } from './refused.ts'
import { seal, sizeOf, sizeOfSealed, unseal, type Place, type Sealed } from './sealing.ts'

const NOTHING: Usage = { bytes: 0, count: 0 }

const total = (sizes: number[]): number => sizes.reduce((sum, size) => sum + size, 0)

export async function readValues(place: Place, names: string[]): Promise<({ bytes: ArrayBuffer } | null)[]> {
  const read = await atOnce(['stores', 'about', 'values'], 'readonly', (part) => ({ ...standing(part, place), values: names.map((name) => part('values').get(valueKey(place, name))) }))
  const { key } = stillOurs(read, place)
  return Promise.all(
    names.map(async (name, index) => {
      const sealed: Sealed | undefined = read.values[index]?.result
      return sealed ? { bytes: await unseal(key, place, name, sealed) } : null
    }),
  )
}

export async function readNames(place: Place, prefix: string): Promise<string[]> {
  const read = await atOnce(['stores', 'about', 'values'], 'readonly', (part) => ({ ...standing(part, place), names: part('values').getAllKeys(valuesOf(place)) }))
  stillOurs(read, place)
  return read.names.result.flatMap((key) => (Array.isArray(key) ? String(key[3]) : [])).filter((name) => name.startsWith(prefix))
}

export function usageAfter(used: Usage, replaced: number[], put: Change['put']): Usage {
  const bytes = used.bytes + total(put.map(([name, value]) => sizeOf(name, value.byteLength))) - total(replaced)
  const count = used.count + put.length - replaced.length
  if (put.length > 0 && (bytes > DEVICE_STORE_BYTES || count > DEVICE_STORE_VALUES)) throw new StoreRefused('full')
  return { bytes, count }
}

export async function writeChange(place: Place, asked: Change): Promise<void> {
  const touched = [...asked.put.map(([name]) => name), ...asked.delete]
  const read = await atOnce(['stores', 'about', 'usage', 'values'], 'readonly', (part) => ({ ...standing(part, place), usage: part('usage').get(usageKey(place)), values: touched.map((name) => part('values').get(valueKey(place, name))) }))
  const { key } = stillOurs(read, place)
  const used: Usage | undefined = read.usage.result
  const replaced = touched.flatMap((name, index) => {
    const sealed: Sealed | undefined = read.values[index]?.result
    return sealed ? [sizeOfSealed(name, sealed)] : []
  })
  const usage = usageAfter(used ?? NOTHING, replaced, asked.put)
  const sealed = await Promise.all(asked.put.map(async ([name, bytes]) => ({ name, value: await seal(key, place, name, bytes) })))
  const written = await atOnce(['stores', 'about', 'usage', 'values'], 'readwrite', (part) => {
    sealed.forEach(({ name, value }) => part('values').put(value, valueKey(place, name)))
    asked.delete.forEach((name) => part('values').delete(valueKey(place, name)))
    part('usage').put(usage, usageKey(place))
    return standing(part, place)
  })
  if (written.kept.result?.epoch !== place.epoch) await forgetValues(place)
  stillOurs(written, place)
}

const forgetValues = (place: Place) =>
  atOnce(['usage', 'values'], 'readwrite', (part) => {
    part('usage').delete(usageKey(place))
    part('values').delete(valuesOf(place))
  })
