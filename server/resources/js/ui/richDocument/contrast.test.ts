import { describe, expect, it } from 'vitest'
import { SURFACE, contrast, paintBackground, parseColor, readableText } from './contrast'

describe('contrast', () => {
  it('reads six digit colours only', () => {
    expect(parseColor('#ff8000')).toEqual([255, 128, 0])
    expect(parseColor('red')).toBeNull()
    expect(parseColor(null)).toBeNull()
  })

  it('measures black on white at 21', () => {
    expect(contrast([0, 0, 0], [255, 255, 255])).toBeCloseTo(21, 0)
  })

  it('keeps a dark sender colour on the light page and drops it on the dark page', () => {
    expect(readableText('#222222', SURFACE.light)).toBe('#222222')
    expect(readableText('#222222', SURFACE.dark)).toBeUndefined()
  })

  it('drops a pale grey that cannot be read on white', () => {
    expect(readableText('#dddddd', SURFACE.light)).toBeUndefined()
  })

  it('removes light backgrounds in the dark theme and keeps them in the light one', () => {
    expect(paintBackground('#ffffff', SURFACE.dark, 'dark')).toEqual({ background: SURFACE.dark, css: undefined })
    expect(paintBackground('#ffffff', SURFACE.light, 'light').css).toBe('#ffffff')
  })

  it('keeps a dark brand colour behind white text in both themes', () => {
    const paint = paintBackground('#1a237e', SURFACE.dark, 'dark')
    expect(paint.css).toBe('#1a237e')
    expect(readableText('#ffffff', paint.background)).toBe('#ffffff')
  })
})
