import { renderToStaticMarkup } from 'react-dom/server'
import { beforeAll, expect, test, vi } from 'vitest'
import type { AdminAppView } from '@/types/api'
import { loadTexts } from '@/i18n'
import App from './App'

vi.mock('@inertiajs/react', async (load) => ({ ...(await load<object>()), Head: () => null, usePage: () => ({ props: {}, url: '/admin/apps/tides' }) }))

const APP: AdminAppView = {
  card: { id: 'tides', name: 'Tides', summary: '', category: '', version: '1.0.0', iconUrl: null, screenshot: null, state: 'installed', isOff: true, openUrl: null, needs: ['Harbour'], needsUpdate: false, cannotStart: false, needsCloud: null, mustChooseSource: false },
  installedVersion: '1.0.0', publisher: '', source: null, authorQuestion: null,
  isEnabled: false,
  withdrawn: { version: '1.0.0', reason: 'It loses mail.', isStopped: true, isOverruled: false },
  permissions: [],
  subscriptions: [],
  turnedOff: [],
  worksWithout: [],
  versions: [],
  secrets: [],
  secretHosts: [],
  keys: [],
  servers: [],
  settings: [],
  opens: [],
  begins: [],
  reading: null,
  management: { managed: null, stop: null, ended: [] },
  revision: 1,
}

beforeAll(() => loadTexts(['store'], 'en'))

test('that a version was withdrawn is said before what else the app needs', () => {
  const shown = renderToStaticMarkup(<App app={APP} installations={[]} />)

  expect(shown).toContain('It loses mail.')
  expect(shown).toContain('still needs')
  expect(shown.indexOf('It loses mail.')).toBeLessThan(shown.indexOf('still needs'))
})
