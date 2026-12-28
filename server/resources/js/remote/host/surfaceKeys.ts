import { runCoreKey, runGlobalKey } from '@/ui/hotkeys'
import { lettersAfter } from '@/ui/typedAhead'
import type { SurfaceHandlers } from '../surface/host.ts'
import type { Session } from './session.ts'

export function surfaceKeys(session: Pick<Session, 'byFrame'>, isFocused: () => boolean): Pick<SurfaceHandlers, 'shortcut' | 'coreKey' | 'typed'> {
  let keep: ((letter: string) => void) | null = null
  return {
    shortcut: (key) => {
      if (isFocused()) keep = lettersAfter(() => session.byFrame(() => runGlobalKey(key)))
    },
    coreKey: (key) => {
      if (isFocused()) session.byFrame(() => runCoreKey(key))
    },
    typed: (letter) => keep?.(letter),
  }
}
