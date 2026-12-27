import type { Json } from '@a-cloud/ui/protocol'
import { SURFACE_HELD_MESSAGES } from '../limits.ts'

type Deliver = (type: string, data: Json, isPressed: boolean) => void

export function createSurfaceRoutes() {
  const targets = new Map<number, Deliver>()
  const held = new Map<number, { type: string; data: Json }[]>()
  const focusing = new Map<number, () => void>()
  const wanted = new Set<number>()
  return {
    send: (node: number, type: string, data: Json, isPressed: boolean) => {
      const target = targets.get(node)
      if (target) return target(type, data, isPressed)
      const waiting = held.get(node) ?? []
      if (waiting.length < SURFACE_HELD_MESSAGES) held.set(node, [...waiting, { type, data }])
    },
    focus: (node: number) => {
      const focus = focusing.get(node)
      if (focus) focus()
      else wanted.add(node)
    },
    attach: (node: number, deliver: Deliver, focus: () => void = () => undefined): (() => void) => {
      targets.set(node, deliver)
      focusing.set(node, focus)
      if (wanted.delete(node)) focus()
      held.get(node)?.forEach(({ type, data }) => deliver(type, data, false))
      held.delete(node)
      return () => {
        if (targets.get(node) !== deliver) return
        targets.delete(node)
        focusing.delete(node)
      }
    },
    clear: (keeps: (node: number) => boolean = () => false) => {
      ;[...held.keys()].filter((node) => !keeps(node)).forEach((node) => held.delete(node))
      ;[...wanted].filter((node) => !keeps(node)).forEach((node) => wanted.delete(node))
    },
  }
}
