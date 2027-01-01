import { act, useState, type ReactNode } from 'react'
import { beforeEach, expect, test, vi } from 'vitest'
import type { AdminUser, TeamFolderView } from '@/types/api'
import { answerErrors, answerWith, control, draw, field, press, startPage, type } from '@/test-page'
import type { UserDialog } from './adminDialogState'
import { TeamFolderDialog } from './TeamFolderDialog'
import { TeamFoldersView } from './TeamFoldersView'
import { UserDialogs } from './UserDialogs'
import { UsersTable } from './users/UsersTable'

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()), Head: () => null,
  usePage: () => ({ props: { passwordMinLength: 16 }, url: '/admin/users' }),
}))

const ANNA: AdminUser = { id: 7, username: 'anna', displayName: 'Anna Weber', email: 'anna@example.org', isAdmin: true, isDisabled: false, emailConfirmed: true, usage: { used: 0, trashed: 0, quota: 2_000_000_000 }, createdAt: 0, title: '', department: '', titleFrom: null, departmentFrom: null }

beforeEach(startPage)

function Opener({ children }: { children: (close: () => void) => ReactNode }) {
  const [open, setOpen] = useState(false)
  return (
    <>
      <button onClick={() => setOpen(true)}>Open</button>
      {open ? children(() => setOpen(false)) : null}
    </>
  )
}

async function openUser(dialog: UserDialog) {
  await draw(<Opener>{(close) => <UserDialogs dialog={dialog} users={[]} teams={[]} onClose={close} />}</Opener>)
  control('Open').focus()
  await press('Open')
}

async function menu(name: string) {
  await act(async () => {
    control(name).focus()
    control(name).dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
  })
}

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 20)))
const errorAt = (label: string) => document.getElementById(field(label).getAttribute('aria-describedby') ?? '')?.textContent

async function send() {
  await act(async () => document.querySelector<HTMLElement>('[role="dialog"] button[type="submit"]')?.click())
  await settle()
}

test('a new user is sent with trimmed names, no email as none and the quota in bytes', async () => {
  const seen = answerWith(() => answerErrors({}))
  await openUser({ kind: 'create' })
  await type('Full name', ' Ben Fischer ')
  await type('Username', ' ben ')
  await type('Password', 'example-password')
  await send()

  expect(seen[0]).toMatchObject({ method: 'post', url: expect.stringContaining('/admin/users'), data: { username: 'ben', displayName: 'Ben Fischer', email: null, password: 'example-password', isAdmin: false, quotaBytes: null } })
  expect(document.querySelector('[role="dialog"]')).toBeNull()
  expect(document.activeElement).toBe(control('Open'))
})

test('a refused name stands at its field and the dialog stays with what was typed', async () => {
  answerWith(() => answerErrors({ username: 'already_exists' }))
  await openUser({ kind: 'create' })
  expect(document.activeElement).toBe(field('Full name'))
  await type('Full name', 'Ben Fischer')
  await type('Username', 'ben')
  await type('Password', 'example-password')
  await send()

  expect(errorAt('Username')).toBe('That name is already taken')
  expect(field('Full name').value).toBe('Ben Fischer')
  expect(control('Create user').hasAttribute('disabled')).toBe(false)
})

test('an existing user is shown and sent whole', async () => {
  const seen = answerWith(() => answerErrors({}))
  await openUser({ kind: 'edit', user: ANNA })
  await type('Full name', 'Anna Maria Weber')
  await send()

  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/admin/users/7'), data: { displayName: 'Anna Maria Weber', email: 'anna@example.org', isAdmin: true, isDisabled: false, quotaBytes: 2_000_000_000 } })
})

test('storage is a quick choice, a number with a unit or no limit', async () => {
  const seen = answerWith(() => answerErrors({}))
  const sent = async (change: () => Promise<void>) => {
    await openUser({ kind: 'edit', user: ANNA })
    await change()
    await send()
    return seen.at(-1)?.data
  }

  expect(await sent(() => press('50 GB'))).toMatchObject({ quotaBytes: 50_000_000_000 })
  expect(await sent(() => press('No limit'))).toMatchObject({ quotaBytes: null })
  expect(await sent(() => type('Storage limit', '7.5'))).toMatchObject({ quotaBytes: 7_500_000_000 })
  expect(await sent(async () => {
    await type('Storage limit', '2')
    await menu('GB')
    await press('TB')
  })).toMatchObject({ quotaBytes: 2_000_000_000_000 })
})

test('an amount that is no storage size is said at the field and never sent as no limit', async () => {
  for (const amount of ['0', '-5', 'abc', '5 GB', '0,000']) {
    const seen = answerWith(() => answerErrors({}))
    await openUser({ kind: 'edit', user: ANNA })
    await type('Storage limit', amount)

    expect(errorAt('Storage limit')).toBe('Enter a number above 0, or leave the field empty')
    expect(document.querySelector<HTMLInputElement>('input[name="quota"]')?.value).toBe('0')
    await send()
    expect(seen).toEqual([])
    await press('Cancel')
    await settle()
  }
})

test('an empty amount means no limit and a comma is a decimal point', async () => {
  const seen = answerWith(() => answerErrors({}))
  await openUser({ kind: 'edit', user: ANNA })
  await type('Storage limit', '1,5')
  await send()
  expect(seen.at(-1)?.data).toMatchObject({ quotaBytes: 1_500_000_000 })
  await openUser({ kind: 'edit', user: ANNA })
  await type('Storage limit', '')
  await send()
  expect(seen.at(-1)?.data).toMatchObject({ quotaBytes: null })
})

test('the row menu suspends an account without opening it, but not the own one', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<UsersTable selfId={1} users={[ANNA, { ...ANNA, id: 1, displayName: 'Ada Admin', username: 'admin' }]} onAct={() => undefined} />)

  await menu('Actions for Ada Admin')
  expect(() => control('Suspend account')).toThrow()
  await act(async () => void document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })))
  await menu('Actions for Anna Weber')
  await press('Suspend account')
  await settle()

  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringMatching(/\/admin\/users\/7\/suspension$/), data: { isSuspended: true } })
  expect(seen[0]?.data).toStrictEqual({ isSuspended: true })
})

test('a reset sends only the new password', async () => {
  const seen = answerWith(() => answerErrors({}))
  await openUser({ kind: 'reset', user: ANNA })
  await type('New password', 'example-password')
  await send()

  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/admin/users/7/password'), data: { password: 'example-password' } })
})

test('cancel closes without sending', async () => {
  const seen = answerWith(() => answerErrors({}))
  await openUser({ kind: 'create' })
  await press('Cancel')
  await settle()

  expect(seen).toEqual([])
  expect(document.querySelector('[role="dialog"]')).toBeNull()
})

const FOLDER: TeamFolderView = { id: 3, name: 'Design', nodeId: 9, quotaBytes: 2_000_000_000, used: 0, trashed: 0, deletedAt: null, leaving: null, groups: [] }

test('a refused name of a team folder stands at its field and the dialog stays', async () => {
  const seen = answerWith(() => answerErrors({ name: 'already_exists' }))
  await draw(<TeamFolderDialog folder={FOLDER} groups={[]} onClose={() => undefined} />)
  await type('Folder name', 'Sales')
  await send()

  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/admin/team-folders/3'), data: { name: 'Sales', quotaBytes: 2_000_000_000 } })
  expect(errorAt('Folder name')).toBe('That name is already taken')
  expect(field('Folder name').value).toBe('Sales')
})

test('a team folder is created with its quota in bytes, a refused name stands at its field', async () => {
  const answers = [answerErrors({ name: 'already_exists' }), answerErrors({})]
  const seen = answerWith(() => answers.shift() ?? answerErrors({}))
  await draw(<TeamFoldersView folders={[]} groups={[]} summary={{ used: 0, trashed: 0, diskFree: null, diskTotal: null, top: [], nearQuota: [] }} />)
  await press('Create team folder')
  await type('Folder name', 'Design')
  await send()
  expect(errorAt('Folder name')).toBe('That name is already taken')
  await send()

  expect(seen[1]).toMatchObject({ method: 'post', url: expect.stringContaining('/admin/team-folders'), data: { name: 'Design', quotaBytes: null } })
  expect(document.querySelector('[role="dialog"]')).toBeNull()
})
