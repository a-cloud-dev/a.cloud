import { useSyncExternalStore } from 'react'
import { subscribeRenewal } from './renewal.ts'
import { sessionFor, type PluginRef, type Session } from './session.ts'

export function useSession(plugin: PluginRef): Session {
  const current = () => sessionFor(plugin)
  return useSyncExternalStore((listener) => subscribeRenewal(current(), listener), current, current)
}
