import { act } from 'react'
import { afterEach, describe, expect, test } from 'vitest'
import { later } from '@/ui/timers'
import { cleanup, click, draw, typeIn } from './testing.dom.tsx'

Object.assign(globalThis, { ResizeObserver: class { observe() {} unobserve() {} disconnect() {} } })

afterEach(cleanup)

const anna = { id: 'c-1', title: 'Anna Berg', description: 'anna@example.com' }
const andre = { id: 'c-2', title: 'André Sommer', description: 'andre@example.com' }
const ole = { id: 'c-3', title: 'Ole', description: 'ole@example.com' }
const EVENTS = ['change', 'search']

const field = async (props: object = {}) => {
  const view = await draw([[2, 'PeopleField', { label: 'Guests', value: [], ...props }, EVENTS, []]])
  const input = () => view.container.querySelector<HTMLInputElement>('input[role="combobox"]')
  const key = async (name: string, more: KeyboardEventInit = {}) => {
    const event = new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true, ...more })
    await act(async () => void document.activeElement?.dispatchEvent(event))
    return event
  }
  const write = (text: string) => typeIn(input(), text)
  const changes = () => view.sent.filter(([name]) => name === 'change').map(([, detail]) => detail)
  const chips = () => [...view.container.querySelectorAll<HTMLElement>('[data-chip]')]
  const options = () => [...document.querySelectorAll('[role="option"]')]
  return { ...view, input, key, write, changes, chips, options }
}

const suggested = { found: { query: 'an', people: [anna, andre] } }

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

test('a field for several offers nobody before something is typed', async () => {
  const view = await field({ found: { query: '', people: [anna] } })
  await click(view.input())

  expect(view.sent).toEqual([])
  expect(view.options()).toEqual([])
})

describe('a field for people', () => {
  test('what is typed is searched for after a moment', async () => {
    const view = await field()
    await view.write('a')
    await view.write('an')
    expect(view.sent).toEqual([])
    await act(() => new Promise<void>((resolve) => later(resolve, 260)))
    expect(view.sent).toEqual([['search', 'an']])
  })

  test('the suggestions are a list of the combobox, walked with the arrows and taken with enter', async () => {
    const view = await field(suggested)
    await view.write('an')
    expect(view.input()?.getAttribute('aria-expanded')).toBe('true')
    expect(document.getElementById(view.input()?.getAttribute('aria-controls') ?? '')?.getAttribute('role')).toBe('listbox')
    await view.key('ArrowDown')
    expect(document.getElementById(view.input()?.getAttribute('aria-activedescendant') ?? '')?.textContent).toContain('André')
    await view.key('Enter')

    expect(view.changes()).toEqual([[andre]])
    expect(view.input()?.value).toBe('')
    expect(view.chips().map((chip) => chip.textContent)).toEqual(['André Sommer'])
  })

  test('tab takes the first suggestion and stays, and moves on from an empty field', async () => {
    const view = await field(suggested)
    await view.write('an')
    expect((await view.key('Tab')).defaultPrevented).toBe(true)
    expect(view.changes()).toEqual([[anna]])
    expect((await view.key('Tab')).defaultPrevented).toBe(false)
  })

  test('a press on a suggestion takes it', async () => {
    const view = await field(suggested)
    await view.write('an')
    await click(view.options()[1])
    expect(view.changes()).toEqual([[andre]])
  })

  test('enter takes the first one that still fits while the answer is one letter behind', async () => {
    const view = await field(suggested)
    await view.write('and')
    expect(view.options().map((option) => option.textContent)).toEqual([expect.stringContaining('André')])
    await view.key('Enter')
    expect(view.changes()).toEqual([[andre]])
    await view.write('anx')
    await view.key('Enter')
    expect(view.changes().at(-1)).toContainEqual({ id: 'anx', title: 'anx', typed: true })
  })

  test('a whole address typed by hand wins over a longer one, unless the arrows went there', async () => {
    const longer = { id: 'c-9', title: 'Info', description: 'info@a.dev' }
    const view = await field({ found: { query: 'info@a.de', people: [longer] } })
    await view.write('info@a.de')
    expect(view.input()?.hasAttribute('aria-activedescendant')).toBe(false)
    await view.key('Enter')
    expect(view.changes().at(-1)).toEqual([{ id: 'info@a.de', title: 'info@a.de', typed: true }])
  })

  test('an address of a server at home counts as whole for tab, and enter takes the suggestion', async () => {
    const longer = { id: 'c-9', title: 'Lea', description: 'lea@cloud.example' }
    const view = await field({ found: { query: 'lea@cloud', people: [longer] } })
    await view.write('lea@cloud')
    await view.key('Tab')
    expect(view.changes().at(-1)).toEqual([{ id: 'lea@cloud', title: 'lea@cloud', typed: true }])
    await view.write('lea@cloud')
    await view.key('Enter')
    expect(view.changes().at(-1)).toContainEqual(longer)
  })

  test('the arrows reach the longer address, and enter takes it then', async () => {
    const longer = { id: 'c-9', title: 'Info', description: 'info@a.dev' }
    const view = await field({ found: { query: 'info@a.de', people: [longer] } })
    await view.write('info@a.de')
    await view.key('ArrowDown')
    await view.key('Enter')
    expect(view.changes()).toEqual([[longer]])
  })

  test('escape closes the suggestions and goes no further, an arrow brings them back', async () => {
    const view = await field(suggested)
    await view.write('an')
    expect((await view.key('Escape')).defaultPrevented).toBe(true)
    expect(view.options()).toEqual([])
    await view.key('ArrowDown')
    expect(view.options()).toHaveLength(2)
    expect((await view.key('Escape')).defaultPrevented).toBe(true)
    expect((await view.key('Escape')).defaultPrevented).toBe(false)
  })

  test('a comma takes what was typed, or the suggestion that is exactly it', async () => {
    const view = await field({ found: { query: 'ann@example.com', people: [anna] } })
    await view.write('ann@example.com,')
    expect(view.changes()).toEqual([[{ id: 'ann@example.com', title: 'ann@example.com', typed: true }]])
    await view.write('anna@example.com;')
    expect(view.changes().at(-1)).toEqual([expect.anything(), { id: 'anna@example.com', title: 'anna@example.com', typed: true }])
  })

  test('enter takes what was typed when nothing is suggested, and so does leaving the field', async () => {
    const view = await field()
    await view.write('pia')
    await view.key('Enter')
    await view.write('ole')
    await act(async () => view.input()?.blur())
    expect(view.changes().at(-1)).toEqual([{ id: 'pia', title: 'pia', typed: true }, { id: 'ole', title: 'ole', typed: true }])
  })

  test('the command key with enter takes what was typed and is left to the page', async () => {
    const view = await field()
    await view.write('pia')
    const event = await view.key('Enter', { ctrlKey: true })
    expect(view.changes()).toEqual([[{ id: 'pia', title: 'pia', typed: true }]])
    expect(event.defaultPrevented).toBe(false)
  })

  test('several pasted addresses become one entry each', async () => {
    const view = await field()
    await act(async () => view.input()?.focus())
    const paste = new Event('paste', { bubbles: true, cancelable: true })
    Object.defineProperty(paste, 'clipboardData', { value: { getData: () => '"Berg, Anna" <anna@example.com>\r\nole@example.com' } })
    await act(async () => void view.input()?.dispatchEvent(paste))
    expect(view.chips().map((chip) => chip.textContent)).toEqual(['"Berg, Anna" <anna@example.com>', 'ole@example.com'])
    expect(paste.defaultPrevented).toBe(true)
  })

  test('an entry that is not valid stays and says so', async () => {
    const view = await field({ suggestedOnly: true })
    await view.write('nobody,')
    expect(view.chips()[0].getAttribute('aria-label')).toBe('nobody, not valid')
    expect(view.input()?.getAttribute('aria-invalid')).toBe('true')
  })

  test('backspace in the empty field takes back the last one', async () => {
    const view = await field({ value: [anna, ole] })
    await act(async () => view.input()?.focus())
    await view.key('Backspace')
    expect(view.changes()).toEqual([[anna]])
  })

  test('the entries are reached with the arrows, removed with delete and edited with enter', async () => {
    const view = await field({ value: [anna, andre, ole] })
    await act(async () => view.input()?.focus())
    await view.key('ArrowLeft')
    expect(document.activeElement).toBe(view.chips()[2])
    await view.key('ArrowLeft')
    await view.key('Delete')
    expect(view.changes().at(-1)).toEqual([anna, ole])
    expect(document.activeElement).toBe(view.chips()[1])
    await view.key('ArrowLeft')
    await view.key('Enter')
    expect(view.changes().at(-1)).toEqual([ole])
    expect(view.input()?.value).toBe('anna@example.com')
    expect(document.activeElement).toBe(view.input())
  })

  test('every entry has a button that removes it', async () => {
    const view = await field({ value: [anna] })
    await click(view.container.querySelector('[aria-label="Remove Anna Berg"]'))
    expect(view.changes()).toEqual([[]])
  })

  test('a field that is off takes nothing away', async () => {
    const view = await field({ value: [anna], disabled: true })
    expect(view.input()?.disabled).toBe(true)
    expect(view.container.querySelector('[aria-label="Remove Anna Berg"]')).toBeNull()
  })

  test('escape with suggestions open keeps the dialog around the field', async () => {
    const view = await draw([
      [2, 'Dialog', { title: 'New event', open: true }, ['close'], [3]],
      [3, 'PeopleField', { label: 'Guests', value: [], found: { query: 'an', people: [anna] } }, EVENTS, []],
    ])
    const input = document.querySelector<HTMLInputElement>('input[role="combobox"]')
    await typeIn(input, 'an')
    await act(async () => void input?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })))

    expect(document.querySelector('[role="listbox"]')).toBeNull()
    expect(view.sent.map(([name]) => name)).not.toContain('close')
  })
})
