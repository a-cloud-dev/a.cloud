import { expect, test } from 'vitest'
import type { OfficeEngineEditor } from '@/features/office/light'
import { bundledEngine } from '@/ui/editor/engine/assets'
import { creations } from './create'

const office = ['document', 'spreadsheet', 'presentation'] as const
const editors = office.map((id): OfficeEngineEditor => ({ id, mode: 'engine', access: { state: 'available' } }))

test('New offers each available Office format once, even without calling enabled', () => {
  for (const calls of [false, true]) {
    const ids = creations(calls, [], editors).map((entry) => entry.id)
    expect(ids.slice(0, 3)).toEqual(office)
    expect(new Set(ids).size).toBe(ids.length)
  }
})

test('New excludes missing, non-engine and zone-restricted Office engines', () => {
  const editors: OfficeEngineEditor[] = [
    { id: 'document', mode: 'remote-ui', access: { state: 'available' } },
    { id: 'spreadsheet', mode: 'engine', access: { state: 'zoneRestricted', requiredZone: 'vpn', zoneLabel: 'VPN' } },
    { id: 'presentation', mode: 'engine', access: { state: 'available' } },
  ]
  const visible = creations(false, [], editors).map(({ id }) => id)
  expect(visible.filter((id) => office.some((kind) => kind === id))).toEqual(office.filter((id) => id === 'presentation' || bundledEngine(id)))
  expect(creations(false).map(({ id }) => id).filter((id) => office.some((kind) => kind === id))).toEqual(office.filter((id) => bundledEngine(id)))
})

test('New respects disabled apps and covers every suite app', () => {
  const all = creations(true, [], editors).map((entry) => entry.id)
  expect(all).toEqual(['document', 'spreadsheet', 'presentation', 'mail', 'chat', 'meeting', 'event', 'wiki', 'contact', 'issue'])
  const filtered = creations(true, ['files', 'mail', 'wiki', 'projects'], editors).map((entry) => entry.id)
  expect(filtered).toEqual(['chat', 'meeting', 'event', 'contact'])
})
