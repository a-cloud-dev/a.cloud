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
})
