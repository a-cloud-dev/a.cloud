import { resolve } from './resolve.mjs'

const identity = /^[a-z0-9][a-z0-9-]{0,62}$/
const tenants = /^[a-zA-Z0-9][a-zA-Z0-9_-]{0,62}$/
const maxEntries = 256
const kinds = {
  string: value => typeof value === 'string' && value.length > 0 && value.length <= 256,
  integer: value => Number.isSafeInteger(value),
  boolean: value => typeof value === 'boolean',
}

function objects(values) {
  return Array.isArray(values) && values.length <= 64 && values.every(value =>
    value && Object.getPrototypeOf(value) === Object.prototype)
}

function matches(schema, value) {
  if (!schema || !value || Object.getPrototypeOf(schema) !== Object.prototype ||
      Object.getPrototypeOf(value) !== Object.prototype) return false
  const fields = Object.keys(schema)
  return fields.length > 0 && fields.length <= 12 && fields.length === Object.keys(value).length &&
    fields.every(key => /^[a-z][a-zA-Z0-9]{0,47}$/.test(key) && Object.hasOwn(value, key) &&
      Object.hasOwn(kinds, schema[key]) && kinds[schema[key]](value[key]))
}

export function createExtensionLifecycle(authorize) {
  const states = new Map()
  const changed = new Set()

  function apply({ tenant, plugin, generation }, snapshot) {
    if (typeof tenant !== 'string' || typeof plugin !== 'string' ||
        !tenants.test(tenant) || !identity.test(plugin) ||
        !Number.isSafeInteger(generation) || generation < 1) return false
    const key = JSON.stringify([tenant, plugin])
    const current = states.get(key)
    if (current ? generation <= current.generation : states.size >= maxEntries) return false
    states.set(key, { generation, snapshot })
    refresh()
    return true
  }

  function refresh() {
    for (const listener of changed) listener()
  }

  function slots(mount) {
    const active = Array.from(states.values(), state => state.snapshot).filter(Boolean)
    const owner = active.find(record => record.tenant === mount.tenant && record.identity === mount.owner)
    const points = (owner?.manifest.extensionPoints ?? []).filter(point =>
      point.slot === mount.slot && point.version === mount.version &&
      point.contextSchema === mount.contextSchema)
    if (points.length !== 1 || !matches(points[0].contextFields, mount.context)) return []
    try {
      return resolve(active, mount, request => authorize(request) === true)
    } catch {
      return []
    }
  }

  return {
    activate(record) {
      if (!record.manifest || record.plugin !== record.manifest.id ||
          !objects(record.manifest.extensionPoints ?? []) ||
          !objects(record.manifest.contributions ?? [])) return false
      const { plugin, tenant, manifest, generation } = structuredClone(record)
      return apply({ plugin, tenant, generation }, { manifest, identity: plugin, tenant, enabled: true, active: true })
    },
    deactivate(record) {
      return apply(record, null)
    },
    subscribe(listener) {
      changed.add(listener)
      return () => changed.delete(listener)
    },
    slots,
    refresh,
  }
}

export function mountExtensionPoint(lifecycle, hostElement, request) {
  const mount = structuredClone(request)
  const render = () => {
    const badges = lifecycle.slots(mount).map(({ data }) => {
      const badge = hostElement.ownerDocument.createElement('span')
      badge.textContent = data.label
      return badge
    })
    hostElement.replaceChildren(...badges)
  }
  const unsubscribe = lifecycle.subscribe(render)
  render()
  return () => {
    unsubscribe()
    hostElement.replaceChildren()
  }
}
