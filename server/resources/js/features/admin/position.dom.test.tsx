import { act } from 'react'
import { beforeEach, expect, test, vi } from 'vitest'
import type { AdminUser } from '@/types/api'
import { translatorFor } from '@/i18n'
import { answerErrors, answerWith, control, draw, field, startPage, type } from '@/test-page'
import { UserDialogs } from './UserDialogs'
import { problemText } from './users/importModel'
import { UsersFilters } from './users/UsersFilters'
import { NO_FILTERS } from './users/usersQuery'
import { UsersTable } from './users/UsersTable'

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  usePage: () => ({ props: { me: { showsPosition: true }, passwordMinLength: 16 }, url: '/admin' }),
}))

const ANNA: AdminUser = { id: 7, username: 'anna', displayName: 'Anna Weber', email: null, isAdmin: false, isDisabled: false, emailConfirmed: true, usage: { used: 0, trashed: 0, quota: null }, createdAt: 0, title: 'Head of sales', department: 'Sales', titleFrom: null, departmentFrom: null }

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 20)))

beforeEach(startPage)

async function send() {
  await act(async () => document.querySelector<HTMLElement>('[role="dialog"] button[type="submit"]')?.click())
  await settle()
}

test('a title and a department are sent as typed and may be emptied', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<UserDialogs dialog={{ kind: 'edit', user: ANNA }} users={[]} teams={[]} onClose={() => undefined} />)
  await type('Job title', ' Head of Europe ')
  await type('Department', '')
  await send()

  expect(seen[0]?.data).toMatchObject({ title: 'Head of Europe', department: '' })
})

test('what single sign-on delivers is locked and says where it comes from', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<UserDialogs dialog={{ kind: 'edit', user: { ...ANNA, titleFrom: 'Entra', departmentFrom: '' } }} users={[]} teams={[]} onClose={() => undefined} />)
  const helper = (label: string) => document.getElementById(field(label).getAttribute('aria-describedby') ?? '')?.textContent

  expect(field('Job title').disabled).toBe(true)
  expect(helper('Job title')).toBe('Comes from Entra')
  expect(helper('Department')).toBe('Comes from single sign-on')
  await send()
  expect(seen[0]?.data).toMatchObject({ title: null, department: null })
})

test('the list of users is filtered by department', async () => {
  const onChange = vi.fn()
  await draw(<UsersFilters filters={NO_FILTERS} groups={[]} departments={['Kitchen', 'Sales']} onChange={onChange} />)
  await act(async () => {
    control('Department').focus()
    control('Department').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
  })
  await act(async () => [...document.querySelectorAll<HTMLElement>('[role^="menuitem"]')].find((item) => item.textContent === 'Sales')?.click())

  expect(onChange).toHaveBeenCalledWith({ ...NO_FILTERS, department: 'Sales' })
})

test('the filter is offered only where somebody has a department', async () => {
  const page = await draw(<UsersFilters filters={NO_FILTERS} groups={[]} departments={[]} onChange={() => undefined} />)
  expect(page.textContent).toContain('Role')
  expect(page.textContent).not.toContain('Department')
})

test('the table names title and department', async () => {
  const page = await draw(<UsersTable users={[ANNA]} onAct={() => undefined} />)
  expect(control('Actions for Anna Weber')).toBeTruthy()
  for (const text of ['Head of sales', 'Sales']) expect(page.textContent).toContain(text)
})

test('a list of people names a title or a department that is too long', () => {
  const t = translatorFor('en')
  const said = ['title', 'department'].map((name) => problemText(t, { field: name, code: 'too_long', detail: 'x' }))
  expect(said[0]).toContain('job title')
  expect(said[1]).toContain('department')
})
