import { act, type ReactElement } from 'react'
import { beforeEach, expect, test, vi } from 'vitest'
import type { SecurityOverview } from '@/types/api'
import { PasskeyLogin } from '@/features/sso/PasskeyLogin'
import { ChallengeForm } from '@/features/auth/ChallengeForm'
import { answerErrors, answerWith, draw, press, startPage } from '@/test-page'
import { PasskeysCard } from './PasskeysCard'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null, usePage: () => ({ props: {}, url: '/login/challenge' }) }))

const SECURITY: SecurityOverview = { hasPassword: true, twoFactorPolicy: 'optional', mustEnroll: false, totpEnabled: false, recoveryRemaining: 0, passkeys: [], notices: [], identities: [], linkable: [] }
const PLACES: [string, ReactElement][] = [
  ['Continue with a passkey', <PasskeyLogin login="anna" />],
  ['Use a passkey', <ChallengeForm challenge={{ hasTotp: false, hasPasskey: true }} />],
  ['Add a passkey', <PasskeysCard security={SECURITY} />],
]

vi.mock('@/ui/dom/passkey', async (original) => ({ ...(await original<typeof import('@/ui/dom/passkey')>()), createPasskey: () => Promise.resolve({ id: 'new' }) }))

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 20)))

beforeEach(startPage)

test.each(PLACES)('%s says when it did not work and may be tried again', async (button, place) => {
  const seen = answerWith(() => ({ status: 422, data: JSON.stringify({ code: 'passkey_unavailable', message: '' }) }))
  const page = await draw(place)
  await press(button)
  await settle()
  expect(page.textContent).toContain('The passkey could not be used.')
  await press(button)
  await settle()

  expect(seen).toHaveLength(2)
  expect(page.textContent).toContain('The passkey could not be used.')
})

test('a new passkey that the server refuses is named as not used', async () => {
  const seen = answerWith(({ url }) => (url?.endsWith('/options') ? { status: 200, data: '{}' } : answerErrors({ credential: 'passkey_invalid' })))
  const page = await draw(<PasskeysCard security={SECURITY} />)
  await press('Add a passkey')
  await settle()

  expect(seen).toHaveLength(2)
  expect(page.textContent).toContain('The passkey could not be used.')
})
