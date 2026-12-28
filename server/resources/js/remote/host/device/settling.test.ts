import { expect, test } from 'vitest'
import type { DeviceStoresView } from '@/types/api'
import type { Kept } from './database.ts'
import { admitted } from './opening.ts'
import { StoreRefused } from './refused.ts'
import { newKey, seal, unseal } from './sealing.ts'
import { isOver } from './settling.ts'

const MINE = { person: 1, app: 'notes' }
const keep = async (): Promise<Kept> => ({ ...MINE, epoch: 'e', key: await newKey(), installed: 5 })
const view = (changes: Partial<DeviceStoresView> = {}): DeviceStoresView => ({ now: 100, signIn: { person: 1, mark: 'here', keptUntil: 900 }, standing: ['mine'], apps: { notes: { reach: 'open', installed: 5 } }, ...changes })
const guest = { signIn: null, apps: {} }

test('a store ends with its sign-in and outlives a session that only ran out', async () => {
  const held = { kept: await keep(), bound: { signIn: 'mine', keptUntil: 500 } }

  expect(isOver(held, view())).toBe(false)
  expect(isOver(held, view(guest))).toBe(false)
  expect(isOver(held, view({ ...guest, standing: [] }))).toBe(true)
  expect(isOver(held, view({ ...guest, standing: [], now: 500 }))).toBe(false)
  expect(isOver({ kept: held.kept }, view())).toBe(true)
})

test('a store ends with its app, not when the app is switched off or belongs to another person', async () => {
  const held = { kept: await keep(), bound: { signIn: 'mine', keptUntil: 500 } }

  expect(isOver(held, view({ apps: { notes: { reach: 'gone', installed: null } } }))).toBe(true)
  expect(isOver(held, view({ apps: { notes: { reach: 'open', installed: 6 } } }))).toBe(true)
  expect(isOver(held, view({ apps: { notes: { reach: 'off', installed: 5 } } }))).toBe(false)
  expect(isOver(held, view({ signIn: { person: 2, mark: 'here', keptUntil: 900 }, apps: { notes: { reach: 'gone', installed: null } } }))).toBe(false)
})

test('only the person of the page, for an app they may open, is admitted', () => {
  const codeOf = (seen: DeviceStoresView) => {
    try {
      return admitted(seen, MINE).installed
    } catch (cause) {
      return cause instanceof StoreRefused ? cause.code : cause
    }
  }
  expect(codeOf(view())).toBe(5)
  expect(codeOf(view(guest))).toBe('unavailable')
  expect(codeOf(view({ signIn: { person: 2, mark: 'here', keptUntil: 900 } }))).toBe('ended')
  expect(codeOf(view({ apps: { notes: { reach: 'gone', installed: null } } }))).toBe('ended')
  expect(codeOf(view({ apps: { notes: { reach: 'off', installed: 5 } } }))).toBe('unavailable')
  expect(codeOf(view({ apps: {} }))).toBe('ended')
})

test('a sealed value opens only at its own place and under its own name', async () => {
  const key = await newKey()
  const place = { ...MINE, epoch: 'e' }
  const value = new Uint8Array([1, 2, 3])
  const sealed = await seal(key, place, 'a', value)
  const again = await seal(key, place, 'a', value)

  expect(new Uint8Array(await unseal(key, place, 'a', sealed))).toEqual(value)
  expect(again.iv).not.toEqual(sealed.iv)
  expect(key.extractable).toBe(false)
  const wrong: [Parameters<typeof unseal>[1], string][] = [[place, 'b'], [{ ...place, person: 2 }, 'a'], [{ ...place, app: 'mail' }, 'a'], [{ ...place, epoch: 'f' }, 'a']]
  for (const [at, name] of wrong) await expect(unseal(key, at, name, sealed)).rejects.toMatchObject({ code: 'damaged' })
  await expect(unseal(await newKey(), place, 'a', sealed)).rejects.toMatchObject({ code: 'damaged' })
  await expect(unseal(key, place, 'a', { ...sealed, iv: again.iv })).rejects.toMatchObject({ code: 'damaged' })
})
