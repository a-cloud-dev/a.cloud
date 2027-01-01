import { describe, expect, test } from 'vitest'
import type { ComponentRuntimeView, ComponentVersionView } from '@/types/api'
import { pluginState } from './pluginState'

const version = (number: string, over: Partial<ComponentVersionView> = {}): ComponentVersionView => ({
  plugin: 'a',
  name: 'a',
  version: number,
  digest: `d${number}`,
  authority: 'key',
  authorKey: null,
  source: null,
  trusted: true,
  enabled: true,
  imports: [],
  exports: [],
  requests: [],
  ...over,
})

const runtime = (activeVersion: string, over: Partial<ComponentRuntimeView> = {}): ComponentRuntimeView => ({
  revision: 1,
  active: {
    generation: 1,
    revision: 1,
    rollbackOf: null,
    order: [
      { plugin: 'a', digest: `d${activeVersion}` },
      { plugin: 'b', digest: 'b1' },
    ],
    edges: [],
  },
  serving: 1,
  failure: null,
  retained: [1],
  loadedWorkloads: 0,
  runningCalls: 0,
  liveStores: 0,
  droppedAuditRecords: 0,
  ...over,
})

const state = (versions: ComponentVersionView[], run: ComponentRuntimeView | null) =>
  pluginState({ runtime: run, versions, sources: [], grants: [], approvals: [], history: [], review: null }, 'a')

describe('pluginState', () => {
  test('a fresh installation is not active and its version waits for activation', () => {
    const found = state([version('1.0.0', { enabled: false })], null)

    expect(found.running).toBeNull()
    expect(found.stalled).toBeNull()
    expect(found.ready?.version).toBe('1.0.0')
    expect(new URLSearchParams(found.ready?.reviewHref.split('?')[1]).get('select')).toBe('a:d1.0.0')
  })

  test('a staged update keeps the running version and offers the newer one', () => {
    const found = state([version('1.9.0'), version('1.10.0')], runtime('1.9.0'))

    expect(found.running).toBe('1.9.0')
    expect(found.ready?.version).toBe('1.10.0')
    expect(new URLSearchParams(found.ready?.reviewHref.split('?')[1]).get('select')).toBe('a:d1.10.0,b:b1')
  })

  test('after a rollback the newer version waits again', () => {
    const found = state([version('1.0.0'), version('1.0.1')], runtime('1.0.0'))

    expect([found.running, found.ready?.version]).toEqual(['1.0.0', '1.0.1'])
  })

  test('nothing is offered when the newest version runs', () => {
    const found = state([version('1.0.0'), version('1.0.1')], runtime('1.0.1'))

    expect([found.running, found.ready]).toEqual(['1.0.1', null])
  })

  test.each([
    ['the generation was refused', version('1.0.0'), { failure: 'cycle' }],
    ['another generation serves', version('1.0.0'), { serving: null }],
    ['the plugin is off', version('1.0.0', { enabled: false }), {}],
    ['the source is distrusted', version('1.0.0', { trusted: false }), {}],
  ] as const)('never calls a version running when %s', (_, staged, over) => {
    const found = state([staged], runtime('1.0.0', over))

    expect([found.running, found.stalled]).toEqual([null, '1.0.0'])
  })
})
