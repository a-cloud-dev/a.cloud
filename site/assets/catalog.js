const LONGEST_WAIT_MS = 10_000
const ID = /^[a-z][a-z0-9-]{0,63}$/
const VERSION = /^\d+\.\d+\.\d+$/
const PLACE = /^[A-Za-z0-9_-][A-Za-z0-9._-]*(\/[A-Za-z0-9_-][A-Za-z0-9._-]*)*$/
const PACKAGE = /^(https:\/\/github\.com\/[\w.-]+\/[\w.-]+)\/releases\/download\/([\w.-]+)\/[\w.-]+$/
const SIGN_OF_A_POINT = '- '
const NOT_OUT_YET = 'next'
const UNKNOWN = { group: 'others', title: 'Use an extra permission ({name})', hint: 'This page has no description for it' }

const bytes = (hex) => Uint8Array.from(hex.trim().match(/../g) ?? [], (pair) => parseInt(pair, 16))
const clean = (text) => String(text ?? '').replace(/[^\P{C}\n]/gu, '').trim()

export async function isSigned(list, signature, key) {
  const known = await crypto.subtle.importKey('raw', bytes(key), 'Ed25519', false, ['verify'])
  return crypto.subtle.verify('Ed25519', known, bytes(signature), list)
}

export function isNewer(version, other) {
  const [one, two] = [version, other].map((text) => text.split('.').map(Number))
  const at = one.findIndex((part, index) => part !== two[index])
  return at >= 0 && one[at] > two[at]
}

export function described(text) {
  const blocks = []
  let isOpen = false
  for (const line of text.split('\n').map((one) => one.trim())) {
    const last = isOpen ? blocks.at(-1) : undefined
    isOpen = line !== ''
    if (!isOpen) continue
    if (line.startsWith(SIGN_OF_A_POINT)) {
      const point = line.slice(SIGN_OF_A_POINT.length)
      if (last?.list) last.list.push(point)
      else blocks.push({ list: [point] })
    } else if (last?.list) last.list.push(`${last.list.pop()} ${line}`)
    else if (last) last.text += ` ${line}`
    else blocks.push({ text: line })
  }
  return blocks
}

function asked(entry, site) {
  const named = (sections) => Object.entries(sections ?? {}).sort(([one], [two]) => (one < two ? -1 : 1))
  return [
    ...(entry.scopes ?? []).filter((name) => !site.free.includes(name)).map((name) => ({ name })),
    ...(entry.httpHosts ?? []).map((resource) => ({ name: 'http', resource })),
    ...(entry.ports ?? []).map(({ port, encryption }) => ({ name: encryption === 'always' ? 'inbound' : 'inbound-plain', resource: String(port) })),
    ...named(entry.connects).flatMap(([, { hosts, ports, why }]) =>
      Array.isArray(hosts)
        ? hosts.flatMap((host) => ports.map((port) => ({ name: 'outbound', resource: `${host}:${port}`, why })))
        : ports.map((port) => ({ name: 'outbound-any', resource: String(port), why })),
    ),
    ...(entry.lookups ? [{ name: 'lookups', why: entry.lookups.why }] : []),
    ...(entry.serves ?? []).map(({ path }) => ({ name: 'serve', resource: path })),
    ...named(entry.signing).map(([resource, { kind, why }]) => ({ name: kind ? 'own-signing' : 'signing', resource, why })),
    ...(entry.readsAll ?? []).flatMap(({ kinds, why }) => kinds.map((resource) => ({ name: 'read-all', resource, why }))),
  ]
}

function rights(entry, site, said) {
  const found = []
  for (const { name, resource, why } of asked(entry, site)) {
    const known = Object.hasOwn(site.rights, name) ? site.rights[name] : UNKNOWN
    const reason = why && said(why)
    const same = known.is_said_together && found.find((one) => one.name === name && one.reason === reason)
    if (same) same.resources.push(resource)
    else found.push({ name, known, reason, resources: resource === undefined ? [] : [resource] })
  }
  const place = ({ name }) => (site.order.includes(name) ? site.order.indexOf(name) : site.order.length)
  return found
    .toSorted((one, two) => place(one) - place(two))
    .map(({ name, known, reason, resources }) => {
      const before = resources.slice(0, -1).join(', ')
      const all = clean(before ? `${before} ${site.and} ${resources.at(-1)}` : (resources[0] ?? ''))
      const [, host, port] = /^(.*):(\d+)$/.exec(all) ?? [, all, all]
      const title = known.title.replace('{resource}', () => all).replace('{host}', () => host).replace('{port}', () => port).replace('{name}', () => clean(name))
      return { group: known.group, title, hint: reason ? `${known.hint}. ${site.app_says}: ${reason}.` : `${known.hint}.` }
    })
}

function app(entry, site, base) {
  const said = (text) => clean(text?.[site.language] ?? text?.en)
  const signed = new Set(entry.artwork.map((one) => one.path))
  const picture = (file) => (signed.has(file) && PLACE.test(file) ? `${site.registry}${entry.id}/${entry.version}/${file}` : undefined)
  const [, repository, tag] = PACKAGE.exec(entry.downloadUrl) ?? []
  const isBuilt = Object.hasOwn(site.built, entry.id)
  const name = said(entry.names)
  return {
    id: entry.id,
    version: entry.version,
    url: isBuilt ? `${base}apps/${entry.id}/` : `${base}app/?id=${entry.id}`,
    name,
    summary: said(entry.summaries),
    description: described(said(entry.descriptions)),
    category: clean(entry.category),
    shelf: Object.hasOwn(site.categories, entry.category) ? site.categories[entry.category] : site.other,
    icon: picture(entry.icon),
    pictures: (entry.screenshots ?? []).map(({ file, alt }) => ({ src: picture(file), alt: said(alt) || name })).filter(({ src }) => src),
    releases: (entry.changelog ?? [])
      .filter(({ version }) => version !== NOT_OUT_YET)
      .map(({ version, date, entries }) => ({ version: clean(version), date: clean(date), entries: (entries[site.language] ?? entries.en ?? []).map(clean) })),
    rights: rights(entry, site, said),
    source: repository && `${repository}/tree/${tag}`,
  }
}

export function listed(index, site, base) {
  const isWithdrawn = ({ id, version }) => (index.withdrawn ?? []).some((one) => one.id === id && (!Array.isArray(one.versions) || one.versions.includes(version)))
  const newest = new Map()
  for (const entry of index.packages) {
    if (!ID.test(entry.id) || !VERSION.test(entry.version) || isWithdrawn(entry)) continue
    const other = newest.get(entry.id)
    if (!other || isNewer(entry.version, other.version)) newest.set(entry.id, entry)
  }
  const apps = [...newest.values()].map((entry) => app(entry, site, base)).filter(({ icon }) => icon)
  return { apps, highlight: apps.find(({ id }) => id === index.highlighted) ?? apps[0] }
}

async function load(address) {
  const answer = await fetch(address, { signal: AbortSignal.timeout(LONGEST_WAIT_MS) })
  if (!answer.ok) throw new Error(`${address} answers ${answer.status}`)
  return answer
}

async function read(base) {
  const site = await (await load(`${base}apps.json`)).json()
  const [list, signature] = await Promise.all([
    load(`${site.registry}index.json`).then((answer) => answer.arrayBuffer()),
    load(`${site.registry}index.json.sig`).then((answer) => answer.text()),
  ])
  if (!(await isSigned(list, signature, site.key))) return undefined
  const index = JSON.parse(new TextDecoder().decode(list))
  const isUsable = Array.isArray(index.packages) && index.generated_at >= site.generated_at
  if (!isUsable) return undefined
  return { ...listed(index, site, base), built: site.built, shelves: site.shelves }
}

let found
export const catalog = (base) => (found ??= read(base).catch(() => undefined))
