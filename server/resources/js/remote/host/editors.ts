import type { Errors, Json } from '@a-cloud/ui/protocol'
import { whenWordsAreIn } from '@/ui/RichText/collab/leaving'

export type Flush = () => Promise<{ stored: boolean; value: Json }>

const NOT_STORED = { flush: 'not stored' }

export function createEditors() {
  const shown = new Map<number, Flush>()
  const going = new Map<number, { left: Promise<void>; leave: () => void }>()
  const gone = (node: number) => {
    going.get(node)?.leave()
    going.delete(node)
  }
  return {
    attach: (node: number, flush: Flush): (() => void) => {
      shown.set(node, flush)
      return () => {
        if (shown.get(node) !== flush) return
        shown.delete(node)
        gone(node)
      }
    },
    turn: (stays: (node: number) => boolean): void => {
      for (const node of shown.keys()) {
        if (stays(node) || going.has(node)) continue
        let leave = () => {}
        const left = new Promise<void>((resolve) => (leave = resolve))
        going.set(node, { left, leave })
      }
    },
    wordsFirst: async (app: string, method: string): Promise<void> => {
      if (method === 'get') return
      await Promise.all([...going.values()].map(({ left }) => left))
      await whenWordsAreIn(app)
    },
    flush: async (node: number): Promise<{ errors: Errors; value: Json }> => {
      const answer = await shown.get(node)?.()
      return { errors: answer?.stored ? {} : NOT_STORED, value: answer?.value ?? null }
    },
  }
}
