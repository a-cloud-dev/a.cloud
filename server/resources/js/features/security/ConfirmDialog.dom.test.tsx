import { router } from '@inertiajs/react'
import { act } from 'react'
import { afterEach, expect, test, vi } from 'vitest'
import { answerWith, draw, field, press } from '@/test-page'
import ConfirmDialog from './ConfirmDialog'

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 30)))

const has = (methods: object) => answerWith(() => ({ status: 200, data: JSON.stringify(methods) }))

afterEach(() => void vi.restoreAllMocks())

test('who only signs in over a provider is offered to sign in again', async () => {
  has({ password: false, code: false, passkey: false })
  const post = vi.spyOn(router, 'post').mockImplementation(() => {})
  await draw(<ConfirmDialog />)
  await settle()

  await press('Sign out and in again')

  expect(post).toHaveBeenCalledWith('/logout')
  expect(document.querySelector('input')).toBeNull()
})

test('only the ways the account has are offered', async () => {
  has({ password: false, code: true, passkey: false })
  await draw(<ConfirmDialog />)
  await settle()

  expect(field('Authenticator or recovery code')).toBeTruthy()
  expect(document.body.textContent).not.toContain('Current password')
  expect(document.querySelector('[role=radiogroup]')).toBeNull()
})

test('signing out and in again stays reachable beside a password', async () => {
  has({ password: true, code: false, passkey: false })
  const post = vi.spyOn(router, 'post').mockImplementation(() => {})
  await draw(<ConfirmDialog />)
  await settle()

  await press('Sign out and in again')

  expect(post).toHaveBeenCalledWith('/logout')
})
