import { useSyncExternalStore } from 'react'
import { sessionFor, type PluginRef, type Session } from './session.ts'

export function useSession(plugin: PluginRef): Session {
  const current = () => sessionFor(plugin)
  const subscribe = (listener: () => void) => current().subscribe(listener)
  return useSyncExternalStore(subscribe, current, current)
}
