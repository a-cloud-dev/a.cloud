import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import type { BeginOffer } from '@/types/api'
import { BeginDialog } from './BeginDialog'
import { take } from '@/remote/host/carried'

const router = vi.hoisted(() => ({ visit: vi.fn(), put: vi.fn() }))
vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), router }))
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const offer: BeginOffer = { what: 'event', name: 'Create event', icon: 'calendar', path: '/new', takes: { title: 'line' }, needs: [] }
const offered = ['planner', 'diary'].map((id) => ({ app: { id, name: id, logo: null }, offer }))
const giving = { from: { app: 'letters', name: 'Letters', address: '/apps/letters', icon: 'inbox' as const }, needsTab: () => false, file: () => Promise.reject(new Error('no file')) }

let unmount = () => {}
afterEach(() => {
  act(() => unmount())
  document.body.replaceChildren()
  take('')
})

test('with several apps the person chooses, and can keep the choice', async () => {
  router.put.mockImplementation((_url: string, _data: unknown, { onFinish }: { onFinish: () => void }) => onFinish())
  const root = createRoot(document.body.appendChild(document.createElement('div')))
  unmount = () => root.unmount()
  await act(async () => root.render(<BeginDialog offered={offered} given={{ title: 'Offer' }} giving={giving} />))
  const press = (element: Element | null | undefined) => act(async () => void (element instanceof HTMLElement && element.click()))

  expect(document.querySelector('[role="dialog"]')?.textContent).toContain('Create event')
  await press(document.querySelectorAll('[role="radio"], input[type="radio"]')[1])
  await press(document.querySelector('[role="checkbox"], input[type="checkbox"]'))
  await press([...document.querySelectorAll('button')].find(({ textContent }) => textContent === 'Open'))

  await vi.waitFor(() => expect(router.visit).toHaveBeenCalledWith('/apps/diary/new', { onHttpException: expect.any(Function) }))
  expect(router.put.mock.calls[0]?.slice(0, 2)).toEqual(['/account/begins', { what: 'event', app: 'diary' }])
})
