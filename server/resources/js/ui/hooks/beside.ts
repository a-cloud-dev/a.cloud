import type { ScheduleAnchor } from '../schedule/types'

const GAP = 8
const CARD_ROOM = 400

const entryOf = (key: string) => document.querySelector<HTMLElement>(`[data-occ="${CSS.escape(key)}"]`)

export function besideEntry(key: string, point: ScheduleAnchor): ScheduleAnchor {
  const box = entryOf(key)?.getBoundingClientRect()
  if (!box || box.width === 0) return point
  if (window.innerWidth - box.right >= CARD_ROOM) return { x: box.right + GAP, y: box.top, side: 'right' }
  if (box.left >= CARD_ROOM) return { x: box.left - GAP, y: box.top, side: 'left' }
  return { x: box.left, y: box.bottom + GAP, side: 'bottom' }
}

export function withRoom(point: ScheduleAnchor): ScheduleAnchor {
  const cramped = (point.side === 'right' && window.innerWidth - point.x < CARD_ROOM) || (point.side === 'left' && point.x < CARD_ROOM)
  return cramped ? { x: point.x, y: point.y, side: 'bottom' } : point
}

export function focusEntry(key: string) {
  entryOf(key)?.focus()
}
