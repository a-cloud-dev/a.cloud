import { act } from 'react'
import { afterEach, describe, expect, test } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw, typeIn } from './testing.dom.tsx'

afterEach(() => cleanup())

const panel = (type: string, props: object, events: string[]): WireNode[] => [
  [2, 'Properties', { label: 'Details' }, [], [3]],
  [3, 'Property', { label: 'Field' }, [], [4]],
  [4, type, { ...props }, events, []],
]

const input = (container: HTMLElement): HTMLInputElement => {
  const found = container.querySelector('input')
  if (!found) throw new Error('no input')
  return found
}

const type = (field: HTMLInputElement, value: string) =>
  act(() => {
    field.focus()
    field.value = value
  })

const key = (target: Element, name: string) => act(() => void target.dispatchEvent(new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true })))

const options = [
  { value: 'todo', label: 'To Do', signal: 'gray' },
  { value: 'done', label: 'Done', signal: 'green' },
]

describe('a toolbar in one line', () => {
  const row: WireNode = [2, 'Row', {}, [], [3, 4, 5, 6]]
  const tools: WireNode[] = [
    [3, 'SearchField', { label: 'Filter issues', value: '' }, ['change', 'submit'], []],
    [4, 'ToggleChip', { label: 'My issues', pressed: false }, ['change'], []],
    [5, 'Spacer', {}, [], []],
    [6, 'Select', { label: 'Grouping', value: 'todo', options, compact: true }, ['change'], []],
  ]

  test('has a search field, a chip, a space and a choice without a visible label', async () => {
    const view = await draw([row, ...tools])

    expect(view.container.querySelector('[role="search"] input')?.getAttribute('aria-label')).toBe('Filter issues')
    expect(view.container.querySelector('[data-slot="spacer"]')).not.toBeNull()
    expect(view.container.querySelector('button[aria-label="Grouping: To Do"]')).not.toBeNull()
    expect(view.container.querySelector('label')).toBeNull()
  })

  test('typing, Enter and the chip reach the plugin', async () => {
    const view = await draw([row, ...tools])
    const field = input(view.container)
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(field, 'print')
      field.dispatchEvent(new Event('input', { bubbles: true }))
    })
    await key(field, 'Enter')
    await click(view.container.querySelector('[data-slot="toggle-chip"]'))

    expect(view.sent).toEqual([['change', 'print'], ['submit', 'print'], ['change', true]])
    expect(view.container.querySelector('[data-slot="toggle-chip"]')?.getAttribute('aria-pressed')).toBe('true')
  })
})

describe('a search field in a form', () => {
  const inside: WireNode[] = [
    [2, 'Form', { label: 'Move' }, ['submit'], [3]],
    [3, 'SearchField', { label: 'Find a page', value: '' }, ['change', 'submit'], []],
  ]

  test('keeps Enter for itself and leaves the form as it is', async () => {
    const view = await draw(inside)
    const field = input(view.container)
    await key(field, 'Enter')

    expect(field.form?.getAttribute('aria-label')).toBe('Move')
    expect(view.sent).toEqual([['submit', '']])
  })
})

describe('the line for a new row in a form', () => {
  test('adds on Enter and leaves the form as it is', async () => {
    const view = await draw([
      [2, 'Form', { label: 'Move' }, ['submit'], [3]],
      [3, 'Table', { label: 'Stops', columns: [{ key: 'stop', title: 'Stop' }], rows: [], adding: 'Add a stop' }, ['add'], []],
    ])
    const field = input(view.container)
    await typeIn(field, 'Pier 4')
    await key(field, 'Enter')

    expect(field.form?.getAttribute('aria-label')).toBe('Move')
    expect(view.sent).toEqual([['add', 'Pier 4']])
    expect(field.value).toBe('')
  })
})

describe('the rows of a thing', () => {
  test('name each value beside it', async () => {
    const view = await draw(panel('TextField', { label: 'Points', value: '3' }, ['commit']))

    expect(view.container.querySelector('dl[aria-label="Details"] dt')?.textContent).toBe('Field')
    expect(input(view.container).getAttribute('aria-label')).toBe('Points')
  })

  test('a text is committed on Enter and not while typing', async () => {
    const view = await draw(panel('TextField', { label: 'Points', value: '3' }, ['commit']))
    type(input(view.container), '5')
    expect(view.sent).toEqual([])
    key(input(view.container), 'Enter')

    expect(view.sent).toEqual([['commit', '5']])
    expect(input(view.container).value).toBe('5')
  })

  test('Escape takes the edit back and sends nothing', async () => {
    const view = await draw(panel('TextField', { label: 'Points', value: '3' }, ['commit']))
    type(input(view.container), '5')
    key(input(view.container), 'Escape')

    expect(input(view.container).value).toBe('3')
    expect(view.sent).toEqual([])
  })

  test('leaving the field commits, and a new value from the plugin replaces the text', async () => {
    const view = await draw(panel('TextField', { label: 'Points', value: '3' }, ['commit']))
    type(input(view.container), '8')
    act(() => input(view.container).blur())
    expect(view.sent).toEqual([['commit', '8']])

    await view.answer()
    view.update([4, 'TextField', { label: 'Points', value: '13' }, ['commit'], []])
    expect(input(view.container).value).toBe('13')
  })

  test('an older value that arrives while the person writes again changes neither the words nor the focus', async () => {
    const view = await draw(panel('TextField', { label: 'Points', value: '3', autoFocus: true }, ['commit']))
    type(input(view.container), '8')
    act(() => input(view.container).blur())
    expect(document.activeElement).not.toBe(input(view.container))
    await view.answer()
    type(input(view.container), '85')
    const field = input(view.container)

    view.update([4, 'TextField', { label: 'Points', value: '8', autoFocus: true }, ['commit'], []])
    expect(input(view.container)).toBe(field)
    expect([field.value, document.activeElement]).toEqual(['85', field])

    act(() => field.blur())
    expect(view.sent.at(-1)).toEqual(['commit', '85'])
    expect(input(view.container).value).toBe('85')
  })

  test('a newer value waits until the person leaves the field', async () => {
    const view = await draw(panel('TextField', { label: 'Points', value: '3' }, ['commit']))
    act(() => input(view.container).focus())
    view.update([4, 'TextField', { label: 'Points', value: '13' }, ['commit'], []])
    expect(input(view.container).value).toBe('3')

    act(() => input(view.container).blur())
    expect(view.sent).toEqual([])
    expect(input(view.container).value).toBe('13')
  })

  test('a text nobody listens to cannot be changed', async () => {
    const view = await draw(panel('TextField', { label: 'Points', value: '3' }, []))

    expect(input(view.container).readOnly).toBe(true)
  })

  test('a choice shows its dot and is searched by typing', async () => {
    const view = await draw(panel('Select', { label: 'Status', value: 'todo', options, search: true }, ['change']))
    const field = input(view.container)
    expect(field.getAttribute('role')).toBe('combobox')
    expect(field.value).toBe('To Do')

    act(() => field.focus())
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(field, 'don')
      field.dispatchEvent(new Event('input', { bubbles: true }))
    })
    expect([...document.querySelectorAll('[role="option"]')].map((option) => option.textContent)).toEqual(['Done'])
    expect(field.getAttribute('aria-activedescendant')).toBe(document.querySelector('[role="option"]')?.id)
    key(field, 'Enter')

    expect(view.sent).toEqual([['change', 'done']])
  })

  test('a choice without search opens as a menu', async () => {
    const view = await draw(panel('Select', { label: 'Status', value: 'todo', options }, ['change']))

    expect(view.container.querySelector('button[aria-label="Status: To Do"]')).not.toBeNull()
  })

  test('several choices are ticked one by one', async () => {
    const view = await draw(panel('MultiSelectField', { label: 'Components', values: ['todo'], options }, ['change']))
    await click(view.container.querySelector('button[aria-haspopup="listbox"]'))
    await click([...document.querySelectorAll('[role="option"]')][1])

    expect(view.sent).toEqual([['change', ['todo', 'done']]])
  })

  test('a day is typed in the order of the language and sent as a date', async () => {
    const view = await draw(panel('DateField', { label: 'Due', value: '2026-12-24' }, ['change']))
    await act(async () => {
      input(view.container).focus()
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(input(view.container), '01/05/2027')
      input(view.container).dispatchEvent(new Event('input', { bubbles: true }))
    })
    key(input(view.container), 'Enter')

    expect(view.sent).toEqual([['change', '2027-01-05']])
  })
})
