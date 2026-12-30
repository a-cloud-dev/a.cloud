import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, test, vi } from 'vitest'
import type { GuestMessage, WireNode } from '@a-cloud/ui/protocol'
import { RemoteView } from './RemoteView.tsx'
import { sessionFor } from './sessionFor.ts'

const line = vi.hoisted(() => ({ isBroken: true }))

vi.mock('./rareParts.ts', async (original) => {
  if (line.isBroken) throw new Error('offline')
  return original()
})
vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null, usePage: () => ({ props: {} }) }))
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const PATIENCE = { timeout: 15_000 }
const picture: WireNode[] = [
  [1, 'Page', { title: 'Berths' }, [], [2, 3]],
  [2, 'Text', {}, [], ['twelve places']],
  [3, 'NameField', { label: 'Name of the harbour', initial: 'North' }, ['save', 'cancel'], []],
]

test('a part that cannot be fetched leaves the rest of the page standing and comes with one more try', async () => {
  vi.spyOn(console, 'error').mockImplementation(() => undefined)
  const plugin = { id: 'offline', name: 'Offline', icon: 'note' as const, nav: [], bundle: '/x.js', digest: 'x' }
  let say: (message: GuestMessage) => void = () => undefined
  sessionFor(plugin, (_plugin, { message }) => {
    say = message
    return { post: () => undefined, destroy: () => undefined }
  })
  const container = document.body.appendChild(document.createElement('div'))
  const root = createRoot(container)
  await act(async () => root.render(<RemoteView plugin={plugin} shown={{ view: 'Berths', data: {}, errors: {}, locale: 'en' }} />))
  const draw = (instance: number) => act(async () => say({ t: 'commit', i: instance, nodes: picture, roots: [1], ack: 0 }))

  await draw(1)
  await vi.waitFor(async () => {
    await act(async () => undefined)
    expect(container.querySelector('[role=alert]')?.textContent).toContain('This part of the page could not be shown.')
  }, PATIENCE)
  expect(container.textContent).toContain('twelve places')

  line.isBroken = false
  await act(async () => container.querySelector<HTMLButtonElement>('[role=alert] button')?.click())
  await draw(2)
  await vi.waitFor(async () => {
    await act(async () => undefined)
    expect(container.querySelector('[aria-label="Name of the harbour"]')).not.toBeNull()
  }, PATIENCE)
  expect(container.querySelector('[role=alert]')).toBeNull()
  act(() => root.unmount())
}, 20_000)
