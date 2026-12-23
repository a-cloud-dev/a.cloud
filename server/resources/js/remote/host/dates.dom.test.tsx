import { afterEach, beforeAll, describe, expect, test } from 'vitest'
import { cleanup, draw } from './testing.dom.tsx'

afterEach(cleanup)

beforeAll(() => {
  for (const [name, size] of [['offsetWidth', 800], ['offsetHeight', 600], ['clientWidth', 800], ['clientHeight', 600]] as const) Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get: () => size })
})

const columns = [{ key: 'due', title: 'Due' }]

describe('a day in a page', () => {
  test('is written in the language of the person, in a table as anywhere', async () => {
    const view = await draw([[2, 'Table', { label: 'Tasks', columns, rows: [{ id: 'a', cells: [{ kind: 'date', value: '2027-02-03' }] }] }, [], []]])

    expect(view.container.querySelector('time')?.textContent).toBe('Feb 3, 2027')
    expect(view.container.textContent).not.toContain('2027-02-03')
  })

  test('stands by itself, beside a property or in a line', async () => {
    const view = await draw([[2, 'DateText', { value: '2027-02-03' }, [], []]])

    expect(view.container.querySelector('time')?.getAttribute('dateTime')).toBe('2027-02-03')
    expect(view.container.textContent).toBe('Feb 3, 2027')
  })
})
