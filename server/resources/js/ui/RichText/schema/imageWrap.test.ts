import { describe, expect, test } from 'vitest'
import { imageWrapCss } from './imageWrap'

describe('image wrapping', () => {
  test('floats left and right with a gap on the text side and breaks onto its own line', () => {
    expect(imageWrapCss('left', null)).toContain('float:left')
    expect(imageWrapCss('right', null)).toContain('float:right')
    expect(imageWrapCss('left', { top: 1, right: 2, bottom: 3, left: 4 })).toContain('margin:1pt 2pt 3pt 4pt')
    expect(imageWrapCss('break', null)).toBe('display:block;clear:both')
    expect(imageWrapCss('inline', null)).toBe('')
  })
})
