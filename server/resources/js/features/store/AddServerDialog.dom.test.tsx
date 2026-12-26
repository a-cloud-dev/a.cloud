import { act } from 'react'
import { beforeEach, expect, test } from 'vitest'
import type { AdminServerNeedView, AdminServerView } from '@/types/api'
import { answerErrors, answerWith, control, draw, field, press, startPage, type } from '@/test-page'
import { AddServerDialog } from './AddServerDialog'

const NEED: AdminServerNeedView = { name: 'requests', many: true, why: 'Reads and changes issues', entries: [] }
const ENTERED: AdminServerView = { host: 'known.example.org', port: 443, inNetwork: false, hasOwnAuthority: false, addresses: [], reach: 'internet' }

beforeEach(startPage)

async function send() {
  await press('Add server')
  await act(() => new Promise<void>((done) => setTimeout(done, 20)))
}

test('a server is sent with its port as a number, and a refused address stays with its reason', async () => {
  const seen = answerWith(() => answerErrors({ value: 'This address cannot be reached.' }))
  await draw(<AddServerDialog id="tracker" need={NEED} entered={[]} onClose={() => undefined} />)
  expect(control('Add server').hasAttribute('disabled')).toBe(true)
  await type('Server name', 'issues.example.org')
  await type('Port', '8443')
  await send()

  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/admin/plugins/tracker/component-servers'), data: { need: 'requests', host: 'issues.example.org', port: 8443, inNetwork: false, ca: null } })
  expect(document.getElementById(field('Server name').getAttribute('aria-describedby') ?? '')?.textContent).toBe('This address cannot be reached.')
  expect(field('Server name').value).toBe('issues.example.org')
})

test('a server that stands in the list cannot be added again', async () => {
  await draw(<AddServerDialog id="tracker" need={NEED} entered={[ENTERED]} onClose={() => undefined} />)
  await type('Server name', 'known.example.org')

  expect(control('Add server').hasAttribute('disabled')).toBe(true)
})
