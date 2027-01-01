import { describe, expect, test } from 'vitest'
import type { ComponentEngineView, ComponentReviewView, ComponentVersionView } from '@/types/api'
import { capabilityMessage, changes, encodeSelection, failureOf, groupPlugins, initialSelection, matchesReview, requirements, select, versionState } from './engine'

const version = (plugin: string, digest: string, over: Partial<ComponentVersionView> = {}): ComponentVersionView => ({
  plugin,
  name: plugin,
  version: '1.0.0',
  digest,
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

const engine = (over: Partial<ComponentEngineView> = {}): ComponentEngineView => ({
  runtime: null,
  versions: [],
  sources: [],
  grants: [],
  approvals: [],
  history: [],
  review: null,
  ...over,
})

const review = (selection: ComponentReviewView['selection']): ComponentReviewView => ({ selection, bindings: [], plan: null, problem: null })

describe('selection', () => {
  test('starts from the reviewed selection and falls back to nothing', () => {
    expect(initialSelection(engine({ review: review([{ plugin: 'a', digest: '1' }]) }))).toEqual({ a: '1' })
    expect(initialSelection(engine())).toEqual({})
  })

  test('adds, replaces and removes without changing the previous value', () => {
    const before = { a: '1' }

    expect(select(before, 'b', '2')).toEqual({ a: '1', b: '2' })
    expect(select(before, 'a', '3')).toEqual({ a: '3' })
    expect(select(before, 'a', '')).toEqual({})
    expect(before).toEqual({ a: '1' })
  })

  test('encodes in a stable order and notices an outdated review', () => {
    const reviewed = engine({ review: review([{ plugin: 'b', digest: '2' }, { plugin: 'a', digest: '1' }]) })

    expect(encodeSelection({ b: '2', a: '1' })).toBe('a:1,b:2')
    expect(matchesReview({ a: '1', b: '2' }, reviewed)).toBe(true)
    expect(matchesReview({ a: '1' }, reviewed)).toBe(false)
    expect(matchesReview({}, engine())).toBe(false)
  })
})

test('groups versions by plugin', () => {
  const plugins = groupPlugins([version('a', '1'), version('a', '2'), version('b', '3')])

  expect(plugins.map((plugin) => [plugin.id, plugin.versions.length])).toEqual([
    ['a', 2],
    ['b', 1],
  ])
})

test('names the state of a version', () => {
  const active = [{ plugin: 'a', digest: '1' }]

  expect(versionState(version('a', '1'), active)).toBe('active')
  expect(versionState(version('a', '2'), active)).toBe('installed')
  expect(versionState(version('a', '1', { enabled: false }), active)).toBe('disabled')
  expect(versionState(version('a', '1', { trusted: false }), active)).toBe('untrusted')
})

test('lists what changes against the active generation', () => {
  const active = [
    { plugin: 'a', digest: '1' },
    { plugin: 'b', digest: '2' },
  ]
  const next = [
    { plugin: 'a', digest: '9' },
    { plugin: 'c', digest: '3' },
  ]

  expect(changes(active, next)).toEqual([
    { kind: 'added', plugin: 'c' },
    { kind: 'replaced', plugin: 'a' },
    { kind: 'removed', plugin: 'b' },
  ])
})

test('keeps unknown capabilities and never reads inherited names', () => {
  expect(capabilityMessage('acloud:platform/config')).toBe('admin.engine.cap.platformConfig')
  expect(capabilityMessage('vendor:unheard')).toBe('admin.engine.cap.unknown')
  expect(capabilityMessage('constructor')).toBe('admin.engine.cap.unknown')
})

test('marks requested permissions as granted per resource', () => {
  const found = requirements(
    engine({
      versions: [
        version('a', '1', {
          requests: [
            { capability: 'http', resource: 'one.test', supported: true },
            { capability: 'http', resource: 'two.test', supported: true },
            { capability: 'vendor:unheard', resource: null, supported: false },
          ],
        }),
      ],
      grants: [
        { plugin: 'a', capability: 'http', resource: 'one.test', supported: true },
        { plugin: 'a', capability: 'vendor:unheard', resource: null, supported: false },
      ],
      review: review([{ plugin: 'a', digest: '1' }]),
    }),
  )

  expect(found.map((item) => item.granted)).toEqual([true, false, false])
})

test('classifies server errors', () => {
  expect(failureOf({})).toBeNull()
  expect(failureOf({ revision: 'conflict' })).toEqual({ kind: 'conflict', reason: null })
  expect(failureOf({ generation: 'cycle' })).toEqual({ kind: 'refused', reason: 'cycle' })
  expect(failureOf({ app: 'Mail', management: 'managed' })?.kind).toBe('managed')
  expect(failureOf({ capability: 'not declared' })).toEqual({ kind: 'other', reason: 'not declared' })
})
