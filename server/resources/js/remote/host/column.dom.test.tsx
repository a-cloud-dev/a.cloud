import { act } from 'react'
import { afterEach, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { watchBack } from '@/ui/hooks/useBackCloses'
import { cleanup, click, draw } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null }))

afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
})

const phone = (matches: boolean) => vi.stubGlobal('matchMedia', () => ({ matches, addEventListener: () => undefined, removeEventListener: () => undefined }))

const rooms = (open: boolean): WireNode[] => [
  [2, 'ListColumn', { label: 'Rooms', open, actions: [{ id: 'new', label: 'New room' }] }, ['back', 'action'], [3]],
  [3, 'List', {}, [], [4]],
  [4, 'ListItem', { title: 'Harbour', strong: true }, ['press'], []],
  [5, 'Text', {}, [], ['The messages of the room']],
]

const page = (open: boolean) => draw(rooms(open), {}, { title: 'Chat' }, [2, 5])

const column = () => document.querySelector('[data-testid="list-column"]')
const main = () => document.querySelector('[data-slot="column-main"]')
const button = (name: string) => [...document.querySelectorAll('button')].find((one) => one.textContent === name || one.getAttribute('aria-label') === name)

describe('a column for the list of an app', () => {
  test('stands beside the content, with its name and buttons, and its rows are pressed', async () => {
    phone(false)
    const { sent } = await page(false)

    expect([column()?.getAttribute('aria-label'), column()?.classList.contains('hidden'), main()?.classList.contains('hidden')]).toEqual(['Rooms', false, false])
    expect(column()?.textContent).toContain('Harbour')
    expect(main()?.textContent).toContain('The messages of the room')
    await click(button('New room'))
    expect(sent).toEqual([['action', 'new']])
  })

  test('has no title line of its own when a surface fills it, only a name for a screen reader', async () => {
    phone(false)
    await draw([[2, 'ListColumn', { label: 'Rooms' }, [], [3]], [3, 'Surface', { name: 'list', label: 'Rooms', height: 'fill' }, [], []], [5, 'Text', {}, [], ['x']]], {}, { title: 'Chat' }, [2, 5])
    expect(column()?.querySelector('header')).toBeNull()
    expect(column()?.querySelector('h2')?.className).toBe('sr-only')
  })

  test('is all a phone shows until something is open', async () => {
    phone(true)
    await page(false)

    expect([column()?.classList.contains('hidden'), main()?.classList.contains('hidden')]).toEqual([false, true])
  })

  test('gives way on a phone to what is open, which leads back', async () => {
    phone(true)
    const { sent } = await page(true)

    expect([column()?.classList.contains('hidden'), main()?.classList.contains('hidden')]).toEqual([true, false])
    await click(button('Back to Rooms'))
    expect(sent).toEqual([['back', null]])
  })

  const bar = () => document.querySelector('[data-slot="page-bar"]')
  const headings = () => [...(main()?.querySelectorAll('h1') ?? [])].map((one) => one.textContent)

  test.each([
    ['a page', {}, [], 'Harbour'],
    ['a page with its own header', {}, [[6, 'AppHeader', { title: 'Berth 4' }, [], []]], 'Berth 4'],
    ['a page whose content takes the height', { fill: true }, [], 'Harbour'],
    ['a filled page with its own header', { fill: true }, [[6, 'AppHeader', { title: 'Berth 4' }, [], []]], 'Berth 4'],
  ] satisfies [string, Record<string, boolean>, WireNode[], string][])('has the way back in the one bar of a phone, and the title once in the content: %s', async (_, props, header, title) => {
    phone(true)
    await draw([...rooms(true), ...header], {}, { title: 'Harbour', ...props }, [2, ...header.map(([id]) => id), 5])

    expect(bar()?.querySelector('button')?.getAttribute('aria-label')).toBe('Back to Rooms')
    expect(headings()).toEqual([title])
    expect(main()?.querySelector('.border-b')).toBeNull()
  })

  const steps = vi.spyOn(history, 'pushState')
  const opened = async (address: string) => {
    phone(true)
    history.replaceState({}, '', '/apps/notes')
    const { sent, update } = await page(false)
    history.replaceState({}, '', address)
    steps.mockClear()
    update(...rooms(true))
    return sent
  }

  test('back closes what was opened without a new address', async () => {
    watchBack()
    const sent = await opened('/apps/notes')

    expect(steps).toHaveBeenCalledTimes(1)
    act(() => void window.dispatchEvent(new PopStateEvent('popstate', { state: null })))
    expect(sent).toEqual([['back', null]])
  })

  test('back is left to the browser when what is open has an address of its own', async () => {
    await opened('/apps/notes/rooms/4')

    expect(steps).not.toHaveBeenCalled()
  })

  test('back leads out of an app that was opened at one of its things', async () => {
    phone(true)
    steps.mockClear()
    await page(true)

    expect(button('Back to Rooms')).toBeDefined()
    expect(steps).not.toHaveBeenCalled()
  })

  test('adds no way back beside the column', async () => {
    phone(false)
    await page(true)

    expect(button('Back to Rooms')).toBeUndefined()
  })

  const talk = (props: Record<string, string>): WireNode[] => [
    [2, 'AppHeader', { title: 'Mira', ...props }, ['back'], []],
    [3, 'Text', {}, [], ['The messages of Mira']],
  ]

  test.each([
    ['with the name of its list', { back: 'Chats' }, 'Back to Chats'],
    ['without a name', {}, 'Back'],
  ])('a page that draws its own list leads back from its header %s', async (_, props, label) => {
    phone(true)
    const { sent } = await draw(talk(props), {}, { title: 'Chat', fill: true }, [2, 3])

    const first = bar()?.querySelector('button')
    expect(first?.getAttribute('aria-label')).toBe(label)
    expect(bar()?.textContent).toContain('Mira')
    await click(first)
    expect(sent).toEqual([['back', null]])
  })

  test('the header of such a page has no way back on a wide screen', async () => {
    phone(false)
    await draw(talk({ back: 'Chats' }), {}, { title: 'Chat', fill: true }, [2, 3])

    expect(button('Back to Chats')).toBeUndefined()
  })

  const grouped: WireNode[] = [
    [2, 'ListColumn', { label: 'Rooms' }, [], [3]],
    [3, 'Section', { title: 'Favourites' }, [], [4]],
    [4, 'List', {}, [], [5]],
    [5, 'ListItem', { title: 'Harbour' }, ['press'], []],
  ]
  const fold = () => document.querySelector<HTMLButtonElement>('[data-slot="section"] button[aria-expanded]')

  test('folds a group of the column, and finds it folded again', async () => {
    phone(false)
    await draw(grouped, {}, { title: 'Chat' }, [2])

    await click(fold())
    expect([fold()?.getAttribute('aria-expanded'), column()?.textContent?.includes('Harbour')]).toEqual(['false', false])
    cleanup()
    await draw(grouped, {}, { title: 'Chat' }, [2])

    expect([fold()?.getAttribute('aria-expanded'), column()?.textContent?.includes('Harbour')]).toEqual(['false', false])
    await click(fold())
    expect(column()?.textContent).toContain('Harbour')
    localStorage.clear()
  })

  test('leaves a section of the page as it was', async () => {
    phone(false)
    await draw([[2, 'Section', { title: 'Favourites' }, [], []]], {}, { title: 'Chat' }, [2])

    expect(fold()).toBeNull()
  })
})
