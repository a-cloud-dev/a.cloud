import { act, type ComponentProps } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { router } from '@inertiajs/react'
import type { PluginRef } from '@/remote/host/session'
import View from './View'

const poll = vi.hoisted(() => vi.fn())
const installed = vi.hoisted(() => {
  const apps: { id: string; name: string }[] = []
  return { apps, isAdmin: false }
})

vi.mock('@/remote/host/RemoteView', () => ({ RemoteView: () => null }))
vi.mock('@inertiajs/react', async (original) => ({ ...(await original()), usePoll: poll, Head: () => null, usePage: () => ({ props: { installedApps: installed.apps, me: { isAdmin: installed.isAdmin } } }) }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []

afterEach(() => stops.splice(0).forEach((stop) => stop()))

async function draw(props: ComponentProps<typeof View>) {
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  await act(async () => root.render(<View {...props} />))
  stops.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
  return holder
}

const LONGEST_TO_LOAD = { timeout: 4000 }

async function told(props: ComponentProps<typeof View> = { preparing: 'notes' }) {
  const holder = await draw(props)
  await act(() => vi.waitFor(() => expect(holder.textContent).not.toBe(''), LONGEST_TO_LOAD))
  return holder
}

test('an app that is not ready says so and asks again on its own', async () => {
  installed.apps = [{ id: 'notes', name: 'Notes' }]
  const holder = await told()

  expect(holder.querySelector('[role="status"]')?.textContent).toContain('Getting ready')
  expect(holder.textContent).toContain('Notes')
  expect(poll).toHaveBeenCalledWith(1500)
})

test('someone who may not open the app does not learn its name', async () => {
  installed.apps = []
  const holder = await told()

  expect(holder.textContent).toContain('Getting ready')
  expect(holder.textContent).not.toContain('notes')
})

const notes: PluginRef = { id: 'notes', name: 'Notes', logo: null, icon: 'folder', nav: [], digest: 'a', assets: 'b', bundle: '/b.js' }

const cases: { files: Record<string, string>; asked: unknown[] }[] = [
  { files: { picture: '/apps/notes/files/1' }, asked: [[{ only: ['files'], preserveErrors: true }]] },
  { files: {}, asked: [] },
]

test.each(cases)('the addresses of files are renewed before they expire: $files', async ({ files, asked }) => {
  vi.useFakeTimers()
  const reload = vi.spyOn(router, 'reload').mockImplementation(() => {})
  await draw({ plugin: notes, view: 'one', data: {}, files })

  vi.advanceTimersByTime(29 * 60_000)
  expect(reload).not.toHaveBeenCalled()
  vi.advanceTimersByTime(60_000)
  expect(reload.mock.calls).toEqual(asked)
  reload.mockRestore()
  vi.useRealTimers()
})

test('every request says which edition of the app the page shows', async () => {
  const headers: Record<string, string> = {}
  const ask = () => document.dispatchEvent(new CustomEvent('inertia:before', { cancelable: true, detail: { visit: { headers } } }))
  await draw({ plugin: notes, view: 'one', data: {} })
  ask()
  expect(headers).toEqual({ 'X-Plugin-Edition': 'a.b' })
})

test('while an app is developed each of its versions is an edition of its own', async () => {
  const headers: Record<string, string> = {}
  await draw({ plugin: { ...notes, development: '1.0.0-dev.1' }, view: 'one', data: {} })
  document.dispatchEvent(new CustomEvent('inertia:before', { cancelable: true, detail: { visit: { headers } } }))
  expect(headers).toEqual({ 'X-Plugin-Edition': 'a.b.1.0.0-dev.1' })
})

test('an administrator reads that an app needs an update and gets to it in the App Store', async () => {
  installed.apps = [{ id: 'notes', name: 'Notes' }]
  installed.isAdmin = true
  const holder = await told({ outdated: 'notes' })

  expect(holder.querySelector('h2')?.textContent).toBe('Notes needs an update')
  expect(holder.textContent).toContain('Its data is kept.')
  expect(holder.textContent).not.toMatch(/try again|ask your administrator/i)
  expect(holder.querySelector('a[href="/admin/apps/notes"]')?.textContent).toBe('Open in the App Store')
})

test('everybody else is sent to their administrator', async () => {
  installed.apps = [{ id: 'notes', name: 'Notes' }]
  installed.isAdmin = false
  const holder = await told({ outdated: 'notes' })

  expect(holder.textContent).toContain('Its data is kept. Ask your administrator.')
  expect(holder.textContent).not.toMatch(/try again/i)
  expect(holder.querySelector('a, button')).toBeNull()
})

test('an app that could not be started leads an administrator to the App Store and speaks of no update', async () => {
  installed.apps = [{ id: 'notes', name: 'Notes' }]
  installed.isAdmin = true
  const holder = await told({ refused: 'notes' })

  expect(holder.querySelector('h2')?.textContent).toBe('Notes could not be started')
  expect(holder.textContent).toContain('You can try again in the App Store.')
  expect(holder.textContent).not.toMatch(/needs an update/i)
  expect(holder.querySelector('a[href="/admin/apps/notes"]')?.textContent).toBe('Open in the App Store')
})
