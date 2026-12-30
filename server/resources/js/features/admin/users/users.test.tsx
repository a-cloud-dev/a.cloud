import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test, vi } from 'vitest'
import type { AdminSessionView, AdminUser, GroupView, InvitationView, UserFactorsView } from '@/types/api'
import { Invitations } from './Invitations'
import { UserGroupsCard } from './UserGroupsCard'
import { UserProfileCard } from './UserProfileCard'
import { FactorsCard, SessionsCard } from './UserSecurityCard'
import { UsersFilters } from './UsersFilters'
import { UsersTable } from './UsersTable'
import { isActive } from './usersQuery'
import { problemText, readyCount, resultCsv } from './importModel'
import { translatorFor } from '@/i18n'

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  usePage: () => ({ props: { me: { showsPosition: true }, passwordMinLength: 16 }, url: '/admin' }),
}))

const ANN: AdminUser = { id: 3, username: 'ann', displayName: 'Ann Weber', email: 'ann@example.org', emailConfirmed: true, isAdmin: false, isDisabled: false, usage: { used: 1_000_000, trashed: 2_000, quota: 5_000_000 }, createdAt: 1_700_000_000, title: '', department: '', titleFrom: null, departmentFrom: null }
const STAFF: GroupView = { id: 1, name: 'Staff', memberCount: 2 }
const OPS: GroupView = { id: 2, name: 'Operations', memberCount: 1 }
const SESSION: AdminSessionView = { id: 9, device: 'Firefox on Linux', ip: '10.0.0.7', method: 'password', createdAt: 1_700_000_000, lastSeenAt: 1_700_100_000, isSso: false }
const FACTORS: UserFactorsView = { totp: true, passkeys: 2, recoveryRemaining: 6 }
const INVITE: InvitationView = { id: 4, email: 'eve@example.org', displayName: 'Eve', groups: ['Staff'], quotaBytes: null, createdAt: 1_700_000_000, expiresAt: 1_700_600_000 }

test('the users table opens a person and offers the row actions', () => {
  const html = renderToStaticMarkup(<UsersTable users={[ANN]} onAct={() => undefined} />)
  for (const text of ['Ann Weber', 'ann@example.org', 'Member', 'Active', 'Actions for Ann Weber']) expect(html).toContain(text)
})

test('the user name stands once, with or without an address', () => {
  const times = (html: string) => html.split('>ann<').length - 1
  expect(times(renderToStaticMarkup(<UsersTable users={[ANN]} onAct={() => undefined} />))).toBe(1)
  const bare = renderToStaticMarkup(<UsersTable users={[{ ...ANN, email: null }]} onAct={() => undefined} />)
  expect(bare).toContain('<p class="truncate text-sm text-muted-foreground md:hidden">ann</p>')
  expect(times(bare)).toBe(2)
})

test('only an unconfirmed address is marked and offers to confirm it', () => {
  const confirmed = renderToStaticMarkup(<UsersTable users={[ANN]} onAct={() => undefined} />)
  expect(confirmed).not.toContain('Confirm address')
  const claimed = renderToStaticMarkup(<UsersTable users={[{ ...ANN, emailConfirmed: false }]} onAct={() => undefined} />)
  for (const text of ['Address not confirmed', 'Confirm address']) expect(claimed).toContain(text)
})

test('the filters show their choices and a way to clear them once one is set', () => {
  const idle = renderToStaticMarkup(<UsersFilters filters={{ role: '', status: '', group: null, factor: '', department: '' }} groups={[STAFF]} departments={[]} onChange={() => undefined} />)
  for (const text of ['Role', 'Status', 'Group', 'Two-factor']) expect(idle).toContain(text)
  expect(idle).not.toContain('Clear all filters')
  const set = renderToStaticMarkup(<UsersFilters filters={{ role: 'admin', status: '', group: 1, factor: 'no', department: '' }} groups={[STAFF]} departments={[]} onChange={() => undefined} />)
  for (const text of ['Admin', 'Staff', 'No two-factor', 'Clear all filters']) expect(set).toContain(text)
  expect(isActive({ role: '', status: '', group: null, factor: '', department: '' })).toBe(false)
  expect(isActive({ role: '', status: '', group: 2, factor: '', department: '' })).toBe(true)
})

test('the person page shows profile, groups, second factors and sessions with their actions', () => {
  const profile = renderToStaticMarkup(<UserProfileCard user={ANN} self={false} onAct={() => undefined} />)
  for (const text of ['Edit profile', 'Reset password', 'Suspend account', 'Delete', 'in the trash']) expect(profile).toContain(text)
  expect(renderToStaticMarkup(<UserProfileCard user={ANN} self onAct={() => undefined} />)).not.toContain('Suspend account')
  const groups = renderToStaticMarkup(<UserGroupsCard userId={3} member={[STAFF]} all={[STAFF, OPS]} />)
  expect(groups).toContain('Staff')
  expect(groups).toContain('Add to a group')
  const factors = renderToStaticMarkup(<FactorsCard id={3} name="Ann Weber" factors={FACTORS} />)
  for (const text of ['Set up', '2 registered', '6 left', 'Reset second factors']) expect(factors).toContain(text)
  const sessions = renderToStaticMarkup(<SessionsCard id={3} name="Ann Weber" sessions={[SESSION]} />)
  for (const text of ['Firefox on Linux', '10.0.0.7', 'End session', 'End all sessions']) expect(sessions).toContain(text)
  expect(renderToStaticMarkup(<SessionsCard id={3} name="Ann Weber" sessions={[]} />)).toContain('Not signed in anywhere.')
})

test('pending invitations list the person, their groups and a revoke action', () => {
  const html = renderToStaticMarkup(<Invitations invitations={[INVITE]} onInvite={() => undefined} />)
  for (const text of ['Eve', 'eve@example.org', 'Staff', 'Revoke']) expect(html).toContain(text)
  expect(renderToStaticMarkup(<Invitations invitations={[]} onInvite={() => undefined} />)).toContain('No pending invitations')
})

test('the import counts ready lines, explains each problem in words and exports the result', () => {
  const t = translatorFor('en')
  const rows = [
    { line: 2, username: 'ann', displayName: 'Ann', email: null, title: '=Head', department: 'Sales, north', groups: [], quotaBytes: null, problems: [], created: true, generatedPassword: 'abc,def' },
    { line: 3, username: 'bad name', displayName: '', email: null, title: '', department: '', groups: [], quotaBytes: null, problems: [{ field: 'username', code: 'invalid_username', detail: 'bad name' }], created: false, generatedPassword: null },
  ]
  expect(readyCount(rows)).toBe(1)
  expect(problemText(t, { field: 'groups', code: 'unknown_group', detail: 'Ops' })).toBe('The group “Ops” does not exist')
  expect(problemText(t, { field: 'username', code: 'exists', detail: 'ann' })).toBe('“ann” already exists')
  expect(problemText(t, { field: 'username', code: 'failed', detail: 'cut' })).toContain('could not create “cut”')
  expect(problemText(t, { field: 'username', code: 'not_tried', detail: 'dan' })).toContain('“dan” was not created')
  const csv = resultCsv({ rows, created: 1 })
  expect(csv.split('\n')[0]).toBe('username,displayName,email,title,department,result,generatedPassword')
  expect(csv.split('\n')[1]).toBe('ann,Ann,,\'=Head,"Sales, north",created,"abc,def"')
  expect(csv.split('\n')[2]).toBe('bad name,,,,,not created,')
})
