import { expect, test } from 'vitest'
import type { DeviceStoresView } from '@/types/api'
import type { Kept } from './database.ts'
import { admitted } from './opening.ts'
import { StoreRefused } from './refused.ts'
import { newKey, seal, unseal } from './sealing.ts'
import { isOver, verdictsOn } from './settling.ts'

const MINE = { person: 1, app: 'notes' }
const keep = async (): Promise<Kept> => ({ ...MINE, epoch: 'e', key: await newKey(), installed: 5 })
const view = (changes: Partial<DeviceStoresView> = {}): DeviceStoresView => ({ signIn: { person: 1, mark: 'here' }, ended: [], apps: { notes: { reach: 'open', installed: 5 } }, ...changes })
const guest = { signIn: null, apps: {} }

test('a store ends only when its sign-in was ended on purpose, never because it is unknown', async () => {
  const held = { kept: await keep(), bound: { signIn: 'mine' } }

  expect(isOver(held, view())).toBe(false)
  expect(isOver(held, view(guest))).toBe(false)
  expect(isOver({ kept: held.kept }, view(guest))).toBe(false)
  expect(isOver(held, view({ ...guest, ended: ['mine'] }))).toBe(true)
  expect(isOver(held, view({ ended: ['another'] }))).toBe(false)
})

test('a store ends with its app, not when the app loses its right, is switched off or belongs to another person', async () => {
  const held = { kept: await keep(), bound: { signIn: 'mine' } }

  expect(isOver(held, view({ apps: { notes: { reach: 'gone', installed: null } } }))).toBe(true)
  expect(isOver(held, view({ apps: { notes: { reach: 'denied', installed: 5 } } }))).toBe(false)
  expect(isOver(held, view({ apps: { notes: { reach: 'denied', installed: 6 } } }))).toBe(true)
  expect(isOver(held, view({ apps: { notes: { reach: 'open', installed: 6 } } }))).toBe(true)
  expect(isOver(held, view({ apps: { notes: { reach: 'off', installed: 5 } } }))).toBe(false)
  expect(isOver(held, view({ signIn: { person: 2, mark: 'here' }, apps: { notes: { reach: 'gone', installed: null } } }))).toBe(false)
})

test('a store that stays is bound to the sign-in of now, and one of another person is left alone', async () => {
  const held = { kept: await keep(), bound: { signIn: 'mine' } }

  expect(verdictsOn([held], view())(held)).toBe('bind')
  expect(verdictsOn([held], view(guest))(held)).toBe('leave')
  expect(verdictsOn([held], view({ signIn: { person: 2, mark: 'here' } }))(held)).toBe('leave')
  expect(verdictsOn([held], view({ ended: ['mine'] }))(held)).toBe('clear')
})

test('a late answer changes no store that became another one meanwhile', async () => {
  const held = { kept: await keep(), bound: { signIn: 'mine' } }
  const verdictOn = verdictsOn([held], view({ ended: ['mine'], apps: { notes: { reach: 'gone', installed: null } } }))

  expect(verdictOn({ ...held, bound: { signIn: 'later' } })).toBe('leave')
  expect(verdictOn({ ...held, kept: { ...held.kept, epoch: 'f' } })).toBe('leave')
  expect(verdictsOn([], view())(held)).toBe('leave')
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
  expect(codeOf(view({ signIn: { person: 2, mark: 'here' } }))).toBe('ended')
  expect(codeOf(view({ apps: { notes: { reach: 'gone', installed: null } } }))).toBe('ended')
  expect(codeOf(view({ apps: { notes: { reach: 'off', installed: 5 } } }))).toBe('unavailable')
  expect(codeOf(view({ apps: { notes: { reach: 'denied', installed: 5 } } }))).toBe('unavailable')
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
