import { act } from 'react'
import { afterEach, describe, expect, test } from 'vitest'
import { andre, anna, EVENTS, field, ole } from './peopleTesting.dom.tsx'
import { cleanup, click, draw } from './testing.dom.tsx'

afterEach(cleanup)

describe('a field for one person', () => {
  const one = { most: 1, value: [ole], found: { query: '', people: [anna, andre] } }

  test('offers people on the press, before anything is typed, and asks for them', async () => {
    const view = await field(one)
    expect(view.options()).toEqual([])

    await click(view.input())

    expect(view.sent).toEqual([['search', '']])
    expect(view.options().map((option) => option.textContent)).toEqual(['Anna Berganna@example.com', 'André Sommerandre@example.com'])
  })

  test('a new choice takes the place of the old one', async () => {
    const view = await field(one)
    await click(view.chips()[0])
    await click(view.options()[1])

    expect(view.changes()).toEqual([[andre]])
    expect(view.chips().map((chip) => chip.textContent)).toEqual(['André Sommer'])
    expect(view.options()).toEqual([])
  })

  test('the arrows open it and walk, enter takes, and enter alone takes nobody', async () => {
    const view = await field(one)
    await act(async () => view.input()?.focus())
    await view.key('ArrowDown')
    await view.key('Enter')
    expect(view.changes()).toEqual([])
    await view.key('ArrowDown')
    await view.key('Enter')

    expect(view.changes()).toEqual([[anna]])
  })

  test('words that are nobody leave the person who is there', async () => {
    const view = await field({ ...one, suggestedOnly: true })
    await view.write('zz')
    await act(async () => view.input()?.blur())

    expect(view.changes()).toEqual([])
    expect(view.input()?.value).toBe('')
  })

  for (const way of ['a double press', 'enter', 'f2'])
    test(`${way} on the person opens the choice and takes nobody away, and another one is told once`, async () => {
      const view = await field(one)
      const chip = view.chips()[0]
      if (way === 'a double press') await act(async () => void chip.dispatchEvent(new MouseEvent('dblclick', { bubbles: true })))
      else {
        await act(async () => chip.focus())
        await view.key(way === 'enter' ? 'Enter' : 'F2')
      }

      expect(view.changes()).toEqual([])
      expect(view.input()?.value).toBe('')
      expect(document.activeElement).toBe(view.input())
      expect(view.options()).toHaveLength(2)

      await click(view.options()[0])
      expect(view.changes()).toEqual([[anna]])
    })

  test('escape, leaving with words and a comma after nobody change nothing', async () => {
    const view = await field({ ...one, suggestedOnly: true })
    await view.write('zz,')
    expect(view.changes()).toEqual([])
    await click(view.chips()[0])
    await view.key('Escape')
    expect(view.options()).toEqual([])
    await act(async () => view.input()?.blur())
    expect(view.changes()).toEqual([])
  })

  test('leaving with an address half typed keeps the person, and an empty field takes it', async () => {
    const view = await field(one)
    await view.write('pia')
    await act(async () => view.input()?.blur())
    expect(view.changes()).toEqual([])
    expect(view.input()?.value).toBe('')

    await cleanup()
    const empty = await field({ ...one, value: [] })
    await empty.write('pia')
    await act(async () => empty.input()?.blur())
    expect(empty.changes()).toEqual([[{ id: 'pia', title: 'pia', typed: true }]])
  })

  test('the cross and backspace take the person away, a held backspace does not', async () => {
    const view = await field(one)
    await act(async () => view.input()?.focus())
    await view.key('Backspace', { repeat: true })
    expect(view.changes()).toEqual([])
    await view.key('Backspace')
    expect(view.changes()).toEqual([[]])
  })

  test('stands in a property without a label or a box of its own', async () => {
    const view = await draw([[2, 'Property', { label: 'Assignee' }, [], [3]], [3, 'PeopleField', { label: 'Assignee', most: 1, value: [anna] }, EVENTS, []]])

    expect(view.container.querySelector('label')?.className).toBe('sr-only')
  })
})
