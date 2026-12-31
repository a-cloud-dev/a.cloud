import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeEach, expect, test } from 'vitest'
import type { PluginRegistryView } from '@/types/api'
import { RegistriesPanel } from './RegistriesPanel'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const REGISTRY: PluginRegistryView = { id: 'ours', name: 'Ours', url: 'https://apps.example/index.json', publicKeyEd25519: 'a'.repeat(64), enabled: true, syncedAt: 1, listMadeAt: null, isListOld: false, pluginCount: 2, syncError: null, needsKey: false, token: null }

let holder: HTMLElement
let root: ReturnType<typeof createRoot>

beforeEach(() => {
  holder = document.body.appendChild(document.createElement('div'))
  root = createRoot(holder)
})

afterEach(() => {
  act(() => root.unmount())
  holder.remove()
})

const show = (registry: Partial<PluginRegistryView>) => act(() => root.render(<RegistriesPanel registries={[{ ...REGISTRY, ...registry }]} syncingId={null} onSync={() => {}} />))

test('a registry says who set its token, and nothing without one', () => {
  show({ token: { setAt: 1_772_536_000, setBy: 'Ada' } })
  expect(holder.textContent).toMatch(/Read token set on .*2026.* by Ada/)
  show({ token: { setAt: 1_772_536_000, setBy: null } })
  expect(holder.textContent).toMatch(/Read token set on .*2026/)
  expect(holder.textContent).not.toContain(' by ')
  show({ token: null })
  expect(holder.textContent).not.toContain('Read token')
})

test('why a registry was not read is said in plain words', () => {
  show({ syncError: 'registry_token_refused' })
  expect(holder.textContent).toContain('The source does not accept the token.')
  expect(holder.textContent).not.toContain('was added')
  show({ syncError: 'registry_token_needed', syncedAt: null })
  expect(holder.textContent).toContain('Ours was added')
  expect(holder.textContent).toContain('asks for a read token')
  show({ syncError: 'the registry answered with HTTP 404' })
  expect(holder.textContent).toContain('the registry answered with HTTP 404')
})

test('a source shows the date of its list and warns when it is old', () => {
  show({ listMadeAt: 1_772_536_000 })
  expect(holder.textContent).toMatch(/List of .*2026/)
  expect(holder.textContent).not.toContain('older than 30 days')
  show({ listMadeAt: 1_772_536_000, isListOld: true })
  expect(holder.textContent).toContain('Ours: the list of apps is older than 30 days.')
  show({})
  expect(holder.textContent).not.toContain('List of')
})
