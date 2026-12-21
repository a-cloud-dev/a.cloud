import { describe, expect, test } from 'vitest'
import { readTransition, startEffect, transitionParams } from './transitionModel'

describe('PowerPoint transition settings', () => {
  test('reads a native effect without substituting defaults and refuses unfamiliar effects', () => {
    expect(readTransition({ kind: 'push', option: 'r', durationMs: 1370 })).toEqual({ kind: 'push', option: 'r', duration: '1370' })
    expect(readTransition(null)).toEqual(startEffect('none'))
    expect(transitionParams(readTransition({ kind: 'morph' }), 0)).toBeNull()
  })

  test('writes only a valid direction and a whole duration for the explicit slide', () => {
    const draft = { ...startEffect('wipe'), option: 'ru', duration: '59000' }
    expect(transitionParams(draft, 3)).toEqual({ kind: 'wipe', option: 'ru', duration: 59000, index: 3 })
    for (const duration of ['-1', '59001', '1.2', '1e3', '']) expect(transitionParams({ ...draft, duration }, 3)).toBeNull()
    expect(transitionParams({ ...draft, kind: 'push' }, 3)).toBeNull()
  })
})
