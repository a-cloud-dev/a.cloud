import { act } from 'react'
import { beforeEach, expect, test } from 'vitest'
import type { AdminUser, LeftThingDelay, LeftThingState, UnmanagedResourceView } from '@/types/api'
import { answerErrors, answerWith, control, draw, press, startPage } from '@/test-page'
import { UnmanagedThings } from './UnmanagedThings'

const ANNA: AdminUser = { id: 7, username: 'anna', displayName: 'Anna Weber', email: null, isAdmin: false, isDisabled: false, emailConfirmed: true, usage: { used: 0, trashed: 0, quota: null }, createdAt: 0, title: '', department: '', titleFrom: null, departmentFrom: null }
const PLAN: UnmanagedResourceView = { id: 41, app: 'Notes', kind: 'note', number: '3', createdAt: 1_700_000_000, sharedWith: ['Carol', 'Pilots'], isUnanswered: false, left: null, moreOfApp: 0 }
const MAIL: UnmanagedResourceView = { ...PLAN, id: 42, app: 'Mail', kind: 'mailbox', number: null, sharedWith: [], left: { name: 'anna@example.org', size: 2048, at: 1_700_000_000, state: 'undecided', delay: null, mayBeDone: false } }
const decided = (state: LeftThingState, delay: LeftThingDelay | null, mayBeDone = false): UnmanagedResourceView => ({ ...MAIL, left: { name: 'anna@example.org', size: 2048, at: 1_700_000_000, state, delay, mayBeDone } })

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

test('what an app left is shown with its app, name, kind, size and day', async () => {
  await draw(<UnmanagedThings things={[MAIL]} users={[ANNA]} />)

  expect(said()).toMatch(/Mail: anna@example\.orgmailbox · 2(\.\d)? [kK]i?B · Kept since .*2023/)
})

test('deleting what an app left asks first and names it', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<UnmanagedThings things={[MAIL]} users={[ANNA]} />)

  await press('Delete')
  expect(seen).toHaveLength(0)
  expect(said()).toContain('Delete “Mail: anna@example.org”?')
  const buttons = [...document.querySelectorAll<HTMLButtonElement>('[role="dialog"] button')]
  await act(async () => buttons.find((one) => one.textContent === 'Delete')?.click())

  expect(seen[0]).toMatchObject({ method: 'delete', url: expect.stringContaining('/admin/iam/plugin-resources/42') })
})

test('only what an app left can be deleted', async () => {
  await draw(<UnmanagedThings things={[PLAN]} users={[ANNA]} />)

  expect(() => control('Delete')).toThrow()
})

test('a decision stands and the row says what it waits for', async () => {
  await draw(<UnmanagedThings things={[decided('deleting', 'noAnswer'), { ...decided('handingOver', 'appIsOff'), id: 43 }]} users={[ANNA]} />)

  expect(said()).toContain('Being deleted. Mail has not answered yet')
  expect(said()).toContain('Being handed over. This continues when Mail is turned on again')
  expect(() => control('Hand over')).toThrow()
  expect(() => control('Delete')).toThrow()
})

test('a decision can be taken back while the app has not answered', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<UnmanagedThings things={[decided('deleting', null)]} users={[ANNA]} />)

  await press('Take back')

  expect(seen[0]).toMatchObject({ method: 'delete', url: expect.stringContaining('/admin/iam/plugin-resources/42/decision') })
})

test('before taking back it is said that the app may already have done it', async () => {
  await draw(<UnmanagedThings things={[decided('deleting', 'noAnswer', true)]} users={[ANNA]} />)

  expect(said()).toContain('Mail has not answered yet. The app may already have carried this out')
  expect(control('Take back')).toBeTruthy()
})

test('the rest of a long list is counted for its app', async () => {
  await draw(<UnmanagedThings things={[{ ...MAIL, moreOfApp: 12 }, PLAN]} users={[ANNA]} />)

  expect(said()).toContain('and 12 more from Mail')
  expect(said()).not.toContain('more from Notes')
})

test('what an app never answered about says so and can be decided', async () => {
  const lone: UnmanagedResourceView = { ...MAIL, isUnanswered: true, left: { name: null, size: null, at: 1_700_000_000, state: 'undecided', delay: null, mayBeDone: false } }
  await draw(<UnmanagedThings things={[lone]} users={[ANNA]} />)

  expect(said()).toMatch(/Mail: mailbox.*Kept since .*2023\. Mail has not answered yet/)
  expect(control('Hand over')).toBeTruthy()
  expect(control('Delete')).toBeTruthy()

  await draw(<UnmanagedThings things={[{ ...PLAN, isUnanswered: true }]} users={[ANNA]} />)
  expect(said()).toMatch(/shared with Carol, Pilots\. Notes has not answered yet/)
})
