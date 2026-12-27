import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { AdminAppVersionView, AdminAppView, AppVersionFault } from '@/types/api'
import { loadLocale, setLocale } from '@/i18n'
import { AppVersions } from './AppVersions'

const router = vi.hoisted(() => ({ post: vi.fn() }))

vi.mock('@inertiajs/react', () => ({ router, Link: 'a' }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root

beforeEach(() => {
  router.post.mockReset()
  const container = document.createElement('div')
  document.body.append(container)
  root = createRoot(container)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
  setLocale('en')
})

const version = (name: string, unusable: AppVersionFault | null, isCurrent = false): AdminAppVersionView => ({ digest: name, version: name, isCurrent, unusable, permissions: [], connections: [] })

const app = (versions: AdminAppVersionView[]): AdminAppView => ({
  card: { id: 'notes', name: 'Notes', summary: '', category: 'knowledge', version: '3.0.0', iconUrl: null, screenshot: null, state: 'installed', isOff: false, openUrl: null, needs: [], needsUpdate: false, cannotStart: false },
  installedVersion: '3.0.0', isEnabled: true, permissions: [], subscriptions: [], turnedOff: [], worksWithout: [], versions, secrets: [], secretHosts: [], keys: [], servers: [], settings: [], opens: [], revision: 4,
})

const show = (versions: AdminAppVersionView[]) => act(async () => root.render(<AppVersions app={app(versions)} />))

const row = (name: string) => [...document.querySelectorAll('li')].find((item) => item.textContent?.includes(name))

test.each([
  ['en', 'damaged', 'The package of this version is damaged. You cannot go back to it.'],
  ['en', 'missing', 'The package of this version is missing. You cannot go back to it.'],
  ['de', 'damaged', 'Das Paket dieser Version ist beschädigt. Du kannst nicht zu ihr zurück.'],
  ['de', 'missing', 'Das Paket dieser Version fehlt. Du kannst nicht zu ihr zurück.'],
] as const)('in %s a %s version says so and offers no way back', async (locale, fault, words) => {
  await loadLocale(locale)
  setLocale(locale)
  await show([version('3.0.0', null, true), version('2.0.0', fault), version('1.0.0', null)])

  expect(row('2.0.0')?.textContent).toContain(words)
  expect(row('2.0.0')?.querySelector('button')).toBeNull()
  expect(row('1.0.0')?.querySelector('button')).not.toBeNull()
})

test('the current version stays marked as current when its package is gone', async () => {
  await show([version('3.0.0', 'missing', true)])

  expect(row('3.0.0')?.textContent).toContain('Current')
  expect(row('3.0.0')?.textContent).toContain('The package of this version is missing.')
})
