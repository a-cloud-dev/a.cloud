import { describe, expect, it } from 'vitest'
import { boxFrom, layerAt, paintBox, rectEditable, viewportBox } from './geometry'
import type { DesignLayer } from './model'

const box = { x: 10, y: 20, width: 120, height: 80 }

function layer(id: string, patch: Partial<DesignLayer> = {}): DesignLayer {
  return { ...box, bounds: box, id, name: id, parentId: null, kind: 'rectangle', rotation: 0, visible: true, locked: false, ...patch }
}

describe('native Design coordinates', () => {
  it('normalizes reverse drags and centers the renderer bounds inside the paint box', () => {
    expect(boxFrom({ x: 30, y: 40 }, { x: 10, y: 5 })).toEqual({ x: 10, y: 5, width: 20, height: 35 })
    const fit = paintBox({ ...box, url: 'fixture' })
    const view = viewportBox(fit, 2, { x: 0, y: 0 })
    expect(view.x + view.width / 2).toBe(box.x + box.width / 2)
    expect(view.y + view.height / 2).toBe(box.y + box.height / 2)
    expect(view.width).toBe(fit.width / 2)
  })

  it('selects the topmost visible layer without hitting hidden descendants', () => {
    const point = { x: 20, y: 30 }
    const group = layer('group', { kind: 'frame', visible: false })
    const child = layer('nested', { parentId: group.id })
    expect(layerAt([layer('bottom'), group, child], point)?.id).toBe('bottom')
  })

  it('does not expose geometry edits for rectangles under a locked layer', () => {
    const group = layer('group', { kind: 'frame', locked: true })
    const child = layer('nested', { parentId: group.id })
    expect(rectEditable(child, [group, child])).toBe(false)
    expect(rectEditable(child, [{ ...group, locked: false }, child])).toBe(true)
  })
})
