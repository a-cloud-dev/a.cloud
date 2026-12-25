import { useSyncExternalStore } from 'react'
import { sessionFor, type PluginRef, type Session } from './session.ts'
import { subscribeWords } from './words.ts'

export function useSession(plugin: PluginRef): Session {
  const current = () => sessionFor(plugin)
  const subscribe = (listener: () => void) => {
    const stops = [current().subscribe(listener), subscribeWords(listener)]
    return () => stops.forEach((stop) => stop())
  }
  return useSyncExternalStore(subscribe, current, current)
}
