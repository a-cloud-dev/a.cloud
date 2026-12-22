import { describe, expect, test } from 'vitest'
import type { LiveTile } from '../hooks/liveSnapshot'
import { featuredTile, gridShape, nextLayout, otherTiles, peopleOrder, shownTiles } from './layout'

function tile(identity: string, overrides: Partial<LiveTile> = {}): LiveTile {
  return { identity, name: identity, isLocal: false, micOn: true, camOn: false, speaking: false, handRaised: false, weak: false, camera: null, screen: null, audio: null, ...overrides }
}

describe('speaker layout', () => {
  test('a screen share is always featured, then the person who is speaking, then the first remote person', () => {
    const me = tile('me', { isLocal: true })
    const quiet = tile('quiet')
    const loud = tile('loud', { speaking: true })
    expect(featuredTile([me, quiet, loud])?.identity).toBe('loud')
    expect(featuredTile([me, quiet])?.identity).toBe('quiet')
    expect(featuredTile([me, quiet, loud, tile('presenter', { screen: { attach: (element) => element, detach: (element) => element } })])?.identity).toBe('presenter')
  })

  test('alone in the call you are featured and nobody else is listed', () => {
    const me = tile('me', { isLocal: true })
    expect(featuredTile([me])?.identity).toBe('me')
    expect(otherTiles([me], featuredTile([me]))).toEqual([])
  })

  test('the strip lists everyone except the featured tile and the switch toggles the layout', () => {
    const tiles = [tile('a'), tile('b'), tile('c')]
    expect(otherTiles(tiles, tiles[1]).map((entry) => entry.identity)).toEqual(['a', 'c'])
    expect(nextLayout('grid')).toBe('speaker')
    expect(nextLayout('speaker')).toBe('grid')
  })
})

describe('the grid', () => {
  const area = { width: 1600, height: 900 }

  test('tiles use the space of the window: side by side when it is wide, stacked when it is tall', () => {
    expect(gridShape(1, area, 0)).toEqual({ columns: 1, width: 1600, height: 900 })
    expect(gridShape(4, area, 0)).toEqual({ columns: 2, width: 800, height: 450 })
    expect(gridShape(3, { width: 390, height: 700 }, 0).columns).toBe(1)
    expect(gridShape(9, area, 8).columns).toBe(3)
  })

  test('every tile fits into the window with its gaps', () => {
    for (let count = 1; count <= 16; count += 1) {
      const { columns, width, height } = gridShape(count, area, 8)
      expect(columns * width + (columns - 1) * 8).toBeLessThanOrEqual(area.width)
      expect(Math.ceil(count / columns) * height + (Math.ceil(count / columns) - 1) * 8).toBeLessThanOrEqual(area.height)
    }
  })

  test('large calls keep you, raised hands and speakers on the stage and count the rest', () => {
    const crowd = [...Array.from({ length: 20 }, (_, id) => tile(`p${id}`)), tile('hand', { handRaised: true }), tile('loud', { speaking: true }), tile('me', { isLocal: true })]
    const { shown, hidden } = shownTiles(crowd, 16)
    expect(shown).toHaveLength(15)
    expect(hidden).toBe(8)
    expect(shown.map((entry) => entry.identity)).toEqual(expect.arrayContaining(['hand', 'loud', 'me']))
    expect(shownTiles(crowd.slice(0, 16), 16).hidden).toBe(0)
  })

  test('the list of people starts with raised hands, then you, then names', () => {
    expect(peopleOrder([tile('Zoe'), tile('Ada'), tile('me', { isLocal: true }), tile('Kim', { handRaised: true })]).map((entry) => entry.identity)).toEqual(['Kim', 'me', 'Ada', 'Zoe'])
  })
})
