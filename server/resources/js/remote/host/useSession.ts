import { useSyncExternalStore } from 'react'
import { isReplaced } from './openSessions.ts'
import { subscribeRenewal } from './renewal.ts'
import { sessionFor, type PluginRef, type Session } from './session.ts'

export function useSession(plugin: PluginRef): Session {
  const current = () => sessionFor(plugin)
  const subscribe = (listener: () => void) => {
    const session = current()
    return subscribeRenewal(session, () => {
      if (!isReplaced(session, plugin)) listener()
    })
  }
  return useSyncExternalStore(subscribe, current, current)
}
