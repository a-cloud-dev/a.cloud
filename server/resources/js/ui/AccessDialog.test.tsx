import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { AccessEntries } from './access/AccessEntries'
import { AddAccess } from './access/AddAccess'
import { LinkAccess } from './access/LinkAccess'
import type { AccessDialogProps, AccessLink } from './AccessDialog'

const nothing = () => undefined

const base: AccessDialogProps = {
  title: 'Share',
  state: 'ready',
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

  test('offers matches only while searching and tells apart searching from finding nobody', () => {
    const add = (props: Partial<AccessDialogProps>) => renderToStaticMarkup(<AddAccess {...base} {...props} />)
    expect(add({ matches: [{ key: 'user-2', name: 'Cem', picture: 'person' }] })).not.toContain('Cem')
    expect(add({ query: 'ce', matches: null })).not.toContain('No matching people or groups')
    expect(add({ query: 'ce', matches: [] })).toContain('No matching people or groups')
    const found = add({ query: 'ce', matches: [{ key: 'user-2', name: 'Cem', note: 'cem', picture: 'person' }] })
    expect(found).toContain('role="option"')
    expect(found).toContain('Cem')
    expect(found).toContain('aria-expanded="true"')
  })
})

describe('link access', () => {
  const show = (link: AccessLink) => renderToStaticMarkup(<LinkAccess link={link} onChange={nothing} />)

  test('a closed link shows no settings, an open one shows expiry and password and no role', () => {
    const closed = show({ isOpen: false, expires: null, hasPassword: false })
    expect(closed).toContain('Only people with access can open with this link.')
    expect(closed).not.toContain('Protect')
    const open = show({ isOpen: true, expires: null, hasPassword: false })
    expect(open).toContain('Anyone on the internet with the link can view.')
    expect(open).not.toContain('Writer')
    expect(open).not.toContain('type="password"')
    expect(show({ isOpen: true, expires: null, hasPassword: true })).toMatch(/type="password"/)
  })

  test('says what the server demands of a link', () => {
    const html = show({ isOpen: true, expires: null, hasPassword: false, rules: { passwordRequired: true, expiryDays: 1 } })

    expect(html).toContain('Links on this server need a password.')
    expect(html).toContain('Links end after 1 day unless you choose another date.')
    expect(html).toMatch(/type="password"/)
  })
})
