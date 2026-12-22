const FOCUSABLE = 'button, a[href], input, [tabindex]'

export function returnFocusInto(holder: HTMLElement | null): void {
  if (document.activeElement !== document.body) return
  const target = holder?.matches(FOCUSABLE) ? holder : holder?.querySelector<HTMLElement>(FOCUSABLE)
  target?.focus()
}
