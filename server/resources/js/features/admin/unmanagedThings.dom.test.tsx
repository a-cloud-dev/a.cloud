import { act } from 'react'
import { beforeEach, expect, test } from 'vitest'
import type { AdminUser, UnmanagedResourceView } from '@/types/api'
import { answerErrors, answerWith, control, draw, press, startPage } from '@/test-page'
import { UnmanagedThings } from './UnmanagedThings'

const ANNA: AdminUser = { id: 7, username: 'anna', displayName: 'Anna Weber', email: null, isAdmin: false, isDisabled: false, emailConfirmed: true, usage: { used: 0, trashed: 0, quota: null }, createdAt: 0 }
const PLAN: UnmanagedResourceView = { id: 41, app: 'Notes', kind: 'note', number: '3', createdAt: 1_700_000_000, sharedWith: ['Carol', 'Pilots'] }

beforeEach(startPage)

const said = () => document.body.textContent ?? ''

test('nothing is said while everything has somebody who manages it', async () => {
  await draw(<UnmanagedThings things={[]} users={[ANNA]} />)

  expect(said()).toBe('')
})

test('a thing nobody can manage is handed over to a chosen person', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<UnmanagedThings things={[PLAN]} users={[ANNA]} />)
  expect(said()).toContain('Notes: note 3')
  expect(said()).toMatch(/Created on .*2023, shared with Carol, Pilots/)

  await press('Hand over')
  await act(async () => {
    control('—').focus()
    control('—').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
  })
  await press('Anna Weber')
  const buttons = [...document.querySelectorAll<HTMLButtonElement>('[role="dialog"] button')]
  await act(async () => buttons.find((one) => one.textContent === 'Hand over')?.click())

  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/admin/iam/plugin-resources/41/manager'), data: { kind: 'user', id: 7 } })
})

test('a name an app gave as the id is not shown', async () => {
  await draw(<UnmanagedThings things={[{ ...PLAN, number: null, sharedWith: [] }]} users={[ANNA]} />)

  expect(said()).toMatch(/Notes: noteCreated on .*2023Hand over/)
})
