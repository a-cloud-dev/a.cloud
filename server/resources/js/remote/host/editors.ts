import type { Errors, Json } from '@a-cloud/ui/protocol'

export type Flush = () => Promise<{ stored: boolean; value: Json }>

const NOT_STORED = { flush: 'not stored' }

export function createEditors() {
  const shown = new Map<number, Flush>()
  return {
    attach: (node: number, flush: Flush): (() => void) => {
      shown.set(node, flush)
      return () => {
        if (shown.get(node) === flush) shown.delete(node)
      }
    },
    flush: async (node: number): Promise<{ errors: Errors; value: Json }> => {
      const answer = await shown.get(node)?.()
      return { errors: answer?.stored ? {} : NOT_STORED, value: answer?.value ?? null }
    },
  }
}
