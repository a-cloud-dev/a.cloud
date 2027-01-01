import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, test } from 'vitest'
import type { StoreAppView, StoreCardView } from '@/types/api'
import { Allows } from './Allows'
import { AppTile } from './AppTile'
import { Sources } from './Sources'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root

beforeEach(() => {
  const container = document.createElement('div')
  document.body.append(container)
  root = createRoot(container)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

const card: StoreCardView = { id: 'tides', name: 'Tides', summary: 'Shows tides', category: '', version: '1.0.0', iconUrl: null, screenshot: null, state: 'available', isOff: false, openUrl: null, needs: [], needsUpdate: false, cannotStart: false, needsCloud: null, mustChooseSource: true }
const app: StoreAppView = {
  card,
  description: '',
  publisher: '',
  screenshots: [],
  videoUrl: null,
  releases: [],
  permissions: [],
  languages: [],
  licencesUrl: null,
  categories: [],
  updates: 0,
  offer: null,
  source: null,
  authorQuestion: null,
  sources: [
    { registryId: 'official', name: 'App Store', url: 'https://apps.example/index.json', publisher: 'Ada', version: '1.0.0' },
    { registryId: 'other', name: 'Another shop', url: 'https://other.example/index.json', publisher: 'Ben', version: '9.0.0' },
  ],
}

test('an app of several sources leads to the choice and never installs from the list', async () => {
  await act(async () => root.render(<AppTile card={card} />))

  expect(document.querySelector('a[aria-label="Choose source: Tides"]')?.getAttribute('href')).toBe('/store/apps/tides')
  expect(document.querySelector('a[href*="install"]')).toBeNull()
})

test('each source shows its name and address and installs from there', async () => {
  await act(async () => root.render(<Sources app={app} />))

  expect(document.body.textContent).toContain('Another shop')
  expect(document.body.textContent).toContain('https://other.example/index.json')
  expect(document.querySelector('a[aria-label="Install Tides from Another shop"]')?.getAttribute('href')).toBe('/store/apps/tides?source=other&install=true')
})

test('an app of one source shows no choice', async () => {
  await act(async () => root.render(<Sources app={{ ...app, sources: [] }} />))

  expect(document.body.textContent).toBe('')
})

test('what an app may do is said only once its source is chosen', async () => {
  await act(async () => root.render(<Allows app={app} />))
  expect(document.body.textContent).toBe('')

  await act(async () => root.render(<Allows app={{ ...app, source: 'App Store' }} />))
  expect(document.body.textContent).toContain('What this app may do')
})
