import type { Json } from '@a-cloud/ui/protocol'
import { readRemembered, writeRemembered } from '@/http/pluginState'
import { REMEMBERED_KEYS } from '../limits.ts'

type Values = Record<string, Json>

export function createMemory(plugin: string) {
  const placeOf = (view: string) => `plugin:${plugin}:${view}`
  let lasting: Values = {}
  let passing: ReadonlyMap<string, Values> = new Map()
  return {
    open: (view: string): Values => {
      lasting = readRemembered(placeOf(view))
      return { ...lasting, ...passing.get(view) }
    },
    keep: (view: string, key: string, value: Json, isPassing: boolean): boolean => {
      const before = passing.get(view) ?? {}
      const [kept, other] = isPassing ? [before, lasting] : [lasting, before]
      const next = { ...kept, [key]: value }
      if (new Set([...Object.keys(next), ...Object.keys(other)]).size > REMEMBERED_KEYS) return false
      if (isPassing) passing = new Map(passing).set(view, next)
      else {
        lasting = next
        writeRemembered(placeOf(view), next)
      }
      return true
    },
    forget: () => {
      passing = new Map()
    },
  }
}
