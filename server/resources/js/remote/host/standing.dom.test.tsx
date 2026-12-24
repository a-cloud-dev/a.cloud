import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, test, vi } from 'vitest'
import type { GuestMessage, WireNode } from '@a-cloud/ui/protocol'
import { NAV_SLOT, slotTarget } from '@/ui/hooks/slot'
import { PluginNavigation } from './navigation.tsx'
import { RemoteView } from './RemoteView.tsx'
import { sessionFor } from './session.ts'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null, usePage: () => ({ props: {}, url: '/apps/notes' }) }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const plugin = { id: 'notes', name: 'Notes', icon: 'note' as const, nav: [], bundle: '/x.js', digest: 'x' }

const page = (from: number, title: string): WireNode[] => [
  [from, 'Page', { title }, [], [from + 1, from + 3]],
  [from + 1, 'NavSection', {}, [], [from + 2]],
  [from + 2, 'NavItem', { label: `Beside ${title}`, to: '/two' }, [], []],
  [from + 3, 'Text', {}, [], [`Text of ${title}`]],
]

test('the navigation of an app keeps its elements from page to page, the page itself does not', async () => {
  let say: (message: GuestMessage) => void = () => undefined
  sessionFor(plugin, async () => ({ message }) => {
    say = message
    return { post: () => undefined, destroy: () => undefined }
  })
  const nav = document.createElement('nav')
  slotTarget(NAV_SLOT)(nav)
  const container = document.createElement('div')
  const root = createRoot(container)
  const visit = (view: string) => act(async () => root.render(
    <>
      <RemoteView key={view} plugin={plugin} shown={{ view, data: {}, errors: {}, locale: 'en' }} />
      <PluginNavigation plugin={plugin} />
    </>,
  ))

  await visit('One')
  await act(async () => {
    say({ t: 'ready' })
    say({ t: 'commit', i: 1, nodes: page(1, 'One'), roots: [1], ack: 0 })
  })
  expect(container.textContent).toContain('Text of One')

  const item = nav.querySelector('a')
  await visit('Two')
  expect(nav.textContent).toBe('Beside One')
  expect(container.textContent).toBe('')

  await act(async () => say({ t: 'commit', i: 2, nodes: page(11, 'Two'), roots: [11], ack: 0 }))
  expect(nav.textContent).toBe('Beside Two')
  expect(nav.querySelector('a')).toBe(item)
  expect(container.textContent).toContain('Text of Two')
  act(() => root.unmount())
})
