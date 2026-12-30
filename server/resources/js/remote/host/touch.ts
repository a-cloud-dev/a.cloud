import { isPressedInFrame, lastInput, lastStir, onInput, type RealInput } from '@/ui/dom/realInput'
import { later } from '@/ui/timers'

export const HELD_TEXT = 'data-begun-held'

const CALM_MS = 500
const INPUT_LASTS_MS = 3000
const PRESS_LASTS_MS = 5000
const NOT_DONE: ReadonlySet<string> = new Set(['visible', 'message', 'close'])
const LEADS: ReadonlySet<string> = new Set(['press', 'choose', 'action', 'back', 'open'])

export function createTouch(changed: () => void) {
  let since = Infinity
  let isTouched = true
  let waiting: (() => void)[] = []
  let stop = () => {}
  let leading: RealInput | null = null
  let forget = () => {}

  const isReal = (input: RealInput | null): input is RealInput => input !== null && input.down >= since + CALM_MS && performance.now() - input.at < INPUT_LASTS_MS

  const flush = () => {
    const free = waiting
    waiting = []
    free.forEach((run) => run())
  }

  const settle = () => {
    forget()
    leading = null
  }

  const release = () => {
    settle()
    stop()
    isTouched = true
    changed()
  }

  const touch = () => {
    release()
    flush()
  }

  const maybeLeads = (input: RealInput) => {
    forget()
    leading = input
    forget = later(touch, INPUT_LASTS_MS)
  }

  const isInFrame = (): boolean => {
    const now = performance.now()
    return now - since > PRESS_LASTS_MS && now - lastStir() > PRESS_LASTS_MS && isPressedInFrame()
  }

  const look = () => {
    if (!isTouched && isInFrame()) touch()
  }

  return {
    begin: () => {
      settle()
      stop()
      since = Infinity
      isTouched = false
      stop = onInput((input) => {
        if (isReal(input) && input.target instanceof Element && input.target.closest(`[${HELD_TEXT}]`)) touch()
      })
    },
    drawn: () => {
      if (since === Infinity) since = performance.now()
    },
    did: (name: string): RealInput | null => {
      const input = lastInput()
      if (NOT_DONE.has(name) || !isReal(input)) return null
      if (isTouched) flush()
      else if (LEADS.has(name)) maybeLeads(input)
      else touch()
      return input
    },
    mayWrite: (): boolean => {
      look()
      if (leading) touch()
      return isTouched
    },
    leadsOn: (isOwn: boolean): boolean => {
      const input = lastInput()
      return !isTouched && isReal(input) && (leading === input || !isOwn)
    },
    settle,
    release,
    arrived: () => {
      if (isTouched && waiting.length > 0) later(flush, 0)
    },
    look,
    end: () => {
      settle()
      stop()
      isTouched = true
      waiting = []
    },
    isTouched: () => isTouched,
    free: (): Promise<void> => (isTouched ? Promise.resolve() : new Promise((resolve) => (waiting = [...waiting, resolve]))),
  }
}
