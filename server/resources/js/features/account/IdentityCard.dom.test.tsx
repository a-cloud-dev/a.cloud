import { act } from 'react'
import { beforeEach, expect, test } from 'vitest'
import type { Me, ProfileView } from '@/types/api'
import { answerErrors, answerWith, control, draw, field, press, startPage, type } from '@/test-page'
import { later } from '@/ui/timers'
import { IdentityCard } from './IdentityCard'

const ME: Me = { id: 1, username: 'anna', displayName: 'Anna Weber', email: 'anna@example.org', emailConfirmed: true, isAdmin: false, usage: { used: 0, trashed: 0, quota: null }, startPage: 'home', timeZone: '', avatarVersion: null }
const PROFILE: ProfileView = { timeZone: '', avatarVersion: null, hasPassword: true, canEditIdentity: true }

const settle = () => act(() => new Promise<void>((done) => void later(done, 20)))

beforeEach(startPage)

test('only a changed profile can be saved, an emptied address is sent as none', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<IdentityCard me={ME} profile={PROFILE} />)
  expect(control('Save').hasAttribute('disabled')).toBe(true)
  await type('Email address', ' ')
  await press('Save')
  await settle()

  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/account/profile'), data: { displayName: 'Anna Weber', email: null, timeZone: '' } })
})

test('a refused address is marked and stays as typed', async () => {
  answerWith(() => answerErrors({ email: 'already_exists' }))
  await draw(<IdentityCard me={ME} profile={PROFILE} />)
  await type('Email address', 'ben@example.org')
  await press('Save')
  await settle()

  expect(field('Email address').value).toBe('ben@example.org')
  expect(field('Email address').getAttribute('aria-invalid')).toBe('true')
  expect(control('Save').hasAttribute('disabled')).toBe(false)
})
