import type { Method } from '@a-cloud/ui/protocol'
import { lastInput, type RealInput } from '@/ui/dom/realInput'

const PRESS_LASTS_MS = 5000
const NOT_DONE: ReadonlySet<string> = new Set(['visible', 'message', 'close'])
const DONE_BY_LEAVING: ReadonlySet<string> = new Set(['change', 'commit', 'edit'])
const IN_THE_APP = '#main, [role="dialog"], [role="alertdialog"], [role="listbox"], [role="menu"]'
const BY_HAND = { 'X-Plugin-By-Hand': '1' }

const isInTheApp = ({ target }: RealInput): boolean => target instanceof Element && target.closest(IN_THE_APP) !== null

export function createHand() {
  let pressed: RealInput | null = null
  let used: RealInput | null = null
  return {
    did: (name: string) => {
      const input = lastInput()
      if (input === null || input === used || input.typed || NOT_DONE.has(name)) return
      if (DONE_BY_LEAVING.has(name) && !isInTheApp(input)) return
      pressed = input
    },
    mark: (method: Method): Record<string, string> => {
      if (method === 'get' || pressed === null) return {}
      used = pressed
      pressed = null
      return performance.now() - used.at <= PRESS_LASTS_MS ? BY_HAND : {}
    },
  }
}
