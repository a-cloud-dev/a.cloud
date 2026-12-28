import { later } from '../timers'
import { openerOf } from './returnFocus'

const APP = '#app'
const PAGE = 'main'
const PRESSABLE = 'button, a[href], [role="checkbox"], [role="switch"], [tabindex="0"]:not([role="separator"])'
const TYPED = 'input, textarea, [contenteditable="true"]'

type Held = { element: HTMLElement; path: string }

const isWaiting = (element: HTMLElement): boolean => element.matches(':disabled')

const isReady = (element: HTMLElement): boolean => !element.matches(TYPED) && !isWaiting(element) && (element.checkVisibility?.() ?? true)

const holderOf = (target: EventTarget | null): HTMLElement | null => {
  const holder = target instanceof Element ? openerOf(target) : null
  return holder?.closest(APP) ? holder : null
}

function nearestTo(parent: Node, next: Node | null, end: Element): HTMLElement | undefined {
  let after = next
  for (let scope = parent instanceof Element ? parent : null; scope !== null && scope !== end && end.contains(scope); scope = scope.parentElement) {
    const ready = [...scope.querySelectorAll<HTMLElement>(PRESSABLE)].filter(isReady)
    const follows = (element: HTMLElement) => after === element || (after !== null && (after.compareDocumentPosition(element) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0)
    const found = ready.find(follows) ?? ready.at(-1)
    if (found !== undefined) return found
    after = scope
  }
  return undefined
}

function successor(held: Held, records: readonly MutationRecord[], app: Element): HTMLElement | null {
  const page = app.querySelector<HTMLElement>(PAGE)
  const lost = records.find((record) => [...record.removedNodes].some((node) => node.contains(held.element)))
  if (lost === undefined || location.pathname !== held.path) return page
  return nearestTo(lost.target, lost.nextSibling, page?.contains(lost.target) ? page : app) ?? page
}

export function keepFocus(): () => void {
  let held: Held | null = null
  const taken = ({ target }: FocusEvent) => {
    const element = holderOf(target)
    held = element && { element, path: location.pathname }
  }
  const left = ({ target }: FocusEvent) => {
    const element = holderOf(target)
    void later(() => {
      if (held?.element === element && held?.element.isConnected && !isWaiting(held.element) && holderOf(document.activeElement) !== element) held = null
    }, 0)
  }
  const observer = new MutationObserver((records) => {
    if (held === null || (held.element.isConnected && isWaiting(held.element))) return
    if (held.element.isConnected) {
      if (records.some(({ type, target }) => type === 'attributes' && target === held?.element) && document.activeElement === document.body) held.element.focus({ preventScroll: true })
      return
    }
    const lost = held
    held = null
    const app = document.querySelector(APP)
    if (document.activeElement === document.body && app) successor(lost, records, app)?.focus({ preventScroll: true })
  })
  document.addEventListener('focusin', taken, true)
  document.addEventListener('focusout', left)
  observer.observe(document.body, { childList: true, subtree: true, attributeFilter: ['disabled'] })
  return () => {
    observer.disconnect()
    document.removeEventListener('focusin', taken, true)
    document.removeEventListener('focusout', left)
  }
}
