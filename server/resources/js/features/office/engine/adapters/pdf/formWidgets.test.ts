import { describe, expect, it } from 'vitest'
import type { PdfField } from './types'
import { editableTabStops, nextWidget, widgetsInReadingOrder } from './formWidgets'

const widget = (page: number, x: number, y: number, on: string | null = null) => ({ page, x, y, w: 50, h: 12, on })
const field = (name: string, widgets: PdfField['widgets'], extra: Partial<PdfField> = {}): PdfField => ({
  name, widgets, kind: 'text', value: [], options: [], multiline: false, readOnly: false, maxLen: null, tooltip: null, ...extra,
})

describe('PDF form tab order', () => {
  it('orders real widgets visually, skips unsupported and locked fields, and traverses off-screen pages in both directions', () => {
    const widgets = widgetsInReadingOrder([
      field('Last', [widget(7, 45, 80)]),
      field('Locked', [widget(0, 0, 10)], { readOnly: true }),
      field('Signature', [widget(0, 0, 4)], { kind: 'signature' }),
      field('Right', [widget(0, 100, 20)]),
      field('Left', [widget(0, 20, 20)]),
    ])
    expect(widgets.map(({ field }) => field.name)).toEqual(['Locked', 'Left', 'Right', 'Last'])
    const stops = editableTabStops(widgets, false)
    expect(stops.map(({ field }) => field.name)).toEqual(['Left', 'Right', 'Last'])
    const [left, right, last] = stops
    if (!left || !right || !last) throw new Error('missing test widget')
    expect(nextWidget(stops, left, -1)).toBeUndefined()
    expect(nextWidget(stops, right, 1)).toBe(last)
    expect(nextWidget(stops, last, -1)).toBe(right)
    expect(nextWidget(stops, last, 1)).toBeUndefined()
    expect(editableTabStops(widgets, true)).toEqual([])
  })

  it('uses the selected radio widget as the tab stop and can leave the group from any option', () => {
    const widgets = widgetsInReadingOrder([
      field('Choice', [widget(0, 0, 0, 'No'), widget(0, 12, 0, 'Yes')], { kind: 'radio', value: ['Yes'] }),
      field('After', [widget(0, 0, 25)]),
    ])
    const stops = editableTabStops(widgets, false)
    expect(stops.map(({ widget }) => widget.on)).toEqual(['Yes', null])
    const [first] = widgets
    if (!first) throw new Error('missing test widget')
    expect(nextWidget(stops, first, 1)?.field.name).toBe('After')
  })
})
