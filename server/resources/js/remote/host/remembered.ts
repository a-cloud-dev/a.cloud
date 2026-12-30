import type { Json } from '@a-cloud/ui/protocol'
import { readRemembered, writeRemembered } from '@/http/pluginState'
import { REMEMBERED_KEYS } from '../limits.ts'

export function createRemembered(plugin: string, fail: (reason: string) => void) {
  let held: Record<string, Json> = {}
  const place = (view: string) => `plugin:${plugin}:${view}`
  return {
    of: (view: string) => {
      held = readRemembered(place(view))
      return held
    },
    keep: (view: string, key: string, value: Json) => {
      const next = { ...held, [key]: value }
      if (Object.keys(next).length > REMEMBERED_KEYS) return fail('too much remembered state')
      held = next
      writeRemembered(place(view), next)
    },
  }
}
