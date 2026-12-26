import { expect, test } from 'vitest'
import type { NetworkAdminView } from '@/types/api'
import { answerWith, choose, control, draw, field, press, type } from '@/test-page'
import { NetworkView } from './NetworkView'

const PUBLIC = { id: 'public', label: 'Public', rank: 0, cidrs: [], proxyHeaderValue: '' }
const VPN = { id: 'vpn', label: 'VPN', rank: 10, cidrs: ['10.8.0.0/16'], proxyHeaderValue: 'vpn' }
const NETWORK: NetworkAdminView = {
  currentZone: { id: 'vpn', label: 'VPN', rank: 10 },
  boundByContainer: false,
  zones: [PUBLIC, VPN],
  policies: [{ targetKind: 'app', targetId: 'files', minZoneId: 'vpn', outsideUi: 'hide', maskMetadata: true, allowCrossZoneWriteOnly: false }],
  roles: ['web'],
  refused: [],
  blobBackend: 'local',
  eventBus: 'postgres',
}
const FILES = { targetKind: 'app', targetId: 'files', minZoneId: 'vpn', outsideUi: 'hide', maskMetadata: true, allowCrossZoneWriteOnly: false }

const stored = () => ({ status: 200, data: JSON.stringify({ ...NETWORK, zones: [PUBLIC, { ...VPN, label: 'Office' }] }) })

test('zones are sent as numbers and lists, and the page then shows what the server stored', async () => {
  const seen = answerWith(stored)
  await draw(<NetworkView network={NETWORK} />)
  await type('Label (vpn)', '  Home office ')
  const ranks = document.querySelectorAll<HTMLInputElement>('input[value="10"]')
  expect(ranks).toHaveLength(1)
  await press('Save zones')

  expect(seen[0]).toMatchObject({ method: 'put', url: '/admin/network/zones', data: { zones: [PUBLIC, { ...VPN, label: 'Home office' }] } })
  expect(field('Label (vpn)').value).toBe('Office')
})

test('only apps that differ from open to everyone are sent as policies', async () => {
  const seen = answerWith(stored)
  await draw(<NetworkView network={NETWORK} />)
  await press('Save exposure policies')

  expect(seen[0]).toMatchObject({ method: 'put', url: '/admin/network/policies', data: { policies: [FILES] } })
})

test('a chosen zone goes to the server with its app', async () => {
  const seen = answerWith(stored)
  await draw(<NetworkView network={NETWORK} />)
  await choose('Minimum zone', 'Public (public)')
  await press('Save exposure policies')

  expect(seen[0]?.data).toEqual({ policies: [{ ...FILES, minZoneId: 'public' }] })
})

test('a refused save keeps what was typed and can be tried again', async () => {
  answerWith(() => ({ status: 422, data: '{}' }))
  await draw(<NetworkView network={NETWORK} />)
  await type('Label (vpn)', 'Home')
  await press('Save zones')

  expect(field('Label (vpn)').value).toBe('Home')
  expect(control('Save zones').hasAttribute('disabled')).toBe(false)
})
