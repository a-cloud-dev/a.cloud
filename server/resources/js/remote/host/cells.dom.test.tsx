import { act } from 'react'
import { afterEach, beforeAll, describe, expect, test } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw, typeIn } from './testing.dom.tsx'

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

const enter = (field: HTMLInputElement, shiftKey = false) => act(async () => void field.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', shiftKey, bubbles: true, cancelable: true })))

const named = (container: HTMLElement, name: string) => {
  const field = container.querySelector<HTMLInputElement>(`input[aria-label="${name}"]`)
  if (!field) throw new Error(`no field ${name}`)
  return field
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

describe('Enter in a cell that is typed into', () => {
  const hours = (text: string) => ({ text, edit: true })
  const week = [
    { id: 'a', cells: ['Berth', hours('2')] },
    { id: 'b', cells: ['Total', '5'] },
    { id: 'c', cells: ['Crane', hours('3')] },
  ]
  const lines: WireNode = [2, 'Table', { label: 'Hours', columns, rows: week }, ['edit'], []]

  test('saves and goes to the same column of the next row that has a field', async () => {
    const { container, sent } = await draw([lines])
    await typeIn(named(container, 'Monday, Berth'), '4')
    await enter(named(container, 'Monday, Berth'))

    expect(sent).toEqual([['edit', { row: 'a', column: 'mon', text: '4' }]])
    expect(document.activeElement).toBe(named(container, 'Monday, Crane'))
    expect(named(container, 'Monday, Crane').selectionEnd).toBe(1)
  })

  test('goes to the row before with Shift', async () => {
    const { container, sent } = await draw([lines])
    await typeIn(named(container, 'Monday, Crane'), '7')
    await enter(named(container, 'Monday, Crane'), true)

    expect(sent).toEqual([['edit', { row: 'c', column: 'mon', text: '7' }]])
    expect(document.activeElement).toBe(named(container, 'Monday, Berth'))
  })

  test('saves once in the last row and stays there', async () => {
    const { container, sent } = await draw([lines])
    const last = named(container, 'Monday, Crane')
    await typeIn(last, '7')
    await enter(last)

    expect(document.activeElement).toBe(last)
    await enter(last)
    await act(async () => last.blur())

    expect(sent).toEqual([['edit', { row: 'c', column: 'mon', text: '7' }]])
    expect(named(container, 'Monday, Crane').value).toBe('7')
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
