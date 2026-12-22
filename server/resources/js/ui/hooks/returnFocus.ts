const FOCUSABLE = 'button, a[href], input, [tabindex]'

export function returnFocusInto(holder: HTMLElement | null): void {
  if (document.activeElement !== document.body) return
  holder?.querySelector<HTMLElement>(FOCUSABLE)?.focus()
}
