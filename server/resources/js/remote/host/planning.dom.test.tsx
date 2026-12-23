import { afterEach, describe, expect, test } from 'vitest'
import { cleanup, click, draw } from './testing.dom.tsx'

afterEach(() => cleanup())

const options = [
  { value: 'blue', label: 'Blue' },
  { value: 'teal', label: 'Teal' },
]

describe('planning elements of a page', () => {
  test('a colour is chosen by its name', async () => {
    const { sent, container } = await draw([[2, 'ColourField', { label: 'Colour', value: 'blue', options }, ['change'], []]])
    const radio = (name: string) => container.querySelector<HTMLInputElement>(`input[aria-label="${name}"]`)

    expect(radio('Blue')?.checked).toBe(true)
    await click(radio('Teal'))

    expect(sent).toEqual([['change', 'teal']])
    expect(radio('Teal')?.checked).toBe(true)
    expect(container.querySelector('legend')?.textContent).toBe('Colour')
  })

  test('a section has its buttons in the head line', async () => {
    const actions = [{ id: 'add', label: 'Add epic' }]
    const { sent, container } = await draw([[2, 'Section', { title: 'Plan', actions }, ['action'], []]])

    await click(container.querySelector('header button'))

    expect(sent).toEqual([['action', 'add']])
  })
})
