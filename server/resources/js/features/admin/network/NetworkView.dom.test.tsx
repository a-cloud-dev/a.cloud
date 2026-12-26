import { act } from 'react'
import { beforeEach, expect, test } from 'vitest'
import type { NetworkAdminView } from '@/types/api'
import { answerErrors, answerWith, choose, control, draw, field, press, startPage, type } from '@/test-page'
import { NetworkView } from './NetworkView'

const PUBLIC = { id: 'public', label: 'Public', rank: 0, cidrs: [], proxyHeaderValue: '' }
const VPN = { id: 'vpn', label: 'VPN', rank: 10, cidrs: ['10.8.0.0/16'], proxyHeaderValue: 'vpn' }
const NETWORK: NetworkAdminView = {
  currentZone: { id: 'vpn', label: 'VPN', rank: 10 },
  boundByContainer: false,
  zones: [PUBLIC, VPN],
  policies: [{ targetKind: 'app', targetId: 'files', minZoneId: 'vpn', outsideUi: 'hide', maskMetadata: true, allowCrossZoneWriteOnly: false }],
  refused: ['198.51.100.0/24'],
  roles: ['web'],
  blobBackend: 'local',
  eventBus: 'postgres',
}
const FILES = { targetKind: 'app', targetId: 'files', minZoneId: 'vpn', outsideUi: 'hide', maskMetadata: true, allowCrossZoneWriteOnly: false }

const REFUSED = 'Public addresses of your own network (comma separated)'
const TYPED = '203.0.113.7/24'

const changed = { ...NETWORK, zones: [PUBLIC, { ...VPN, label: 'Office' }], refused: ['203.0.113.0/24'] }
const stored = () => {
  const answer = answerErrors({})
  const page: { props: object } = JSON.parse(answer.data)
  return { ...answer, data: JSON.stringify({ ...page, props: { errors: {}, network: changed } }) }
}

beforeEach(startPage)

async function save(name: string) {
  await press(name)
  await act(() => new Promise<void>((done) => setTimeout(done, 20)))
}

test('zones are sent as numbers and lists, and the page then shows what the server stored', async () => {
  const seen = answerWith(stored)
  await draw(<NetworkView network={NETWORK} />)
  await type('Label (vpn)', '  Home office ')
  const ranks = document.querySelectorAll<HTMLInputElement>('input[value="10"]')
  expect(ranks).toHaveLength(1)
  await save('Save zones')

  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/admin/network/zones'), data: { zones: [PUBLIC, { ...VPN, label: 'Home office' }] } })
  expect(field('Label (vpn)').value).toBe('Office')
})

test('only apps that differ from open to everyone are sent as policies', async () => {
  const seen = answerWith(stored)
  await draw(<NetworkView network={NETWORK} />)
  await save('Save exposure policies')

  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/admin/network/policies'), data: { policies: [FILES] } })
})

test('a chosen zone goes to the server with its app', async () => {
  const seen = answerWith(stored)
  await draw(<NetworkView network={NETWORK} />)
  await choose('Minimum zone', 'Public (public)')
  await save('Save exposure policies')

  expect(seen[0]?.data).toEqual({ policies: [{ ...FILES, minZoneId: 'public' }] })
})

test('refused networks are sent as a list, and the page then shows what the server stored', async () => {
  const seen = answerWith(stored)
  await draw(<NetworkView network={NETWORK} />)
  await type(REFUSED, ` ${TYPED} , `)
  await save('Save networks')

  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/admin/network/refused'), data: { refused: [TYPED] } })
  expect(field(REFUSED).value).toBe('203.0.113.0/24')
})

test('a refused save keeps what was typed, says so and can be tried again', async () => {
  answerWith(() => answerErrors({ refused: 'invalid' }))
  const page = await draw(<NetworkView network={NETWORK} />)
  await type('Label (vpn)', 'Home')
  await type(REFUSED, 'my network')
  await save('Save networks')

  expect(field(REFUSED).value).toBe('my network')
  expect(field('Label (vpn)').value).toBe('Home')
  expect(page.querySelector('[role="alert"]')?.textContent).toContain('Check the addresses')
  expect(control('Save networks').hasAttribute('disabled')).toBe(false)
})

test('what was typed never enters the history of the browser', async () => {
  answerWith(() => answerErrors({ refused: 'invalid' }))
  await draw(<NetworkView network={NETWORK} />)
  await type(REFUSED, TYPED)
  await save('Save networks')

  expect(JSON.stringify(window.history.state)).not.toContain(TYPED)
})
