import type { Json } from '@a-cloud/ui/protocol'
import { SURFACE_HELD_MESSAGES } from '../limits.ts'

export type Deliver = (type: string, data: Json) => void

export function createSurfaceRoutes() {
  const targets = new Map<number, Deliver>()
  const held = new Map<number, { type: string; data: Json }[]>()
  return {
    send: (node: number, type: string, data: Json) => {
      const target = targets.get(node)
      if (target) return target(type, data)
      const waiting = held.get(node) ?? []
      if (waiting.length < SURFACE_HELD_MESSAGES) held.set(node, [...waiting, { type, data }])
    },
    attach: (node: number, deliver: Deliver): (() => void) => {
      targets.set(node, deliver)
      held.get(node)?.forEach(({ type, data }) => deliver(type, data))
      held.delete(node)
      return () => {
        if (targets.get(node) === deliver) targets.delete(node)
      }
    },
    clear: () => held.clear(),
  }
}
