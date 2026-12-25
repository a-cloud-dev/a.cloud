import { act, createElement, Fragment } from 'react'
import { createRoot } from 'react-dom/client'
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it, vi } from 'vitest'
import { currentEntry } from './installed'
import { useLauncher } from './launcher'

const entry = (id: string, href: string) => ({ id, name: id.toUpperCase(), icon: 'note', href })
const office = { id: 'office', name: 'Office', logo: null, apps: [entry('docs', '/apps/office/docs'), entry('sheets', '/apps/office/sheets')] }
const notes = { id: 'notes', name: 'Notes', logo: null, apps: [] }

vi.mock('@inertiajs/react', () => ({ usePage: () => ({ props: { installedApps: [office, notes], badges: { office: 4, notes: 0 } }, url: '/' }), router: { on: () => () => undefined } }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function launcher(): ReturnType<typeof useLauncher>['apps'] {
  let apps: ReturnType<typeof useLauncher>['apps'] = []
  function Probe() {
    apps = useLauncher().apps
    return null
  }
  const root = createRoot(document.createElement('div'))
  act(() => root.render(createElement(Probe)))
  act(() => root.unmount())
  return apps
}

describe('a plugin with several apps', () => {
  it('has one launcher entry for each instead of one for itself', () => {
    const plugins = launcher().filter((app) => app.id.startsWith('plugin:'))
    expect(plugins.map((app) => [app.id, app.label, app.href])).toEqual([
      ['plugin:office:docs', 'DOCS', '/apps/office/docs'],
      ['plugin:office:sheets', 'SHEETS', '/apps/office/sheets'],
      ['plugin:notes', 'Notes', '/apps/notes'],
    ])
  })

  it('knows which of them a path belongs to', () => {
    expect(currentEntry(office.apps, '/apps/office/sheets/7')?.id).toBe('sheets')
    expect(currentEntry(office.apps, '/apps/office/docsx')).toBeUndefined()
  })
})

describe('the number an app counts', () => {
  it('is drawn once, at the first of its icons, and not for zero', () => {
    const drawn = launcher()
      .filter((app) => app.id.startsWith('plugin:'))
      .map((app) => renderToStaticMarkup(createElement(Fragment, null, app.icon)).includes('>4<'))
    expect(drawn).toEqual([true, false, false])
  })

  it('is said with the name of the app', () => {
    const spoken = launcher().map((app) => app.spoken).filter(Boolean)
    expect(spoken).toEqual(['DOCS, 4 unread'])
  })
})
