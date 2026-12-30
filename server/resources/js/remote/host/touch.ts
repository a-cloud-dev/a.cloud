import { isPressedInFrame, lastInput, lastStir, onInput, type RealInput } from '@/ui/dom/realInput'
import { later } from '@/ui/timers'

export const HELD_TEXT = 'data-begun-held'

const CALM_MS = 500
const INPUT_LASTS_MS = 3000
const PRESS_LASTS_MS = 5000
const NOT_DONE: ReadonlySet<string> = new Set(['visible', 'message', 'close'])

type Act = { name: string; seq: number; questions: ReadonlySet<number> }
type Way = 'open' | 'asks' | 'leads'
type Open = Act & { way: Way }
export type Handled = { ack: number; isIdle: boolean; questions: ReadonlySet<number> }

export function createTouch(changed: () => void) {
  let since = Infinity
  let isTouched = true
  let waiting: (() => void)[] = []
  let stop = () => {}
  let open: Open | null = null

  const isReal = (input: RealInput | null): input is RealInput => input !== null && input.down >= since + CALM_MS && performance.now() - input.at < INPUT_LASTS_MS

  const flush = () => {
    const free = waiting
    waiting = []
    free.forEach((run) => run())
  }

  const settle = () => {
    open = null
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
        if (input.typed && isReal(input) && input.target instanceof Element && input.target.closest(`[${HELD_TEXT}]`)) touch()
      })
    },
    drawn: () => {
      if (since === Infinity) since = performance.now()
    },
    did: (act: Act): RealInput | null => {
      const input = lastInput()
      if (NOT_DONE.has(act.name) || !isReal(input)) return null
      if (isTouched) flush()
      else if (act.name === 'change' && input.typed) touch()
      else open = { ...act, way: 'open' }
      return input
    },
    handled: ({ ack, isIdle, questions }: Handled) => {
      if (!open) return
      const { seq, way, questions: before } = open
      if ([...questions].some((id) => !before.has(id))) settle()
      else if (way === 'open' && isIdle && ack >= seq) touch()
    },
    goes: (way: Exclude<Way, 'open'>) => {
      if (open && open.way !== 'leads') open = { ...open, way }
    },
    mayWrite: (): boolean => {
      look()
      if (open && open.way !== 'leads') touch()
      return isTouched
    },
    leadsOn: (isOwn: boolean): boolean => !isTouched && (isOwn ? open !== null : isReal(lastInput())),
    settle,
    release,
    arrived: () => {
      if (isTouched && waiting.length > 0) later(flush, 0)
    },
    look,
    drop: () => {
      settle()
      waiting = []
    },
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
