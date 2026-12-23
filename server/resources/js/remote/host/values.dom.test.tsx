import { afterEach, beforeAll, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, click, draw } from './testing.dom.tsx'

afterEach(cleanup)

beforeAll(() => {
  for (const name of ['offsetWidth', 'offsetHeight', 'clientWidth', 'clientHeight']) Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get: () => 800 })
})

const item = (props: object): WireNode => [2, 'ListItem', { title: 'Pia Nord', ...props }, [], []]
const property = (props: object): WireNode[] => [
  [2, 'Property', { label: 'Mail', ...props }, [], [3]],
  [3, 'Empty', { title: 'pia@example.org' }, [], []],
]
const links = (container: HTMLElement) => [...container.querySelectorAll('a')].map((link) => [link.getAttribute('href'), link.getAttribute('target'), link.getAttribute('rel')])

describe('a link that leaves the cloud', () => {
  test.each([
    ['mailto:pia@example.org', null],
    ['tel:+49301234', null],
    ['https://example.org/pia', '_blank'],
  ])('opens %s through the shell', async (to, target) => {
    const view = await draw([item({ to })])

    expect(links(view.container)).toEqual([[to, target, 'noopener noreferrer']])
  })

  test.each(['javascript:alert(1)', 'http://example.org', 'data:text/html,x', 'https:/example.org', 'file:///etc/hosts'])('is none for %s', async (to) => {
    const view = await draw([item({ to })])

    expect(view.container.querySelector('a')).toBeNull()
  })

  test('is drawn on a property and on a cell of a table', async () => {
    const value = await draw(property({ to: 'mailto:pia@example.org' }))
    expect(links(value.container)).toEqual([['mailto:pia@example.org', null, 'noopener noreferrer']])
    cleanup()

    const table = await draw([[2, 'Table', { label: 'People', columns: [{ key: 'name', title: 'Name' }, { key: 'phone', title: 'Phone' }], rows: [{ id: 'a', cells: ['Pia', { kind: 'text', text: '+49 30 1234', to: 'tel:+49301234' }] }] }, [], []]])
    expect(links(table.container)).toEqual([['tel:+49301234', null, 'noopener noreferrer']])
  })
})

describe('a value that is copied', () => {
  test.each([
    ['a property', property({ copy: 'pia@example.org' })],
    ['a row of a list', [item({ copy: 'pia@example.org' })]],
  ])('on %s is put on the clipboard as it is', async (_, wires) => {
    const written = vi.spyOn(navigator.clipboard, 'writeText').mockResolvedValue()
    const view = await draw(wires)

    await click(view.container.querySelector('button[aria-label="Copy pia@example.org"]'))

    expect(written).toHaveBeenCalledWith('pia@example.org')
    written.mockRestore()
  })
})

describe('a face', () => {
  test.each([
    [undefined, '20px'],
    ['medium', '32px'],
    ['large', '64px'],
  ])('of size %s shows the picture the page named', async (size, width) => {
    const view = await draw([[2, 'Avatar', { name: 'Pia Nord', file: 'photo', size }, [], []]], { photo: '/apps/notes/files/photo' })
    const face = view.container.querySelector<HTMLElement>('[data-slot="avatar"]')

    expect(face?.querySelector('img')?.getAttribute('src')).toBe('/apps/notes/files/photo')
    expect(face?.style.width).toBe(width)
  })
})
