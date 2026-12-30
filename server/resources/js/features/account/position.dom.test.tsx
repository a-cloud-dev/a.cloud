import { act } from 'react'
import { beforeEach, expect, test } from 'vitest'
import type { Me, ProfileView } from '@/types/api'
import { answerErrors, answerWith, draw, field, press, startPage, type } from '@/test-page'
import { IdentityCard } from './IdentityCard'

const ME: Me = { id: 1, username: 'anna', displayName: 'Anna Weber', email: null, emailConfirmed: true, isAdmin: false, usage: { used: 0, trashed: 0, quota: null }, startPage: 'home', timeZone: '', avatarVersion: null, showsPosition: true, title: 'Cook' }
const PROFILE: ProfileView = { timeZone: '', avatarVersion: null, deleteWithPassword: true, canEditIdentity: true, canEditPosition: false, title: 'Cook', department: '', titleFrom: null, departmentFrom: null }

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 20)))
const helper = (label: string) => document.getElementById(field(label).getAttribute('aria-describedby') ?? '')?.textContent

beforeEach(startPage)

test('a person sees the own title and changes it only when allowed', async () => {
  const seen = answerWith(() => answerErrors({}))
  const page = await draw(<IdentityCard me={ME} profile={PROFILE} />)
  expect(field('Job title').disabled).toBe(true)
  expect(helper('Job title')).toBe('Set by an administrator')
  expect(page.textContent).not.toContain('Department')
  await type('Full name', 'Anna Berg')
  await press('Save')
  await settle()

  expect(seen[0]?.data).toMatchObject({ displayName: 'Anna Berg', title: null, department: null })
})

test('where people may change it, only what sign-on delivers stays locked', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<IdentityCard me={ME} profile={{ ...PROFILE, canEditPosition: true, titleFrom: 'Entra' }} />)
  expect(field('Job title').disabled).toBe(true)
  expect(helper('Job title')).toBe('Comes from Entra')
  await type('Department', 'Kitchen')
  await press('Save')
  await settle()

  expect(seen[0]?.data).toMatchObject({ title: null, department: 'Kitchen' })
})

test('without an app that needs them, title and department are not there', async () => {
  const page = await draw(<IdentityCard me={{ ...ME, showsPosition: false }} profile={{ ...PROFILE, canEditPosition: true }} />)

  expect(page.textContent).not.toContain('Job title')
  expect(page.textContent).not.toContain('Department')
})
