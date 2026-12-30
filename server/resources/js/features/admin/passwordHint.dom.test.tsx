import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, test, vi } from 'vitest'
import type { AdminUser } from '@/types/api'
import { UserDialogs } from './UserDialogs'
import type { UserDialog } from './adminDialogState'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  usePage: () => ({ props: { passwordMinLength: 16 }, url: '/admin/users' }),
}))

const person: AdminUser = { id: 2, username: 'ben', displayName: 'Ben', email: null, emailConfirmed: false, isAdmin: false, isDisabled: false, usage: { used: 0, trashed: 0, quota: null }, createdAt: 1_700_000_000, title: '', department: '', titleFrom: null, departmentFrom: null }
const dialogs: UserDialog[] = [{ kind: 'create' }, { kind: 'reset', user: person }]

test.each(dialogs)('the dialog $kind names the length the server asks for', async (dialog) => {
  const root = createRoot(document.body.appendChild(document.createElement('div')))
  await act(async () => root.render(<UserDialogs dialog={dialog} users={[]} teams={[]} onClose={() => undefined} />))

  expect(document.body.textContent).toContain('At least 16 characters')
  expect(document.querySelector('input[name="password"]')?.getAttribute('minlength')).toBe('16')

  await act(async () => root.unmount())
  document.body.replaceChildren()
})
