import type { OpenerApp, Openers } from '@/types/api'

export type Openable = { name: string; mime: string; isDir: boolean }

export type Choice = { kind: 'none' } | { kind: 'app'; app: OpenerApp } | { kind: 'ask'; apps: readonly OpenerApp[] }

export function extensionOf(name: string): string {
  const dot = name.lastIndexOf('.')
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : ''
}

export function appsFor(openers: Openers | undefined, entry: Openable): OpenerApp[] {
  if (!openers || entry.isDir) return []
  const extension = extensionOf(entry.name)
  return openers.apps.filter((app) => app.extensions.includes(extension) || app.types.includes(entry.mime))
}

export function choose(openers: Openers | undefined, entry: Openable): Choice {
  const apps = appsFor(openers, entry)
  const [first] = apps
  if (!first) return { kind: 'none' }
  const preferred = apps.find((app) => app.id === openers?.defaults[extensionOf(entry.name)])
  if (preferred) return { kind: 'app', app: preferred }
  return apps.length === 1 ? { kind: 'app', app: first } : { kind: 'ask', apps }
}
