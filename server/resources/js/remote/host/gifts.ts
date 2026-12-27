import type { Errors } from '@a-cloud/ui/protocol'
import { triggerDownload } from '@/http/download'
import { FILE_PATIENCE_MS } from '../limits.ts'

const ACTIONS: ReadonlySet<string> = new Set(['press', 'choose', 'action', 'second', 'command', 'submit', 'file'])

export type Give = (address: string | undefined) => Errors

export function createGifts() {
  let clicked: number | null = null
  return {
    acted: (name: string) => {
      if (ACTIONS.has(name) && navigator.userActivation?.isActive === true) clicked = performance.now()
    },
    asked: (): Give => {
      const at = clicked
      clicked = null
      return (address): Errors => {
        if (address === undefined) return { download: 'missing' }
        if (at === null || performance.now() - at > FILE_PATIENCE_MS) return { download: 'late' }
        triggerDownload(address)
        return {}
      }
    },
  }
}
