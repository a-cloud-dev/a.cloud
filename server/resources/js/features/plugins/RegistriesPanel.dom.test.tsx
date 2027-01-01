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

const showAll = (registries: Partial<PluginRegistryView>[]) => act(() => root.render(<RegistriesPanel registries={registries.map((one) => ({ ...REGISTRY, ...one }))} syncingId={null} onSync={() => {}} />))
const show = (registry: Partial<PluginRegistryView>) => showAll([registry])
const rows = () => [...holder.querySelectorAll('[data-slot="frame"]')]
const alerts = (within: Element = holder) => [...within.querySelectorAll('[role="alert"]')]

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
  expect(holder.textContent).toContain('The source was added')
  expect(holder.textContent).toContain('asks for a read token')
  show({ syncError: 'the registry answered with HTTP 404' })
  expect(holder.textContent).toContain('the registry answered with HTTP 404')
})

test('a source shows the date of its list and warns when it is old', () => {
  show({ listMadeAt: 1_772_536_000 })
  expect(holder.textContent).toMatch(/List of .*2026/)
  expect(holder.textContent).not.toContain('older than 30 days')
  show({ listMadeAt: 1_772_536_000, isListOld: true })
  expect(holder.textContent).toContain('The list of apps is older than 30 days.')
  show({})
  expect(holder.textContent).not.toContain('List of')
})

test('what is wrong with a source stands once in its own row, the worst first', () => {
  showAll([
    { id: 'ours', name: 'Ours', listMadeAt: 1_772_536_000, isListOld: true, syncError: 'registry_index_older' },
    { id: 'theirs', name: 'Theirs' },
  ])
  const [ours, theirs] = rows()
  expect(alerts()).toHaveLength(1)
  expect(alerts(theirs)).toHaveLength(0)
  expect(alerts(ours)[0]?.textContent).toMatch(/could not be read completely.*older list of apps than before.*older than 30 days/)
  expect(holder.textContent?.match(/Ours/g)).toHaveLength(1)
})

test('above the list stands only that no source can be read at all', () => {
  const silent = { pluginCount: 0, syncedAt: null, syncError: 'the registry answered with HTTP 404' }
  showAll([{ id: 'ours', ...silent }, { id: 'theirs' }])
  expect(holder.textContent).not.toContain('No source can be read')
  showAll([{ id: 'ours', ...silent }, { id: 'theirs', ...silent }])
  expect(alerts()[0]?.textContent).toContain('No source can be read')
  expect(alerts()[0]?.closest('[data-slot="frame"]')).toBeNull()
})

test('a source says how many apps it lists', () => {
  showAll([{ id: 'ours', pluginCount: 2 }, { id: 'theirs', pluginCount: 1 }])
  expect(rows().map((row) => row.querySelector('[data-slot="status-chip"]')?.textContent)).toEqual(['2 apps', '1 app'])
})
