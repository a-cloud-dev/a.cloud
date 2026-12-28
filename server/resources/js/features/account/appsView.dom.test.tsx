import { act } from 'react'
import { beforeEach, expect, test, vi } from 'vitest'
import { cancelConfirmation, usePendingConfirmation } from '@/http/confirmation'
import { answerErrors, answerWith, control, draw, field, press, startPage, type } from '@/test-page'
import { AppsView } from './AppsView'

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()), Head: () => null,
  usePage: () => ({ props: {}, url: '/account/apps' }),
}))

const MADE = { token: { id: 1, name: 'Laptop', createdAt: 1, lastUsedAt: null, lastIp: null, app: null }, secret: 'shown-once' }
const MAIL = { id: 'mail', name: 'Mail' }
const refused = (code: string) => ({ status: 422, data: JSON.stringify({ code, message: '' }) })

beforeEach(startPage)

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 20)))
const isOff = () => control('Create').hasAttribute('disabled')

async function create() {
  await act(async () => control('Create').click())
  await settle()
}

function Asking() {
  return usePendingConfirmation() ? <p id="asking">?</p> : null
}

test('the password is shown once, the name is empty again and the chosen app stays', async () => {
  const seen = answerWith((request) => (request.method === 'post' ? { status: 200, data: JSON.stringify(MADE) } : answerErrors({})))
  await draw(<AppsView tokens={[]} apps={[MAIL]} chosen="mail" address="https://cloud.example.com" />)
  expect(isOff()).toBe(true)
  await type('Name of the app or device', ' Laptop ')
  await create()

  expect(seen[0]?.data).toEqual({ name: 'Laptop', app: 'mail' })
  expect(field('Your new app password').value).toBe('shown-once')
  expect(field('Name of the app or device').value).toBe('')
  expect(document.body.textContent).toContain('Opens only this app')
  await press('Done')
  expect(document.body.textContent).not.toContain('Your new app password')
})

test('a refused name stays with its reason until it is changed', async () => {
  answerWith(() => refused('required'))
  await draw(<AppsView tokens={[]} apps={[]} chosen={null} address="https://cloud.example.com" />)
  await type('Name of the app or device', 'Laptop')
  await create()
  expect(field('Name of the app or device').value).toBe('Laptop')
  expect(field('Name of the app or device').getAttribute('aria-invalid')).toBe('true')
  await type('Name of the app or device', 'Laptop 2')

  expect(field('Name of the app or device').getAttribute('aria-invalid')).toBeNull()
})

test('who does not confirm may press the button again, and nothing is called an error', async () => {
  answerWith(() => refused('confirmation_required'))
  await draw(<><AppsView tokens={[]} apps={[]} chosen={null} address="https://cloud.example.com" /><Asking /></>)
  await type('Name of the app or device', 'Laptop')
  await create()
  expect(document.getElementById('asking')).not.toBeNull()
  expect(isOff()).toBe(true)
  await act(async () => cancelConfirmation())
  await settle()

  expect(isOff()).toBe(false)
  expect(field('Name of the app or device').getAttribute('aria-invalid')).toBeNull()
})

test('a phone is connected with a code, and the address stands there for apps that ask', async () => {
  const seen = answerWith((request) => (request.method === 'post' ? { status: 200, data: JSON.stringify({ ...MADE, qr: 'data:image/svg+xml;base64,PHN2Zy8+' }) } : answerErrors({})))
  await draw(<AppsView tokens={[]} apps={[]} chosen={null} address="https://cloud.example.com" />)
  expect(field('Server address, for apps that ask for it').value).toBe('https://cloud.example.com')

  await press('Show the code')
  await settle()

  expect(seen[0]?.data).toEqual({ name: 'Phone', app: null, phone: true })
  expect(document.querySelector('img')?.getAttribute('alt')).toBe('QR code that signs your phone in')
  await press('Done')
  expect(document.querySelector('img')).toBeNull()
})
