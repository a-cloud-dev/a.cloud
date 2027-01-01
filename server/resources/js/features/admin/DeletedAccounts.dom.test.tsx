import { act } from 'react'
import { beforeEach, expect, test } from 'vitest'
import type { AdminUser, DeletedAccountView, LeavingReceiverView } from '@/types/api'
import { answerErrors, answerWith, choose, control, draw, press, startPage } from '@/test-page'
import { SnackbarHost } from '@/ui/Snackbar'
import { DeletedAccounts } from './DeletedAccounts'

const LEAVER: DeletedAccountView = { id: 9, username: 'leaver', displayName: 'Lea Verson', deletedAt: 0, purgeAt: 0, files: 1234, folders: 56, bytes: 10, leaving: null }

const CAT: AdminUser = { id: 4, username: 'cat', displayName: 'Cat Taker', email: null, emailConfirmed: false, title: '', department: '', titleFrom: null, departmentFrom: null, isAdmin: false, isDisabled: false, usage: { used: 0, trashed: 0, quota: null }, createdAt: 0 }

const RECEIVER: LeavingReceiverView = { mode: 'user', id: 4, name: 'Cat Taker', isGone: false }

beforeEach(startPage)

const show = (accounts: DeletedAccountView[]) =>
  draw(
    <>
      <DeletedAccounts accounts={accounts} users={[CAT]} teams={[]} />
      <SnackbarHost />
    </>,
  )

test('an account that is being deleted says how far it is and offers nothing else', async () => {
  await show([{ ...LEAVER, leaving: { done: 1200, all: 4000, isStuck: false, hasAWayOut: false, nextAt: 0, receiver: null } }])

  expect(document.body.textContent).toContain('Being deleted: 1,200 of 4,000 files and folders. You can close this page.')
  expect(document.querySelector('[role="progressbar"]')?.getAttribute('aria-valuenow')).toBe('30')
  expect(document.querySelectorAll('button')).toHaveLength(0)
})

test('deleting for good asks first and names the person and what goes', async () => {
  const seen = answerWith(() => answerErrors({}))
  await show([LEAVER])

  await press('Delete for good')

  const dialog = document.querySelector('[role="dialog"]')
  expect(dialog?.textContent).toContain('Delete “Lea Verson” for good?')
  expect(dialog?.textContent).toContain('1,234 files and 56 folders are removed for good. This cannot be undone.')
  expect(seen).toHaveLength(0)

  await act(async () => [...(dialog?.querySelectorAll('button') ?? [])].at(-1)?.click())

  await expect.poll(() => seen[0]?.url).toMatch(/\/admin\/users\/9\/purge$/)
})

test('while versions or traces are cleared words say so and no bar stands still', async () => {
  await show([{ ...LEAVER, leaving: { done: 0, all: 4000, isStuck: false, hasAWayOut: false, nextAt: 0, receiver: null } }])
  expect(document.body.textContent).toContain('Being deleted: older versions first, then 4,000 files and folders. You can close this page.')
  expect(document.querySelector('[role="progressbar"]')?.hasAttribute('aria-valuenow')).toBe(false)

  await show([{ ...LEAVER, leaving: { done: 4000, all: 4000, isStuck: false, hasAWayOut: false, nextAt: 0, receiver: null } }])
  expect(document.body.textContent).toContain('All files and folders are deleted. History, shares and notifications are being cleared.')
})

test('a deletion that is stuck says so and can be tried at once', async () => {
  const seen = answerWith(() => answerErrors({}))
  await show([{ ...LEAVER, leaving: { done: 1, all: 4, isStuck: true, hasAWayOut: false, nextAt: 60, receiver: null } }])
  expect(document.body.textContent).toContain('Deleting is stuck. Nobody can sign in with this account.')

  await press('Try now')

  await expect.poll(() => seen[0]?.url).toMatch(/\/admin\/users\/9\/purge$/)
})

test('an account that is already being deleted cannot be restored and says so', async () => {
  answerWith(() => answerErrors({ user: 'account_being_deleted' }))
  await show([LEAVER])

  await press('Restore')

  await expect.poll(() => document.body.textContent).toContain('This is already being deleted and cannot be restored.')
})

test('a hand-over names who gets the files and how far it is', async () => {
  await show([{ ...LEAVER, leaving: { done: 0, all: 4000, isStuck: false, hasAWayOut: false, nextAt: 0, receiver: RECEIVER } }])
  expect(document.body.textContent).toContain('Going to Cat Taker: 0 of 4,000 files and folders. You can close this page.')
  expect(document.querySelectorAll('button')).toHaveLength(0)
})

test('a stuck hand-over is tried again for the same receiver', async () => {
  const seen = answerWith(() => answerErrors({}))
  await show([{ ...LEAVER, leaving: { done: 1, all: 4, isStuck: true, hasAWayOut: false, nextAt: 60, receiver: RECEIVER } }])

  await press('Try now')

  await expect.poll(() => seen[0]?.url).toMatch(/\/admin\/users\/9$/)
  expect(seen[0]?.data).toEqual({ mode: 'user', targetId: 4 })
})

test('without its receiver another one can be chosen or everything deleted', async () => {
  const seen = answerWith(() => answerErrors({}))
  await show([{ ...LEAVER, leaving: { done: 1, all: 4, isStuck: false, hasAWayOut: true, nextAt: 60, receiver: { ...RECEIVER, isGone: true } } }])
  expect(document.body.textContent).toContain('The receiver no longer exists. Nothing was deleted.')
  expect(control('Delete for good')).toBeTruthy()

  await press('Choose another receiver')
  await choose('Move to', 'Cat Taker')
  await press('Hand over')

  await expect.poll(() => seen[0]?.url).toMatch(/\/admin\/users\/9$/)
  expect(seen[0]?.data).toEqual({ mode: 'user', targetId: 4 })
})

test('a hand-over that keeps failing offers another try, another receiver and deleting', async () => {
  const seen = answerWith(() => answerErrors({}))
  await show([{ ...LEAVER, leaving: { done: 1, all: 4, isStuck: true, hasAWayOut: true, nextAt: 60, receiver: RECEIVER } }])
  expect(document.body.textContent).toContain('Handing over to Cat Taker has been failing for more than an hour. Nothing was lost.')
  expect(control('Choose another receiver')).toBeTruthy()
  expect(control('Delete for good')).toBeTruthy()

  await press('Try now')

  await expect.poll(() => seen[0]?.url).toMatch(/\/admin\/users\/9$/)
  expect(seen[0]?.data).toEqual({ mode: 'user', targetId: 4 })
})

test('deleting for good says that files already handed over go as well', async () => {
  const stopped = { done: 3, all: 4000, isStuck: true, hasAWayOut: true, nextAt: 60, receiver: RECEIVER }
  await show([{ ...LEAVER, leaving: stopped }])

  await press('Delete for good')

  expect(document.querySelector('[role="dialog"]')?.textContent).toContain('1,234 files and 56 folders are removed for good, including those already handed over. This cannot be undone.')
})
