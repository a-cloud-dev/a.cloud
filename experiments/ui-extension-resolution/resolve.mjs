const VERSION = /^(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})$/
const MAX_LABEL = 160
const BADGE = 'badge@1.0.0'

function contractMatches(point, contribution) {
  return point.slot === contribution.slot &&
    point.version === contribution.version &&
    point.contextSchema === contribution.contextSchema &&
    point.renderer === contribution.renderer
}

export function resolve(registry, mount, authorize) {
  const active = registry.filter(record => record.tenant === mount.tenant && record.enabled && record.active)
  const owners = active.filter(record => record.identity === mount.owner && record.manifest.id === record.identity)
  if (owners.length !== 1 || !VERSION.test(mount.version)) return []
  const [owner] = owners
  const points = (owner.manifest.extensionPoints ?? []).filter(item =>
    item.slot === mount.slot && item.version === mount.version)
  if (points.length !== 1) return []
  const [point] = points
  if (point.contextSchema !== mount.contextSchema || point.renderer !== BADGE ||
      !authorize({ action: 'view-owner', identity: owner.identity, mount })) return []

  const slots = []
  for (const record of active) {
    if (record.identity !== record.manifest.id ||
        active.filter(other => other.identity === record.identity).length !== 1) continue
    const contributions = record.manifest.contributions ?? []
    for (const contribution of contributions) {
      if (contribution.owner !== owner.identity || !contractMatches(point, contribution) ||
          typeof contribution.id !== 'string' || !contribution.id ||
          contributions.filter(other => other.id === contribution.id).length !== 1 ||
          typeof contribution.badge !== 'string' || contribution.badge.length < 1 ||
          contribution.badge.length > MAX_LABEL ||
          !authorize({ action: 'render-contribution', identity: record.identity, mount })) continue
      slots.push({
        contributor: record.identity,
        contribution: contribution.id,
        data: { kind: 'badge', label: contribution.badge },
      })
    }
  }
  return slots.sort((a, b) => a.contributor.localeCompare(b.contributor) ||
    a.contribution.localeCompare(b.contribution))
}
