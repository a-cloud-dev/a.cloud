import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { resolve } from './resolve.mjs'

const load = name => JSON.parse(readFileSync(new URL(`./manifests/${name}.json`, import.meta.url)))
const pack = manifest => ({ manifest, identity: manifest.id, tenant: 'a', active: true, enabled: true })
const point = { tenant: 'a', owner: 'projects', slot: 'issue.sidebar', version: '1.0.0',
  contextSchema: 'projects:issue-ref@1.0.0', account: 1, resourceRef: 'opaque-verified-handle' }
const allow = ({ mount }) => mount.account === 1

test('external packages declare and discover a versioned slot without changing resolver', () => {
  const provider = pack(load('provider'))
  const consumer = pack(load('contributor'))
  const manifests = [provider]
  assert.deepEqual(resolve(manifests, point, allow), [])
  manifests.push(consumer)
  assert.deepEqual(resolve(manifests, point, allow), [
    { contributor: 'review-links', contribution: 'review-status',
      data: { kind: 'badge', label: 'Review integration available' } },
  ])
  manifests.pop()
  assert.deepEqual(resolve(manifests, point, allow), [])
})

test('there is no fallback for version, type, renderer, or mismatched package identity', () => {
  for (const change of [{ version: '2.0.0' }, { contextSchema: 'different-ref' }, { renderer: 'worker' }]) {
    const consumer = load('contributor')
    Object.assign(consumer.contributions[0], change)
    assert.deepEqual(resolve([pack(load('provider')), pack(consumer)], point, allow), [])
  }
  const provider = pack(load('provider'))
  const consumer = pack(load('contributor'))
  assert.deepEqual(resolve([{ ...provider, identity: 'other' }, consumer], point, allow), [])
  assert.deepEqual(resolve([provider, provider, consumer], point, allow), [])
  const duplicate = structuredClone(consumer)
  duplicate.manifest.contributions.push(duplicate.manifest.contributions[0])
  assert.deepEqual(resolve([provider, duplicate], point, allow), [])
})

test('disabling either side, changing tenant or revoking access suppresses the contribution', () => {
  const provider = pack(load('provider'))
  const consumer = pack(load('contributor'))
  for (const registry of [
    [{ ...provider, enabled: false }, consumer],
    [provider, { ...consumer, enabled: false }],
    [provider, { ...consumer, active: false }],
    [provider, { ...consumer, tenant: 'b' }],
  ]) assert.deepEqual(resolve(registry, point, allow), [])
  assert.deepEqual(resolve([provider, consumer], { ...point, account: 2 }, allow), [])
  for (const denied of ['view-owner', 'render-contribution']) {
    assert.deepEqual(resolve([provider, consumer], point,
      request => request.action !== denied && allow(request)), [])
  }
})

test('safe declarative view excludes context, session and actionable guest payloads', () => {
  const provider = pack(load('provider'))
  const consumer = pack(load('contributor'))
  Object.assign(consumer.manifest.contributions[0], { html: '<b>raw</b>', script: 'script.js', action: 'unbound' })
  const slots = resolve([provider, consumer], { ...point, sessionToken: 'not-forwarded' }, allow)
  assert.deepEqual(Object.keys(slots[0].data), ['kind', 'label'])
  assert.deepEqual(Object.keys(slots[0]), ['contributor', 'contribution', 'data'])
})
