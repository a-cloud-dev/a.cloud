import type { ScheduleAnchor } from '../schedule/types'

const GAP = 8
const WIDEST_SHARE = 0.4

const entryOf = (key: string) => document.querySelector<HTMLElement>(`[data-occ="${CSS.escape(key)}"]`)

export function besideEntry(key: string, point: ScheduleAnchor): ScheduleAnchor {
  const box = entryOf(key)?.getBoundingClientRect()
  if (!box || box.width === 0 || box.width > window.innerWidth * WIDEST_SHARE) return point
  return box.left + box.width / 2 > window.innerWidth / 2 ? { x: box.left - GAP, y: box.top, side: 'left' } : { x: box.right + GAP, y: box.top, side: 'right' }
}

export function focusEntry(key: string) {
  entryOf(key)?.focus()
}
