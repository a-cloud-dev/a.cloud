import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, test, vi } from 'vitest'
import type { GuestMessage, WireNode } from '@a-cloud/ui/protocol'
import { RemoteView } from './RemoteView.tsx'
import { sessionFor } from './sessionFor.ts'

const arrival = vi.hoisted(() => {
  let arrive: () => void = () => undefined
  const arrived = new Promise<void>((resolve) => (arrive = resolve))
  return { arrived, arrive: () => arrive() }
})

vi.mock('./rareParts.ts', async (original) => {
  await arrival.arrived
  return original()
})
vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null, usePage: () => ({ props: {} }) }))
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const PATIENCE = { timeout: 15_000 }
const page = (text: string, ...more: WireNode[]): WireNode[] => [[1, 'Page', { title: 'Berths' }, [], [2, ...more.map(([id]) => id)]], [2, 'Text', {}, [], [text]], ...more]
const picker: WireNode = [3, 'NameField', { label: 'Name of the harbour', initial: 'North' }, ['save', 'cancel'], []]

test('a picture with a part that is on its way stands whole when it is there, and the pictures after it keep their order', async () => {
  let say: (message: GuestMessage) => void = () => undefined
  const plugin = { id: 'late', name: 'Late', icon: 'note' as const, nav: [], bundle: '/x.js', digest: 'x' }
  const session = sessionFor(plugin, (_plugin, { message }) => {
    say = message
    return { post: () => undefined, destroy: () => undefined }
  })
  const container = document.body.appendChild(document.createElement('div'))
  const root = createRoot(container)
  await act(async () => root.render(<RemoteView plugin={plugin} shown={{ view: 'Berths', data: {}, errors: {}, locale: 'en' }} />))
  const told = (nodes: WireNode[], ack: number) => act(async () => say({ t: 'commit', i: 1, nodes, roots: [1], ack }))

  await told(page('first'), 0)
  expect(container.textContent).toContain('first')

  await told(page('second', picker), 1)
  await told([[2, 'Text', {}, [], ['third']]], 2)
  expect([container.textContent?.includes('first'), session.state().ack]).toEqual([true, 0])

  const seen: string[] = []
  const stop = session.subscribe(() => seen.push(String(session.node(2)?.children)))
  arrival.arrive()
  await vi.waitFor(async () => {
    await act(async () => undefined)
    expect(session.state().ack).toBe(2)
  }, PATIENCE)
  stop()

  expect(seen).toEqual(['second', 'third'])
  expect(container.textContent).toContain('third')
  expect(container.querySelector('[aria-label="Name of the harbour"]')).not.toBeNull()
  act(() => root.unmount())
}, 20_000)
