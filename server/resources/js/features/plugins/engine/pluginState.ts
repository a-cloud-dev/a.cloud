import type { ComponentEngineView, ComponentVersionView } from '@/types/api'
import { encodeSelection, select } from './engine'

export type PluginState = {
  running: string | null
  stalled: string | null
  ready: { version: string; reviewHref: string } | null
}

const byVersion = (left: ComponentVersionView, right: ComponentVersionView): number => left.version.localeCompare(right.version, 'en', { numeric: true })

export function pluginState(engine: ComponentEngineView, plugin: string): PluginState {
  const versions = engine.versions.filter((version) => version.plugin === plugin)
  const active = engine.runtime?.active?.order ?? []
  const member = active.find((found) => found.plugin === plugin)
  const activated = versions.find((version) => version.digest === member?.digest)
  const isServing = engine.runtime !== null && engine.runtime.failure === null && engine.runtime.serving === engine.runtime.active?.generation
  const isRunning = activated !== undefined && activated.trusted && activated.enabled && isServing
  const latest = versions.filter((version) => version.trusted).sort(byVersion).at(-1)
  const isNewer = latest !== undefined && latest.digest !== activated?.digest && (activated === undefined || byVersion(latest, activated) >= 0)
  const current = Object.fromEntries(active.map((found) => [found.plugin, found.digest]))

  return {
    running: isRunning ? activated.version : null,
    stalled: !isRunning && activated !== undefined ? activated.version : null,
    ready: isNewer ? { version: latest.version, reviewHref: `/admin/store?${new URLSearchParams({ tab: 'engine', select: encodeSelection(select(current, plugin, latest.digest)) })}` } : null,
  }
}
