import { describe, expect, it } from 'vitest'
import { clampOffset, cropSource, type CropView } from './crop'

const WIDE: CropView = { width: 800, height: 400, frame: 200, zoom: 1, x: 0, y: 0 }

describe('crop', () => {
  it('crops the centre square of a wide picture by default', () => {
    expect(cropSource(WIDE)).toEqual({ sx: 200, sy: 0, size: 400 })
  })

  it('crops a smaller area when zoomed in', () => {
    expect(cropSource({ ...WIDE, zoom: 2 })).toEqual({ sx: 300, sy: 100, size: 200 })
  })

  it('cannot be dragged past the picture edge', () => {
    expect(clampOffset({ ...WIDE, x: 9999, y: 9999 })).toEqual({ x: 100, y: 0 })
    expect(cropSource({ ...WIDE, x: 9999 }).sx).toBe(0)
  })

  it('moves the crop opposite to the drag', () => {
    expect(cropSource({ ...WIDE, x: 100 }).sx).toBe(0)
  })
})
