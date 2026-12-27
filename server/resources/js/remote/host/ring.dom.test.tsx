import { act } from 'react'
import { afterEach, beforeAll, describe, expect, test } from 'vitest'
import { ENTRY_STROKE } from '@/ui/theme/entryFill'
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

afterEach(cleanup)

const share = {
  label: 'By status',
  kind: 'ring',
  x: { kind: 'words', label: 'Status', values: ['Open', 'In progress', 'Done'], signals: ['blue', 'amber', 'green'] },
  series: [{ id: 'issues', label: 'Issues', values: [6, 0, 2] }],
}

const chart = async (props: object, events: string[] = []) => {
  const wire: WireNode = [2, 'Chart', { ...share, ...props }, events, []]
  const drawn = await draw([wire])
  await act(() => new Promise((resolve) => setTimeout(resolve, 0)))
  return drawn
}

const part = (at: number) => document.querySelector(`[data-slot="chart-ring"] [data-at="${at}"]`)
const rows = () => [...document.querySelectorAll('[data-slot="chart-parts"] li')].map((row) => row.textContent)

describe('a ring of parts', () => {
  test('draws each part in its colour, with its number and share, and the whole in the middle', async () => {
    await chart({})

    expect([part(0)?.getAttribute('class'), part(1), part(2)?.getAttribute('class')]).toEqual([ENTRY_STROKE.blue, null, ENTRY_STROKE.green])
    expect(rows()).toEqual(['Open675%', 'In progress00%', 'Done225%'])
    expect(document.querySelector('[data-slot="chart-ring"]')?.textContent).toBe('8Issues')
  })

  test('a part pressed in the ring or in the list is told', async () => {
    const { sent } = await chart({}, ['press'])

    await click(part(2) ?? undefined)
    await click([...document.querySelectorAll('button')].find((button) => button.textContent?.startsWith('Open')))

    expect(sent).toEqual([
      ['press', { series: 'issues', at: 2 }],
      ['press', { series: 'issues', at: 0 }],
    ])
  })

  test('says it has nothing instead of an empty circle', async () => {
    const { container } = await chart({ series: [{ id: 'issues', label: 'Issues', values: [0, 0, 0] }], empty: 'No issues yet' })

    expect(part(0)).toBeNull()
    expect(container.textContent).toContain('No issues yet')
  })
})

describe('a line in steps', () => {
  test('stays level until the next value', async () => {
    const days = { kind: 'days', label: 'Day', values: ['2026-03-02', '2026-03-03', '2026-03-04'] }
    await chart({ kind: 'line', curve: 'step', x: days, series: [{ id: 'left', label: 'Left', values: [8, 5, 2] }] })

    expect(document.querySelector('[data-series="left"] path')?.getAttribute('d')).toMatch(/^M[\d.,]+H[\d.]+V[\d.]+H[\d.]+V[\d.]+$/)
  })
})
