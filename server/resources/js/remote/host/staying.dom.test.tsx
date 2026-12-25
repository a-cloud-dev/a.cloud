import { act, type AnchorHTMLAttributes } from 'react'
import { afterEach, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { NAV_SLOT, setNavCloser, slotTarget } from '@/ui/hooks/slot'
import { useAppBar } from '@/ui/hooks/appBar'
import { createRoot } from 'react-dom/client'
import { cleanup, click, draw } from './testing.dom.tsx'

const visited = vi.hoisted(() => vi.fn())

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  Head: () => null,
  Link: ({ onClick, ...rest }: AnchorHTMLAttributes<HTMLAnchorElement>) => (
    <a
      {...rest}
      onClick={(event) => {
        onClick?.(event)
        if (!event.defaultPrevented) visited(rest.href)
        event.preventDefault()
      }}
    />
  ),
}))

let leave = () => {}

afterEach(() => {
  leave()
  leave = () => {}
  cleanup()
  setNavCloser(null)
  visited.mockClear()
})

function sideBar() {
  const target = document.createElement('div')
  document.body.append(target)
  slotTarget(NAV_SLOT)(target)
  leave = () => {
    slotTarget(NAV_SLOT)(null)
    target.remove()
  }
  return target
}

const entry = (props: object, events: string[] = []): WireNode[] => [
  [2, 'NavSection', {}, [], [3]],
  [3, 'NavItem', { label: 'Tides', ...props }, events, []],
]

test('an entry closes the drawer, also when its page is the open one', async () => {
  const closed = vi.fn()
  setNavCloser(closed)
  const side = sideBar()
  await draw(entry({ to: '/tides', active: true }))

  await click(side.querySelector('a'))

  expect(closed).toHaveBeenCalledOnce()
  expect(visited).toHaveBeenCalledWith('/apps/notes/tides')
})

test('an entry that acts is a button, says whether it is on, and visits nothing', async () => {
  const side = sideBar()
  const { sent } = await draw(entry({ pressed: true }, ['press']))
  const button = side.querySelector('button')

  expect([button?.textContent, button?.getAttribute('aria-pressed')]).toEqual(['Tides', 'true'])
  await click(button)
  expect(sent).toEqual([['press', null]])
  expect(visited).not.toHaveBeenCalled()
})

test('an entry with both acts on a press and leaves a new tab to the browser', async () => {
  const side = sideBar()
  const { sent } = await draw(entry({ to: '/tides' }, ['press']))
  const link = side.querySelector('a')

  await click(link)
  expect([sent, visited.mock.calls]).toEqual([[['press', null]], []])

  await act(async () => void link?.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, metaKey: true })))
  expect(sent).toHaveLength(1)
})

test('an entry that leads outside is a plain link and closes the drawer', async () => {
  const closed = vi.fn()
  setNavCloser(closed)
  const side = sideBar()
  await draw([[2, 'NavSection', {}, [], [3, 4]], [3, 'NavItem', { label: 'Tides', to: 'https://example.org/tides' }, [], []], [4, 'NavItem', { label: 'Pia', to: 'mailto:pia@example.org' }, [], []]])
  const links = [...side.querySelectorAll('a')].slice(0, 2)

  expect(links.map((link) => [link.getAttribute('href'), link.target, link.rel])).toEqual([
    ['https://example.org/tides', '_blank', 'noopener noreferrer'],
    ['mailto:pia@example.org', '', 'noopener noreferrer'],
  ])
  await click(links[0] ?? null)

  expect(closed).toHaveBeenCalledOnce()
  expect(visited).not.toHaveBeenCalled()
})

test('the gear asks a page that wants to answer itself', async () => {
  let settings: (() => void) | null = null
  function Gear() {
    settings = useAppBar().settings
    return null
  }
  const root = createRoot(document.createElement('div'))
  await act(async () => root.render(<Gear />))
  const { sent } = await draw([[2, 'Text', {}, [], ['Tides']]], {}, { settings: '/settings' }, [2], ['settings'])

  await act(async () => settings?.())

  expect(sent).toEqual([['settings', null]])
  act(() => root.unmount())
})
