import { describe, expect, test } from 'vitest'
import type { LiveTile } from '../hooks/liveSnapshot'
import { featuredTile, nextLayout, otherTiles } from './layout'

function tile(identity: string, overrides: Partial<LiveTile> = {}): LiveTile {
  return { identity, name: identity, isLocal: false, micOn: true, camOn: false, speaking: false, handRaised: false, camera: null, screen: null, audio: null, ...overrides }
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
