type Box = { left: number; top: number; right: number; bottom: number }
export type CardSpot = { x: number; y: number; side: 'left' | 'right' }

const GAP = 8
export const CARD_WIDTH = 384

export function cardSpot(target: Box, room: Box): CardSpot {
  const needed = CARD_WIDTH + 2 * GAP
  const [before, after] = [target.left - room.left, room.right - target.right]
  const y = Math.min(Math.max(target.top, room.top), room.bottom)
  if (Math.max(before, after) < needed) return { x: Math.min(target.right, room.right) - GAP, y, side: 'left' }
  return after >= before ? { x: target.right + GAP, y, side: 'right' } : { x: target.left - GAP, y, side: 'left' }
}
