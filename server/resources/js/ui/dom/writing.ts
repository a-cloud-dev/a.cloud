import { every, later } from '../timers'

export const PAUSE_MS = 60_000
export const LEFT_MS = 300
const LOOK_EVERY_MS = 10_000
const KEEPS_ITS_WORDS = '[data-shared-text]'

let until = 0
let field: Node | null = null

const PRESSED = new Set(['button', 'checkbox', 'color', 'file', 'image', 'radio', 'range', 'reset', 'submit'])

export const isField = (target: EventTarget | null): target is HTMLElement =>
  target instanceof HTMLElement && target.closest(KEEPS_ITS_WORDS) === null && (target instanceof HTMLTextAreaElement || (target instanceof HTMLInputElement && !PRESSED.has(target.type)) || target.isContentEditable)

export const isWriting = (): boolean => field?.isConnected === true && performance.now() < until

export const isInField = (): boolean => isField(document.activeElement)

export function watchWriting(over: () => void): () => void {
  const wake = () => later(over, Math.max(0, until - performance.now()) + 1)
  let cancel = isWriting() ? wake() : () => {}
  const wait = (ms: number) => {
    until = performance.now() + ms
    cancel()
    cancel = wake()
  }
  const typed = ({ target }: Event) => {
    if (!isField(target)) return
    field = target
    wait(PAUSE_MS)
  }
  const left = ({ target, relatedTarget }: FocusEvent) => {
    if (!isField(target) || document.activeElement === target) return
    if (!isField(relatedTarget)) wait(LEFT_MS)
    else if (isWriting()) field = relatedTarget
  }
  const stopLooking = every(over, LOOK_EVERY_MS)
  document.addEventListener('input', typed, true)
  document.addEventListener('focusout', left, true)
  return () => {
    cancel()
    stopLooking()
    document.removeEventListener('input', typed, true)
    document.removeEventListener('focusout', left, true)
  }
}
