import type { Json } from '@a-cloud/ui/protocol'
import { readRemembered, writeRemembered } from '@/http/pluginState'
import { REMEMBERED_KEYS } from '../limits.ts'

export function createMemory(plugin: string) {
  const placeOf = (view: string) => `plugin:${plugin}:${view}`
  let remembered: Record<string, Json> = {}
  return {
    open: (view: string) => (remembered = readRemembered(placeOf(view))),
    keep: (view: string, key: string, value: Json): boolean => {
      const next = { ...remembered, [key]: value }
      if (Object.keys(next).length > REMEMBERED_KEYS) return false
      remembered = next
      writeRemembered(placeOf(view), next)
      return true
    },
  }
}
