import { act } from 'react'
import { afterEach, beforeAll, describe, expect, test } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

beforeAll(async () => {
  Object.assign(globalThis, {
    ResizeObserver: class {
      report: (entries: object[]) => void
      constructor(report: (entries: object[]) => void) {
        this.report = report
      }
      observe() {
        this.report([{ contentRect: { width: 600, height: 240 } }])
      }
      unobserve() {}
      disconnect() {}
    },
  })
  await import('./chart.tsx')
})

afterEach(() => cleanup())

const burndown = {
  label: 'Burndown',
  kind: 'line',
  x: { kind: 'days', label: 'Day', values: ['2026-03-02', '2026-03-03', '2026-03-04'], notes: ['', 'HAR-4', ''] },
  series: [
    { id: 'left', label: 'Remaining', signal: 'blue', values: [21, 13, null] },
    { id: 'done', label: 'Done', values: [0, 8, null] },
  ],
  target: { label: 'Ideal', values: [21, 10.5, 0] },
}

const chart = async (extra: object = {}, events: string[] = []) => {
  const wire: WireNode = [2, 'Chart', { ...burndown, ...extra }, events, []]
  const drawn = await draw([wire])
  await act(() => new Promise((resolve) => setTimeout(resolve, 0)))
  return drawn
}

const press = (target: Element | null, key: string) => act(async () => void target?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true })))
const plot = () => document.querySelector('[data-slot="chart-plot"]')
const series = (id: string) => document.querySelector(`[data-series="${id}"]`)
const legend = (name: string) => [...document.querySelectorAll('button')].find((each) => each.textContent === name)
const said = () => document.querySelector('[aria-live]')?.textContent

describe('a chart of a page', () => {
  test('draws its series and its target', async () => {
    const { container } = await chart()

    expect(plot()?.getAttribute('aria-label')).toBe('Burndown')
    expect(series('left')?.querySelector('path')?.getAttribute('d')).toMatch(/^M/)
    expect(series('done')).not.toBeNull()
    expect(container.querySelector('[data-target] path')).not.toBeNull()
  })

  test('has a table with the numbers', async () => {
    const { container } = await chart()
    const rows = [...container.querySelectorAll('table tr')].map((row) => [...row.children].map((cell) => cell.textContent))

    expect(container.querySelector('caption')?.textContent).toBe('Burndown')
    expect(rows[0]).toEqual(['Day', 'Remaining', 'Done', 'Ideal'])
    expect(rows[2]).toEqual(['Tue, Mar 3, 2026 · HAR-4', '13', '8', '10.5'])
    expect(rows[3]?.[1]).toBe('')
  })

  test('the legend switches a series off and on', async () => {
    await chart()

    await click(legend('Remaining'))
    expect(series('left')).toBeNull()
    expect(legend('Remaining')?.getAttribute('aria-pressed')).toBe('false')

    await click(legend('Remaining'))
    expect(series('left')).not.toBeNull()
  })

  test('the keyboard walks along and hears the exact values', async () => {
    await chart()

    await press(plot(), 'Home')
    await press(plot(), 'ArrowRight')
    expect(said()).toBe('Tue, Mar 3, 2026 · HAR-4: Remaining 13, Done 8, Ideal 10.5')
    expect(document.querySelector('[data-slot="chart-tip"]')?.textContent).toContain('10.5')

    await press(plot(), 'Escape')
    expect(said()).toBe('')
    expect(document.querySelector('[data-slot="chart-tip"]')).toBeNull()
  })

  test('stacked bars stand on each other', async () => {
    await chart({ kind: 'bar', stacked: true, target: undefined })
    const top = (id: string) => series(id)?.querySelector('path')?.getAttribute('d')

    expect(top('left')).toBeTruthy()
    expect(top('left')).not.toBe(top('done'))
  })

  test('single points have their average', async () => {
    const { container } = await chart({ kind: 'points', series: [{ id: 'age', label: 'Cycle time', values: [2, 5, 3] }], target: undefined, average: { label: 'Average', value: 3.3 } })

    expect(series('age')?.querySelectorAll('[data-point]')).toHaveLength(3)
    expect(container.querySelector('[data-average] line')).not.toBeNull()
    expect(container.querySelector('[data-slot="chart-legend"]')?.textContent).toContain('Average')
  })

  test('a ring says its parts and the whole in the words of the app', async () => {
    const parts = { kind: 'words', label: 'Calendar', values: ['Boats', 'Home'], notes: ['12:45 h', '6:00 h'] }
    const { container } = await chart({ kind: 'ring', x: parts, series: [{ id: 'hours', label: 'Hours', values: [12.75, 6] }], target: undefined, whole: { label: 'In events', text: '18:30 h' } })

    expect(container.querySelector('[data-slot="chart-ring"]')?.textContent).toBe('18:30 hIn events')
    expect(container.querySelector('[data-slot="chart-parts"]')?.textContent).toBe('Boats12:45 h68%Home6:00 h32%')
  })

  test('says so when there is nothing to draw', async () => {
    const { container } = await chart({ series: [], target: undefined, empty: 'The sprint has not started' })

    expect(container.textContent).toContain('The sprint has not started')
    expect(plot()).toBeNull()
  })

  test('a point opens by pointer and by keys, and the keys change the series', async () => {
    const { sent } = await chart({}, ['press'])

    await press(plot(), 'Home')
    await press(plot(), 'Enter')
    await press(plot(), 'ArrowDown')
    expect(said()).toBe('Mon, Mar 2, 2026: Done 0')
    await press(plot(), 'Enter')

    expect(sent).toEqual([
      ['press', { series: 'left', at: 0 }],
      ['press', { series: 'done', at: 0 }],
    ])
  })

  test('a bar opens when it is clicked', async () => {
    const { sent } = await chart({ kind: 'bar', target: undefined }, ['press'])

    await click(series('done')?.querySelector('[data-at="1"]'))

    expect(sent).toEqual([['press', { series: 'done', at: 1 }]])
  })
})
