import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { CalendarIcon, UserIcon } from 'lucide-react'
import { SideList, type SideEntry } from './SideList'

const entries: SideEntry[] = [
  { id: 'a', label: 'Work', icon: CalendarIcon, href: '/calendar/work', active: true, count: 3 },
  { id: 'b', label: 'Home', icon: UserIcon, check: { checked: true, onChange: () => undefined } },
]

describe('SideList', () => {
  test('link entries are anchors and the active one is the current page', () => {
    const html = renderToStaticMarkup(<SideList title="Calendars" items={entries.slice(0, 1)} />)
    expect(html).toContain('href="/calendar/work"')
    expect(html).toContain('aria-current="page"')
    expect(html).toContain('Calendars')
  })

  test('a check entry is a labelled checkbox row, not a link', () => {
    const html = renderToStaticMarkup(<SideList items={entries.slice(1)} />)
    expect(html).toContain('role="checkbox"')
    expect(html).toContain('aria-label="Home"')
    expect(html).toContain('aria-checked="true"')
    expect(html).not.toContain('<a ')
  })

  test('the add button is labelled', () => {
    const html = renderToStaticMarkup(<SideList title="Calendars" items={entries} add={{ label: 'New calendar', onClick: () => undefined }} />)
    expect(html).toContain('aria-label="New calendar"')
  })

  test('an empty list shows the empty node', () => {
    const html = renderToStaticMarkup(<SideList title="Calendars" items={[]} empty={<p>None yet</p>} />)
    expect(html).toContain('None yet')
  })

  test('a collapsible list starts expanded with an expanded toggle', () => {
    const html = renderToStaticMarkup(<SideList title="Calendars" items={entries.slice(0, 1)} collapsible />)
    expect(html).toContain('aria-expanded="true"')
    expect(html).toContain('Work')
  })

  test('an entry menu adds a labelled trigger', () => {
    const withMenu: SideEntry[] = [{ id: 'a', label: 'Work', icon: CalendarIcon, href: '/x', menu: [{ id: 'rename', label: 'Rename', onSelect: () => undefined }] }]
    expect(renderToStaticMarkup(<SideList items={withMenu} />)).toContain('aria-label="Work"')
  })
})
