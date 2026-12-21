import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createExtensionLifecycle } from './lifecycle.mjs'

function declarations(version = '1.0.0') {
  const point = { slot: 'invoice.toolbar', contextSchema: 'fixture:invoice@1.0.0', version, renderer: 'badge@1.0.0' }
  const mount = { tenant: 'tenant-A', owner: 'work-summary', context: { invoiceRef: 'INV-9' }, ...point }
  return {
    mount,
    owner: { tenant: mount.tenant, plugin: mount.owner, generation: 1,
      manifest: { id: mount.owner, extensionPoints: [{ ...point, contextFields: { invoiceRef: 'string' } }] } },
    contributor: { tenant: mount.tenant, plugin: 'workspace-tools', generation: 1,
      manifest: { id: 'workspace-tools', contributions: [{ ...point, owner: mount.owner, id: 'status', badge: 'Ready' }] } },
  }
}

test('independent providers and contributions appear and disappear by exact contract version', () => {
  const registry = createExtensionLifecycle(() => true)
  const { owner, contributor, mount } = declarations()
  const newer = declarations('2.0.0')
  assert.deepEqual(registry.slots(mount), [])
  assert.equal(registry.activate(contributor), true)
  assert.deepEqual(registry.slots(mount), [])
  assert.equal(registry.activate(owner), true)
  assert.equal(registry.slots(mount)[0].data.label, 'Ready')
  assert.equal(registry.activate({ ...newer.owner, generation: 2 }), true)
  assert.deepEqual(registry.slots(mount), [])
  assert.deepEqual(registry.slots(newer.mount), [])
  assert.equal(registry.activate({ ...newer.contributor, generation: 2 }), true)
  assert.equal(registry.slots(newer.mount)[0].data.label, 'Ready')
  assert.equal(registry.deactivate({ ...newer.contributor, generation: 3 }), true)
  assert.deepEqual(registry.slots(newer.mount), [])
  assert.equal(registry.activate({ ...newer.contributor, generation: 2 }), false)
  assert.deepEqual(registry.slots(newer.mount), [])
})

test('tenant, authenticated policy, payload and immutable admitted snapshot are enforced', () => {
  let allowed = true
  const registry = createExtensionLifecycle(() => {
    if (allowed === null) throw new Error('test policy unavailable')
    return allowed
  })
  const { owner, contributor, mount } = declarations()
  assert.equal(registry.activate(owner), true)
  assert.equal(registry.activate({ ...contributor, plugin: 'untrusted' }), false)
  assert.equal(registry.activate({ ...contributor, tenant: 'tenant-B' }), true)
  assert.deepEqual(registry.slots(mount), [])
  assert.equal(registry.activate(contributor), true)
  contributor.manifest.contributions[0].badge = 'Changed outside admission'
  assert.equal(registry.slots(mount)[0].data.label, 'Ready')
  for (const context of [{}, { invoiceRef: false }, { invoiceRef: 'X', session: 'secret' }, { invoiceRef: 'x'.repeat(257) }]) {
    assert.deepEqual(registry.slots({ ...mount, context }), [])
  }
  allowed = false
  assert.deepEqual(registry.slots(mount), [])
  allowed = null
  assert.deepEqual(registry.slots(mount), [])
})
