import type { TreeNode } from '@a-cloud/ui/check'
import { isPressedInFrame, lastInput, lastStir, onInput, type RealInput } from '@/ui/dom/realInput'

export const HELD_TEXT = 'data-begun-held'

const CALM_MS = 500
const INPUT_LASTS_MS = 3000
const PRESS_LASTS_MS = 5000
const NOT_DONE: ReadonlySet<string> = new Set(['visible', 'message', 'close'])
const SUBMITS = 'mod+enter'

const isButton = (node: TreeNode | undefined): boolean => node?.type === 'Button' || node?.type === 'IconButton' || (node?.type === 'Hotkey' && node.props.keys === SUBMITS)

export const isSaving = (name: string, node: TreeNode | undefined): boolean => name === 'submit' || (name === 'press' && isButton(node))

export function createTouch(changed: () => void) {
  let since = Infinity
  let isTouched = true
  let waiting: (() => void)[] = []
  let stop = () => {}

  const isReal = (input: RealInput | null): boolean => input !== null && input.down >= since + CALM_MS && performance.now() - input.at < INPUT_LASTS_MS

  const touch = () => {
    isTouched = true
    stop()
    const free = waiting
    waiting = []
    free.forEach((run) => run())
    changed()
  }

  const isInFrame = (): boolean => {
    const now = performance.now()
    return now - since > PRESS_LASTS_MS && now - lastStir() > PRESS_LASTS_MS && isPressedInFrame()
  }

  return {
    begin: () => {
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
    did: (name: string): boolean => {
      if (NOT_DONE.has(name) || !isReal(lastInput())) return false
      if (!isTouched) touch()
      return true
    },
    look: () => {
      if (!isTouched && isInFrame()) touch()
    },
    end: () => {
      stop()
      isTouched = true
      waiting = []
    },
    isTouched: () => isTouched,
    free: (): Promise<void> => (isTouched ? Promise.resolve() : new Promise((resolve) => (waiting = [...waiting, resolve]))),
  }
}
