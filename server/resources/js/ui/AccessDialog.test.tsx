import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { AccessEntries, AccessEntriesCompact } from './access/AccessEntries'
import { AddAccess, AddAccessCompact } from './access/AddAccess'
import { LinkAccess } from './access/LinkAccess'
import type { AccessDialogProps, AccessLink, AccessLinkLabels } from './AccessDialog'

const nothing = () => undefined

const base: AccessDialogProps = {
  title: 'Share',
  state: 'ready',
  locale: 'en',
  labels: { add: 'Add people', role: 'Role', roleOf: 'Role of {name}', remove: 'Remove {name}', done: 'Done', people: 'People with access', owner: 'Owner', noMatches: 'No matches', empty: 'Nobody yet', loading: 'Loading', addGroup: 'Add group' },
  roles: [
    { value: 'read', label: 'Reader' },
    { value: 'write', label: 'Writer' },
  ],
  owner: { key: 'owner', name: 'Ada Admin', note: 'ada', picture: 'person' },
  entries: [
    { key: 'user-1', name: 'Bob', note: 'bob', picture: 'person', role: 'read' },
    { key: 'group-1', name: 'Team', picture: 'group', role: 'write' },
  ],
  query: '',
  matches: null,
  newRole: 'read',
  onQuery: nothing,
  onAdd: nothing,
  onRole: nothing,
  onRemove: nothing,
  onClose: nothing,
}

describe('AccessDialog', () => {
  test('names the owner and shows everyone with their role, each control named after its person', () => {
    const html = renderToStaticMarkup(<AccessEntries {...base} />)
    expect(html).toContain('People with access')
    expect(html).toMatch(/Ada Admin[\s\S]*Owner[\s\S]*Bob[\s\S]*Reader[\s\S]*Team[\s\S]*Writer/)
    expect(html).toContain('aria-label="Role of Bob: Reader"')
    expect(html).toContain('aria-label="Role of Team: Writer"')
  })

  test('the compact list has a named remove button per row and says when nobody has access', () => {
    const html = renderToStaticMarkup(<AccessEntriesCompact {...base} />)
    expect(html).toContain('aria-label="Remove Bob"')
    expect(html).not.toContain('Nobody yet')
    expect(renderToStaticMarkup(<AccessEntriesCompact {...base} entries={[]} />)).toContain('Nobody yet')
    const loading = renderToStaticMarkup(<AccessEntriesCompact {...base} entries={[]} state="loading" />)
    expect(loading).toContain('aria-busy="true"')
    expect(loading).not.toContain('Nobody yet')
  })

  test('offers matches only while searching and tells apart searching from finding nobody', () => {
    const add = (props: Partial<AccessDialogProps>) => renderToStaticMarkup(<AddAccess {...base} {...props} />)
    expect(add({ matches: [{ key: 'user-2', name: 'Cem', picture: 'person' }] })).not.toContain('Cem')
    expect(add({ query: 'ce', matches: null })).not.toContain('No matches')
    expect(add({ query: 'ce', matches: [] })).toContain('No matches')
    const found = add({ query: 'ce', matches: [{ key: 'user-2', name: 'Cem', note: 'cem', picture: 'person' }] })
    expect(found).toContain('role="option"')
    expect(found).toContain('Cem')
    expect(found).toContain('aria-expanded="true"')
  })

  test('the compact form offers groups by a button only when there are some', () => {
    expect(renderToStaticMarkup(<AddAccessCompact {...base} />)).not.toContain('Add group')
    expect(renderToStaticMarkup(<AddAccessCompact {...base} groups={[{ key: 'group-2', name: 'Sales', picture: 'group' }]} />)).toContain('Add group')
  })
})

describe('link access', () => {
  const labels: AccessLinkLabels = { title: 'General access', closed: 'Restricted', closedHint: 'Only people', open: 'Anyone', openHint: 'Everyone on the internet', expires: 'Expires', pickDate: 'Pick', protect: 'Protect', newPassword: 'New password', changePassword: 'Change', save: 'Save', copy: 'Copy' }
  const show = (link: AccessLink) => renderToStaticMarkup(<LinkAccess link={link} labels={labels} roleLabel="Role" roles={base.roles} locale="en" onChange={nothing} />)

  test('a closed link shows no settings, an open one shows role, expiry and password', () => {
    const closed = show({ isOpen: false, role: 'read', expires: null, hasPassword: false })
    expect(closed).toContain('Only people')
    expect(closed).not.toContain('Protect')
    const open = show({ isOpen: true, role: 'write', expires: null, hasPassword: false })
    expect(open).toContain('Everyone on the internet')
    expect(open).toContain('Writer')
    expect(open).not.toContain('type="password"')
    expect(show({ isOpen: true, role: 'write', expires: null, hasPassword: true })).toMatch(/type="password"/)
  })
})
