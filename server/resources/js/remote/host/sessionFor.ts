import type { Load } from './load.ts'
import { sessions } from './openSessions.ts'
import type { PluginRef } from './pluginRef.ts'
import { staysOpen } from './renewal.ts'
import { createSession, type Session } from './session.ts'

export function sessionFor(plugin: PluginRef, load?: Load): Session {
  const existing = sessions.get(plugin.id)
  if (existing && staysOpen(existing, plugin)) return existing
  existing?.destroy()
  const created = createSession(plugin, load)
  sessions.set(plugin.id, created)
  return created
}
