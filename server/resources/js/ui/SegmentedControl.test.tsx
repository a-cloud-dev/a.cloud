import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { SegmentedControl } from './SegmentedControl'

const items = [
  { id: 'day', label: 'Day' },
  { id: 'week', label: 'Week' },
]

describe('SegmentedControl', () => {
  test('exactly the chosen segment is checked', () => {
    const html = renderToStaticMarkup(<SegmentedControl items={items} value="week" onChange={() => undefined} label="View" />)
    expect(html).toContain('aria-label="View"')
    expect(html.match(/aria-checked="true"/g)).toHaveLength(1)
    expect(html).toMatch(/aria-label="Week"[^>]*aria-checked="true"|aria-checked="true"[^>]*aria-label="Week"/)
  })

  test('the chosen segment is a white chip, never the accent', () => {
    const html = renderToStaticMarkup(<SegmentedControl items={items} value="day" onChange={() => undefined} label="View" />)
    expect(html).toContain('aria-checked:bg-background')
    expect(html).not.toMatch(/aria-checked:bg-primary/)
  })

  test('without visible labels every segment keeps its name', () => {
    const html = renderToStaticMarkup(<SegmentedControl iconOnly items={items.map((item) => ({ ...item, icon: <i /> }))} value="day" onChange={() => undefined} label="View" />)
    expect(html).toContain('aria-label="Day"')
    expect(html).not.toContain('<span>Day</span>')
  })

  test('block fills the width', () => {
    const html = renderToStaticMarkup(<SegmentedControl block items={items} value="day" onChange={() => undefined} label="View" />)
    expect(html).toContain('w-full')
  })
})
