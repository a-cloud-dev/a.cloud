import { later } from '../timers'

const PAUSE_MS = 60_000
const LEFT_MS = 300

let until = 0
let field: Node | null = null

const isField = (target: EventTarget | null): target is HTMLElement =>
  target instanceof HTMLTextAreaElement || (target instanceof HTMLInputElement && target.selectionStart !== null) || (target instanceof HTMLElement && target.isContentEditable)

export const isWriting = (): boolean => field?.isConnected === true && performance.now() < until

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
  const left = ({ relatedTarget }: FocusEvent) => {
    if (!isWriting()) return
    if (isField(relatedTarget)) field = relatedTarget
    else wait(LEFT_MS)
  }
  document.addEventListener('input', typed, true)
  document.addEventListener('focusout', left, true)
  return () => {
    cancel()
    document.removeEventListener('input', typed, true)
    document.removeEventListener('focusout', left, true)
  }
}
