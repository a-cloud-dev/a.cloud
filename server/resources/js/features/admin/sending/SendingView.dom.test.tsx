import { act } from 'react'
import { beforeEach, expect, test } from 'vitest'
import type { OutgoingServerView } from '@/types/api'
import { answerErrors, answerFlash, answerWith, draw, press, startPage, type } from '@/test-page'
import { SendingView } from './SendingView'

const STORED: OutgoingServerView = { host: 'smtp.example.org', port: 587, username: 'relay', hasPassword: true, sender: 'cloud@example.org' }

beforeEach(startPage)

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 20)))

async function send(name: string) {
  await press(name)
  await settle()
}

test('saving without a new password keeps the stored one', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<SendingView server={STORED} />)
  await send('Save')

  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/admin/sending'), data: { host: STORED.host, port: 587, username: 'relay', sender: STORED.sender, password: null } })
})

test('a refused host says so at its field', async () => {
  answerWith(() => answerErrors({ host: 'invalid' }))
  const page = await draw(<SendingView server={STORED} />)
  await send('Save')

  expect(page.querySelector('input[name="host"]')?.getAttribute('aria-describedby')).toBeTruthy()
  expect(page.querySelector('[role="alert"]')?.textContent).toBe('This value is not valid')
})

test('the test sends the address and shows what the server answered', async () => {
  const seen = answerWith(() => answerFlash({ sendingTest: { ok: false, message: 'localhost did not answer' } }))
  const page = await draw(<SendingView server={STORED} />)
  await type('Send a test message to', ' ann@example.org ')
  await send('Test')

  expect(seen[0]).toMatchObject({ method: 'post', url: expect.stringContaining('/admin/sending/test'), data: { to: 'ann@example.org' } })
  expect(page.textContent).toContain('localhost did not answer')
})

test('a removal is asked first and then sent', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<SendingView server={STORED} />)
  await press('Remove')
  expect(seen).toEqual([])
  await act(async () => [...document.querySelectorAll('button')].filter((button) => button.textContent === 'Remove').at(-1)?.click())
  await settle()

  expect(seen[0]).toMatchObject({ method: 'delete', url: expect.stringContaining('/admin/sending') })
})
