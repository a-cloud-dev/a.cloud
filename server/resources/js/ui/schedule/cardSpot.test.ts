import fc from 'fast-check'
import { describe, expect, test } from 'vitest'
import { CARD_WIDTH, cardSpot } from './cardSpot'

const room = { left: 240, top: 100, right: 1440, bottom: 900 }

describe('where the card of an entry stands', () => {
  test('beside the entry, on the side with more room', () => {
    expect(cardSpot({ left: 300, top: 200, right: 460, bottom: 260 }, room)).toEqual({ x: 468, y: 200, side: 'right' })
    expect(cardSpot({ left: 1200, top: 200, right: 1360, bottom: 260 }, room)).toEqual({ x: 1192, y: 200, side: 'left' })
  })

  test('never over the entry nor over what stands beside the calendar while there is room', () => {
    fc.assert(
      fc.property(fc.integer({ min: 240, max: 1280 }), fc.integer({ min: 20, max: 380 }), (left, width) => {
        const target = { left, top: 300, right: Math.min(left + width, 1440), bottom: 340 }
        const { x, side } = cardSpot(target, room)
        const card = side === 'right' ? { left: x, right: x + CARD_WIDTH } : { left: x - CARD_WIDTH, right: x }
        expect(card.left).toBeGreaterThanOrEqual(room.left)
        expect(card.right).toBeLessThanOrEqual(room.right)
        expect(card.left >= target.right || card.right <= target.left).toBe(true)
      }),
    )
  })

  test('below or above an entry with too little room on either side', () => {
    const tablet = { left: 0, top: 50, right: 768, bottom: 1024 }
    expect(cardSpot({ left: 362, top: 640, right: 462, bottom: 690 }, tablet)).toEqual({ x: 362, y: 632, side: 'top' })
    expect(cardSpot({ left: 362, top: 200, right: 462, bottom: 250 }, tablet)).toEqual({ x: 362, y: 258, side: 'bottom' })
    expect(cardSpot({ left: 362, top: 200, right: 462, bottom: 250 }, { ...tablet, bottom: 400 }).side).toBe('left')
  })

  test('an entry as wide as the day keeps its title free: the card stands over its end', () => {
    expect(cardSpot({ left: 300, top: 200, right: 1436, bottom: 260 }, room)).toEqual({ x: 1428, y: 200, side: 'left' })
  })

  test('an entry scrolled out of sight keeps the card in the calendar', () => {
    expect(cardSpot({ left: 300, top: -50, right: 460, bottom: 10 }, room).y).toBe(100)
  })
})
