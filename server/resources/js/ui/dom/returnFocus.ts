const FOCUSABLE = 'button, a[href], input, [tabindex]'
const FALLBACK = 'main'

const openers = new WeakMap<Element, HTMLElement>()
const withoutOpener = new WeakSet<Element>()

export function giveFocus(element: HTMLElement): void {
  if (element instanceof HTMLIFrameElement) element.contentWindow?.focus()
  if (document.activeElement !== element) element.focus()
}

export function returnFocusInto(holder: HTMLElement | null): void {
  if (document.activeElement !== document.body) return
  const target = holder?.matches(FOCUSABLE) ? holder : holder?.querySelector<HTMLElement>(FOCUSABLE)
  if (target) giveFocus(target)
}

export function keepMovedFocus(event: Event): void {
  const active = document.activeElement
  if (active?.closest('input, aside') && !(event.target instanceof Node && event.target.contains(active))) event.preventDefault()
}

export function openerOf(element: Element | null): HTMLElement | null {
  const menu = element?.closest('[role="menu"]')
  if (!menu) return element instanceof HTMLElement && element !== document.body ? element : null
  return openerOf(document.getElementById(menu.getAttribute('aria-labelledby') ?? ''))
}

export function rememberOpener(shown: Element, opener: HTMLElement | null): void {
  if (opener) openers.set(shown, opener)
  else if (!openers.has(shown)) withoutOpener.add(shown)
}

export function handOverOpener(gone: Element): void {
  for (let at = document.activeElement; at; at = at.parentElement) {
    if (withoutOpener.has(at) && !openers.has(at)) return rememberOpener(at, openerBehind(gone))
  }
}

export function openerBehind(shown: Element | null): HTMLElement | null {
  for (let at = shown; at; at = at.parentElement) {
    const opener = openers.get(at)
    if (opener) return lastingOpener(opener)
  }
  return document.querySelector<HTMLElement>(FALLBACK)
}

export function lastingOpener(element: HTMLElement | null): HTMLElement | null {
  return element?.isConnected ? element : openerBehind(element)
}
