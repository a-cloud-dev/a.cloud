type Box = { left: number; top: number; right: number; bottom: number }
export type CardSpot = { x: number; y: number; side: 'left' | 'right' | 'top' | 'bottom' }

const GAP = 8
export const CARD_WIDTH = 384
const LEAST_HEIGHT = 320

export function cardSpot(target: Box, room: Box): CardSpot {
  const needed = CARD_WIDTH + 2 * GAP
  const [before, after] = [target.left - room.left, room.right - target.right]
  const y = Math.min(Math.max(target.top, room.top), room.bottom)
  const isNarrow = target.right - target.left < CARD_WIDTH
  if (Math.max(before, after) < needed && isNarrow) {
    const [above, below] = [target.top - room.top, room.bottom - target.bottom]
    if (Math.max(above, below) >= LEAST_HEIGHT) return below >= above ? { x: target.left, y: target.bottom + GAP, side: 'bottom' } : { x: target.left, y: target.top - GAP, side: 'top' }
  }
  if (Math.max(before, after) < needed) return { x: Math.min(target.right, room.right) - GAP, y, side: 'left' }
  return after >= before ? { x: target.right + GAP, y, side: 'right' } : { x: target.left - GAP, y, side: 'left' }
}
