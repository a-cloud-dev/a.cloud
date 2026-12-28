const STOPS = 'a[href], button, input, select, textarea, [tabindex], [contenteditable="true"]'
const PRESSED = ['button', 'checkbox', 'file', 'radio', 'reset', 'submit'].map((type) => `:not([type="${type}"])`).join('')
const FIELDS = `input${PRESSED}, select, textarea, [contenteditable="true"], [role="combobox"]`

const isStop = (element: HTMLElement): boolean => (element.tabIndex >= 0 || (element.isContentEditable && !element.hasAttribute('tabindex'))) && !element.matches(':disabled') && element.getClientRects().length > 0

export function fieldAfter(window: HTMLElement, from: HTMLElement): HTMLElement | null {
  if (!from.matches(FIELDS) || from.closest('footer')) return null
  const stops = [...window.querySelectorAll<HTMLElement>(STOPS)].filter(isStop)
  const after = stops.slice(stops.indexOf(from) + 1)
  const line = from.closest('[data-line]')?.closest('[data-slot="row"]')
  const isPassed = (stop: HTMLElement): boolean => {
    if (stop.closest('[role="toolbar"]')) return true
    if (stop.matches(FIELDS) || stop.closest('footer')) return false
    return from.isContentEditable || line?.contains(stop) === true
  }
  const next = after.find((stop) => !isPassed(stop)) ?? null
  return next === after[0] ? null : next
}
