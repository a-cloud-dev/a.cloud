const FOCUSABLE = 'button, a[href], input, [tabindex]'

export function returnFocusInto(holder: HTMLElement | null): void {
  if (document.activeElement !== document.body) return
  const target = holder?.matches(FOCUSABLE) ? holder : holder?.querySelector<HTMLElement>(FOCUSABLE)
  target?.focus()
}

export function keepMovedFocus(event: Event): void {
  const active = document.activeElement
  if (active instanceof HTMLInputElement && !(event.target instanceof Node && event.target.contains(active))) event.preventDefault()
}
