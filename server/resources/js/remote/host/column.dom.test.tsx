import { afterEach, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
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

  const bars = () => [...(main()?.querySelectorAll('header, [data-slot="column-bar"]') ?? [])]
  const inBar = (bar: Element | undefined) => [bar?.querySelector('button')?.getAttribute('aria-label'), bar?.querySelector('h1, span.truncate')?.textContent]

  test.each([
    ['a page', {}, [], 'Harbour'],
    ['a page with its own header', {}, [[6, 'AppHeader', { title: 'Berth 4' }, [], []]], 'Berth 4'],
    ['a page whose content takes the height', { fill: true }, [], 'Harbour'],
    ['a filled page with its own header', { fill: true }, [[6, 'AppHeader', { title: 'Berth 4' }, [], []]], 'Berth 4'],
  ] satisfies [string, Record<string, boolean>, WireNode[], string][])('has one bar over what is open on a phone, with the way back and the title: %s', async (_, props, header, title) => {
    phone(true)
    await draw([...rooms(true), ...header], {}, { title: 'Harbour', ...props }, [2, ...header.map(([id]) => id), 5])

    expect(bars().map(inBar)).toEqual([['Back to Rooms', title]])
  })

  test('adds no way back beside the column', async () => {
    phone(false)
    await page(true)

    expect(button('Back to Rooms')).toBeUndefined()
    expect(bars()).toHaveLength(1)
  })
})
