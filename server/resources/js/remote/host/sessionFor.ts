import { watchCrossings } from './crossings.ts'
import type { Load } from './load.ts'
import { sessions } from './openSessions.ts'
import type { PluginRef } from './pluginRef.ts'
import { staysOpen } from './renewal.ts'
import { createSession, type Session } from './session.ts'

let isWatching = false

function watchOnce() {
  if (!isWatching) watchCrossings()
  isWatching = true
}

export function sessionFor(plugin: PluginRef, load?: Load): Session {
  const existing = sessions.get(plugin.id)
  if (existing && staysOpen(existing, plugin)) return existing
  watchOnce()
  existing?.destroy()
  const created = createSession(plugin, load)
  sessions.set(plugin.id, created)
  return created
}
