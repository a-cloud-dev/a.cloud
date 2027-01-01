import { act } from 'react'
import { beforeEach, expect, test } from 'vitest'
import type { DeletedAccountView } from '@/types/api'
import { answerErrors, answerWith, draw, press, startPage } from '@/test-page'
import { SnackbarHost } from '@/ui/Snackbar'
import { DeletedAccounts } from './DeletedAccounts'

const LEAVER: DeletedAccountView = { id: 9, username: 'leaver', displayName: 'Lea Verson', deletedAt: 0, purgeAt: 0, files: 1234, folders: 56, bytes: 10, leaving: null }

beforeEach(startPage)

const show = (accounts: DeletedAccountView[]) =>
  draw(
    <>
      <DeletedAccounts accounts={accounts} />
      <SnackbarHost />
    </>,
  )

test('an account that is being deleted says how far it is and offers nothing else', async () => {
  await show([{ ...LEAVER, leaving: { done: 1200, all: 4000, isStuck: false, nextAt: 0 } }])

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
  await show([{ ...LEAVER, leaving: { done: 0, all: 4000, isStuck: false, nextAt: 0 } }])
  expect(document.body.textContent).toContain('Being deleted: older versions first, then 4,000 files and folders. You can close this page.')
  expect(document.querySelector('[role="progressbar"]')?.hasAttribute('aria-valuenow')).toBe(false)

  await show([{ ...LEAVER, leaving: { done: 4000, all: 4000, isStuck: false, nextAt: 0 } }])
  expect(document.body.textContent).toContain('All files and folders are deleted. History, shares and notifications are being cleared.')
})

test('a deletion that is stuck says so and can be tried at once', async () => {
  const seen = answerWith(() => answerErrors({}))
  await show([{ ...LEAVER, leaving: { done: 1, all: 4, isStuck: true, nextAt: 60 } }])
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
