import type { ReactNode } from 'react'
import { afterEach, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, draw } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: ({ title }: { title: string; children?: ReactNode }) => <span data-testid="tab">{title}</span> }))

afterEach(cleanup)

const links = () => [...document.querySelectorAll('a')].map((link) => [link.getAttribute('href'), link.getAttribute('target')])
const iconButton = (to: string): WireNode => [2, 'IconButton', { icon: 'phone', label: 'Call', to }, [], []]
const button = (props: object): WireNode => [2, 'Button', { ...props }, ['press'], ['Call']]

describe('a button that leads outside', () => {
  test('an icon button opens a number with the shell, a web page in a tab of its own', async () => {
    await draw([iconButton('tel:+4930')])
    expect(links()).toEqual([['tel:+4930', null]])
    cleanup()
    await draw([iconButton('https://example.org')])
    expect(links()).toEqual([['https://example.org', '_blank']])
  })

  test('a button with an address is a link, inside the plugin too', async () => {
    await draw([button({ to: 'mailto:pia@example.org' })])
    expect(links()).toEqual([['mailto:pia@example.org', null]])
    cleanup()
    await draw([button({ to: '/issues/4' })])
    expect(links()).toEqual([['/apps/notes/issues/4', null]])
  })

  test('a disabled button leads nowhere', async () => {
    await draw([button({ to: 'mailto:pia@example.org', disabled: true })])
    expect([links(), document.querySelector('button')?.disabled]).toEqual([[], true])
  })

  test('a tag and a chip with such an address are words, not links', async () => {
    await draw([[2, 'Stack', {}, [], [3, 4]], [3, 'Tag', { label: 'Write', to: 'mailto:pia@example.org' }, [], []], [4, 'StatusChip', { label: 'Open', to: 'https://example.org' }, [], []]])
    expect([document.body.textContent, links()]).toEqual(['WriteOpen', []])
  })
})
