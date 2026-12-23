import { act } from 'react'
import { afterEach, beforeAll, describe, expect, test } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

afterEach(cleanup)

beforeAll(() => {
  for (const name of ['offsetWidth', 'offsetHeight', 'clientWidth', 'clientHeight']) Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get: () => 800 })
})

const columns = [{ key: 'task', title: 'Task' }, { key: 'mon', title: 'Monday', align: 'end' }]
const rows = [{ id: 'a', cells: ['Berth', { text: '2', edit: true }] }]
const table = (events: string[]): WireNode => [2, 'Table', { label: 'Hours', columns, rows }, events, []]

const commit = async (field: HTMLInputElement, value: string) => {
  await act(async () => {
    field.focus()
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(field, value)
    field.dispatchEvent(new Event('input', { bubbles: true }))
  })
  await act(async () => field.blur())
}

describe('a cell that is typed into', () => {
  test('is a field named after its column and row, and tells what was typed', async () => {
    const view = await draw([table(['edit', 'press'])])
    const field = view.container.querySelector<HTMLInputElement>('input[aria-label="Monday, Berth"]')

    if (!field) throw new Error('no field')
    await click(field)
    await commit(field, '3')

    expect(view.sent).toEqual([['edit', { row: 'a', column: 'mon', text: '3' }]])
  })

  test('is text where the page does not listen', async () => {
    const view = await draw([table([])])

    expect(view.container.querySelector('input')).toBeNull()
    expect(view.container.textContent).toContain('2')
  })
})

describe('a chip with a face', () => {
  test('shows the face, is named by its words and is pressed as any other', async () => {
    const view = await draw([[2, 'ToggleChip', { label: 'Pia Nord', pressed: false, mark: { kind: 'avatar', name: 'Pia Nord' } }, ['change'], []]])
    const chip = view.container.querySelector('button[aria-pressed]')

    expect(chip?.getAttribute('aria-label')).toBe('Pia Nord')
    expect(chip?.textContent).not.toContain('Pia Nord')
    await click(chip)

    expect(view.sent).toEqual([['change', true]])
  })
})
