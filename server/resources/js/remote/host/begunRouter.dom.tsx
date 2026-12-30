type Options = { onSuccess?: () => void; onFinish?: () => void; method?: string; async?: boolean }
type Visit = { method: string; url: URL; prefetch: boolean; async: boolean; headers: Record<string, string> }
type Event = { detail: { visit: Visit } }
type Went = { address: string; headers: Record<string, string>; options: Options }

export const inertia: { before: Set<(event: Event) => unknown>; went: Went[] } = { before: new Set(), went: [] }

export const router = {
  on: (name: string, run: (event: Event) => unknown) => {
    if (name === 'before') inertia.before.add(run)
    return () => inertia.before.delete(run)
  },
  visit: (address: string, options: Options = {}) => {
    const visit = { method: options.method ?? 'get', url: new URL(address, location.origin), prefetch: false, async: options.async ?? false, headers: {} }
    if ([...inertia.before].map((run) => run({ detail: { visit } })).includes(false)) return
    inertia.went.push({ address: `${visit.url.pathname}${visit.url.search}${visit.url.hash}`, headers: visit.headers, options })
  },
}

export const went = async () => {
  await Promise.resolve()
  return inertia.went.map(({ address, headers }) => ({ address, headers }))
}
