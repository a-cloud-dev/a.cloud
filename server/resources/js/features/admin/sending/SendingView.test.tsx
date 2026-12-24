import { renderToStaticMarkup } from 'react-dom/server'
import { http } from '@inertiajs/react'
import type { HttpRequestConfig } from '@inertiajs/core'
import { afterEach, expect, test } from 'vitest'
import type { OutgoingServerView, OutgoingTestView } from '@/types/api'
import { SendingView } from './SendingView'
import { sendingApi } from './sendingApi'

const STORED: OutgoingServerView = { host: 'email-smtp.eu-central-1.amazonaws.com', port: 587, username: 'AKIAEXAMPLE', hasPassword: true, sender: 'cloud@example.org' }
const PASSED: OutgoingTestView = { ok: true, message: '' }

const original = http.getClient()

afterEach(() => http.setClient(original))

function serve(replies: Record<string, unknown>): HttpRequestConfig[] {
  const seen: HttpRequestConfig[] = []
  http.setClient({
    request: async (config) => {
      seen.push(config)
      const reply = replies[`${config.method} ${config.url}`]
      return { status: reply === undefined ? 204 : 200, data: reply === undefined ? '' : JSON.stringify(reply), headers: {} }
    },
  })
  return seen
}

test('without a server the page says that nothing can be sent and offers no test', () => {
  const markup = renderToStaticMarkup(<SendingView server={null} />)
  expect(markup).toContain('Off: nothing can be sent.')
  expect(markup).toContain('Sender address')
  expect(markup).not.toContain('Send a test message to')
  expect(markup).not.toContain('Remove')
})

test('a stored server shows its address, keeps the password hidden and offers test and removal', () => {
  const markup = renderToStaticMarkup(<SendingView server={STORED} />)
  expect(markup).toContain('On: messages go out through email-smtp.eu-central-1.amazonaws.com.')
  expect(markup).toContain('value="email-smtp.eu-central-1.amazonaws.com"')
  expect(markup).toContain('value="cloud@example.org"')
  expect(markup).toContain('Stored. Leave empty to keep it.')
  expect(markup).toContain('Send a test message to')
  expect(markup).toContain('Remove')
})

test('saving without a new password keeps the stored one, and the test sends the address', async () => {
  const seen = serve({ 'put /admin/sending': STORED, 'post /admin/sending/test': PASSED })
  const body = { host: STORED.host, port: 465, username: STORED.username, sender: STORED.sender, password: null }
  await sendingApi.save(body)
  expect(seen[0]).toMatchObject({ method: 'put', url: '/admin/sending', data: body })
  expect(await sendingApi.test(' ann@example.org ')).toEqual(PASSED)
  expect(seen[1]).toMatchObject({ method: 'post', url: '/admin/sending/test', data: { to: 'ann@example.org' } })
  await sendingApi.remove()
  expect(seen[2]).toMatchObject({ method: 'delete', url: '/admin/sending' })
})
