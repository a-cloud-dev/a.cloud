import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeAll, beforeEach, expect, test } from 'vitest'
import { loadTexts } from '@/i18n'
import type { ComponentEngineView, ComponentRuntimeView, ComponentVersionView } from '@/types/api'
import { EnginePanel } from './EnginePanel'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const version = (plugin: string, digest: string, number: string): ComponentVersionView => ({
  plugin,
  name: plugin,
  version: number,
  digest,
  authority: 'key',
  authorKey: null,
  source: 'Our apps',
  trusted: true,
  enabled: true,
  imports: [],
  exports: ['acloud:tides/clock'],
  requests: [],
})

const RUNTIME: ComponentRuntimeView = { active: { generation: 3, revision: 7, rollbackOf: null, edges: [], order: [{ plugin: 'Tides', digest: 'aaaa' }, { plugin: 'Harbour', digest: 'bbbb' }] }, serving: 3, revision: 7, runningCalls: 0, droppedAuditRecords: 0, failure: null, retained: [], loadedWorkloads: 0, liveStores: 0 }

const ENGINE: ComponentEngineView = {
  runtime: RUNTIME,
  versions: [version('Tides', 'aaaa', '1.0.0'), version('Tides', 'cccc', '1.1.0'), version('Harbour', 'bbbb', '2.0.0')],
  sources: [{ registry: 'ours', name: 'Our apps', key: 'f00d', trusted: true, managedApps: [] }],
  grants: [
    { plugin: 'Tides', capability: 'acloud:platform/config', resource: null, supported: true },
    { plugin: 'Tides', capability: 'vendor:unheard', resource: null, supported: false },
  ],
  approvals: [{ consumer: 'Harbour', consumerDigest: 'bbbb', interface: 'acloud:tides/clock', provider: 'Tides', providerDigest: 'aaaa' }],
  history: [{ generation: 3, createdAt: 1_772_536_000, rollbackOf: null, edges: [], order: [{ plugin: 'Tides', digest: 'aaaa' }] }],
  review: null,
}

let holder: HTMLElement
let root: Root

beforeAll(() => loadTexts(['engine'], 'en'))

beforeEach(() => {
  holder = document.body.appendChild(document.createElement('div'))
  root = createRoot(holder)
})

afterEach(() => {
  act(() => root.unmount())
  holder.remove()
})

const show = (engine: Partial<ComponentEngineView> = {}) => act(() => root.render(<EnginePanel engine={{ ...ENGINE, ...engine }} />))
const text = () => holder.textContent ?? ''
const details = () => [...holder.querySelectorAll('button')].find((button) => button.textContent === 'Technical details')

test('an administrator reads sources, apps and permissions in plain words', () => {
  show()

  expect(text()).toContain('Tides1.0.0Active')
  expect(text()).toContain('Tides: Read its settings')
  expect(text()).toContain('Harbour 2.0.0 uses Tides 1.0.0')
  expect(text()).toContain('vendor:unheard')
  expect(text()).not.toMatch(/engine|generation|component|plugin|digest|acloud:|f00d/i)
})

test('what only its makers need stays behind the technical details', () => {
  show()
  expect(details()?.getAttribute('aria-expanded')).toBe('false')
  for (const hidden of ['State 3', 'Checksum', 'Running requests']) expect(text()).not.toContain(hidden)

  act(() => details()?.click())

  for (const shown of ['State 3', 'Checksum', 'Running requests', 'f00d', 'acloud:tides/clock']) expect(text()).toContain(shown)
})

test('apps that could not be started are told before everything else', () => {
  show({ runtime: { ...RUNTIME, failure: 'cycle in acloud:tides/clock' } })

  expect(holder.querySelector('[role="alert"]')?.textContent).toContain('The activated apps could not be started')
  expect(text()).not.toContain('cycle in')
  act(() => details()?.click())
  expect(text()).toContain('cycle in acloud:tides/clock')
})
