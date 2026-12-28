import { act } from 'react'
import { afterEach, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null }))

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

const bar = () => document.querySelector('[data-slot="page-bar"]')

const header: WireNode[] = [
  [2, 'AppHeader', { title: 'Inbox' }, [], [3, 4, 5]],
  [3, 'Text', {}, [], ['Unread']],
  [4, 'Spacer', {}, [], []],
  [5, 'IconButton', { icon: 'reply', label: 'Reply' }, ['press'], []],
]

test('buttons stand in the one bar, and the title with the rest in the content', async () => {
  await draw(header, {}, {})
  const drawn = document.querySelector('[data-slot="page-head"]')

  expect(bar()?.querySelector('[aria-label="Reply"] svg')).toBeInstanceOf(SVGElement)
  expect(drawn?.querySelector('h1')?.textContent).toBe('Inbox')
  expect(drawn?.textContent).toContain('Unread')
  expect(drawn?.querySelector('button')).toBeNull()
})

test('the title of a filled page stands in the bar, and what is no button above the content', async () => {
  await draw(header, {}, { fill: true })

  expect(bar()?.querySelector('[data-slot="bar-title"]')?.textContent).toBe('Inbox')
  expect(document.querySelector('[data-slot="page-head"]')?.textContent).toBe('Unread')
  expect([...document.querySelectorAll('h1')].map((one) => [one.textContent, one.className])).toEqual([['Inbox', 'sr-only']])
})

test('a page whose content brings its own title draws it once', async () => {
  await draw([[2, 'AppHeader', { title: 'Berth 4' }, [], [3]], [3, 'Crumbs', { label: 'Above', items: [{ label: 'Harbour' }] }, [], []], [4, 'TitleField', { label: 'Name', value: 'Berth 4', readOnly: true }, [], []]], {}, { heading: 'content' }, [2, 4])

  expect([...document.querySelectorAll('h1')].map((one) => one.textContent)).toEqual(['Berth 4'])
  expect(document.querySelector('[data-slot="page-head"]')?.textContent).toContain('Harbour')
})

const month: WireNode[] = [
  [2, 'AppHeader', { title: 'Calendar' }, [], [3, 4, 5, 6]],
  [3, 'Button', {}, ['press'], ['Today']],
  [4, 'Text', {}, [], ['December']],
  [5, 'Spacer', {}, [], []],
  [6, 'Button', { variant: 'filled' }, ['press'], ['Meet now']],
]

test.each([
  ['a wide screen', false, 'December', ['Today', 'Meet now']],
  ['a phone', true, 'December', ['Meet now', 'More']],
])('buttons before a Spacer stand first in the bar of a filled page on %s', async (_, matches, row, buttons) => {
  vi.stubGlobal('matchMedia', () => ({ matches, addEventListener: () => undefined, removeEventListener: () => undefined }))
  await draw(month, {}, { fill: true })

  expect(document.querySelector('[data-slot="page-head"]')?.textContent).toBe(row)
  expect(head()).toEqual(buttons)
})

test('buttons before a Spacer come before the title of a filled page, and stay with the title of any other', async () => {
  const { sent } = await draw(month, {}, { fill: true })
  const today = [...(bar()?.querySelectorAll('button') ?? [])][0]
  const title = bar()?.querySelector('[data-slot="bar-title"]')
  expect(today && title && today.compareDocumentPosition(title) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  await click(today)
  expect(sent).toEqual([['press', null]])
  cleanup()

  await draw(month, {}, {})
  expect(document.querySelector('[data-slot="page-head"] button')?.textContent).toBe('Today')
  expect(head()).toEqual(['Meet now'])
})

test.each([
  ['a wide screen', false],
  ['a phone', true],
])('a Spacer between buttons takes no room beside the content of a filled page on %s', async (_, matches) => {
  vi.stubGlobal('matchMedia', () => ({ matches, addEventListener: () => undefined, removeEventListener: () => undefined }))
  await draw([[2, 'AppHeader', { title: 'Calendar' }, [], [3, 5, 6]], ...month.filter(([id]) => id === 3 || id > 4)], {}, { fill: true })

  expect(head()).toContain('Meet now')
  expect(document.querySelector('[data-slot="page-head"]')).toBeNull()
  expect(document.querySelectorAll('[data-slot="spacer"]')).toHaveLength(0)
})

const heading: WireNode[] = [
  [2, 'AppHeader', { title: 'June' }, [], [3, 4, 5, 6, 7]],
  [3, 'Spacer', {}, [], []],
  [4, 'Button', { variant: 'filled' }, ['press'], ['New event']],
  [5, 'Button', {}, ['press'], ['Meet now']],
  [6, 'Menu', { label: 'Calendar', items: [{ id: 'print', label: 'Print' }] }, ['choose'], []],
  [7, 'IconButton', { icon: 'arrow-right', label: 'Next month' }, ['press'], []],
]

const fitting = (buttons: number) => {
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(buttons * 100)
  vi.spyOn(HTMLElement.prototype, 'scrollWidth', 'get').mockImplementation(function (this: HTMLElement) {
    return this.querySelectorAll('button').length * 100
  })
}

const head = () => [...(bar()?.querySelectorAll('button') ?? [])].map((one) => one.getAttribute('aria-label') ?? one.textContent)
const entries = () => [...document.querySelectorAll('[role="menuitem"]')].map((one) => one.textContent)
const openMore = () => act(async () => void document.querySelector('[aria-label="More"]')?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 })))

test('everything stands in the bar where it fits', async () => {
  fitting(4)
  await draw(heading, {}, {})

  expect(head()).toEqual(['New event', 'Meet now', 'Calendar', 'Next month'])
})

test('what does not fit goes into a menu by itself, and the main button stays', async () => {
  fitting(2)
  const { sent } = await draw(heading, {}, {})

  expect(head()).toEqual(['New event', 'More'])
  await openMore()
  expect(entries()).toEqual(['Meet now', 'Calendar', 'Next month'])
  await click([...document.querySelectorAll('[role="menuitem"]')][2])
  expect(sent).toEqual([['press', null]])
  await openMore()
  await click([...document.querySelectorAll('[role="menuitem"]')][1])
  await click([...document.querySelectorAll('[role="menuitem"]')].find((one) => one.textContent === 'Print'))
  expect(sent.at(-1)).toEqual(['choose', 'print'])
})

const crowded: WireNode[] = [
  [2, 'AppHeader', { title: 'Letter' }, [], [3, 4, 5, 6]],
  [3, 'Spacer', {}, [], []],
  [4, 'IconButton', { icon: 'star', label: 'Star', pressed: true }, ['press'], []],
  [
    5,
    'Menu',
    {
      label: 'More of this letter',
      icon: 'more',
      items: [
        { id: 'delete', label: 'Delete', danger: true },
        { id: 'move', label: 'Move', items: [{ id: 'work', label: 'Work' }] },
        { id: 'print', label: 'Print', keys: 'p', separator: true },
      ],
    },
    ['choose'],
    [],
  ],
  [6, 'IconButton', { icon: 'reply', label: 'Reply' }, ['press'], []],
]
const rows = () => [...document.querySelectorAll<HTMLElement>('[role^="menuitem"], [role="separator"]')]
const row = (name: string) => rows().find((one) => one.textContent?.startsWith(name))

test('on a phone everything of the app is in the one menu: its own menu without a step between, what is dangerous last', async () => {
  vi.stubGlobal('matchMedia', () => ({ matches: true, addEventListener: () => undefined, removeEventListener: () => undefined }))
  const { sent } = await draw(crowded, {}, {})
  await openMore()

  expect(rows().map((one) => one.textContent)).toEqual(['Star', '', 'Move', '', 'PrintP', 'Reply', '', 'Delete'])
  expect(row('Star')?.getAttribute('aria-checked')).toBe('true')
  await click(row('Delete'))
  expect(sent).toEqual([['choose', 'delete']])
})

test.each([
  ['a wide screen', false],
  ['a phone', true],
])('an entry with entries of its own opens them on %s', async (_, matches) => {
  vi.stubGlobal('matchMedia', () => ({ matches, addEventListener: () => undefined, removeEventListener: () => undefined }))
  const { sent } = await draw(crowded, {}, {})
  if (matches) await openMore()
  else await act(async () => void document.querySelector('[aria-label="More of this letter"]')?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 })))
  await click(row('Move'))
  await click(row('Work'))

  expect(sent).toEqual([['choose', 'work']])
})
