import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { router } from '@inertiajs/react'
import type { PluginRef } from '@/remote/host/session'
import View from './View'

const poll = vi.hoisted(() => vi.fn())
const installed = vi.hoisted(() => {
  const apps: { id: string; name: string }[] = []
  return { apps }
})

vi.mock('@/remote/host/RemoteView', () => ({ RemoteView: () => null }))
vi.mock('@inertiajs/react', async (original) => ({ ...(await original()), usePoll: poll, Head: () => null, usePage: () => ({ props: { installedApps: installed.apps } }) }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []

afterEach(() => stops.splice(0).forEach((stop) => stop()))

async function draw(page = <View preparing="notes" />) {
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  await act(async () => root.render(page))
  stops.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
  return holder
}

test('an app that is not ready says so and asks again on its own', async () => {
  installed.apps = [{ id: 'notes', name: 'Notes' }]
  const holder = await draw()

  expect(holder.querySelector('[role="status"]')?.textContent).toContain('Getting ready')
  expect(holder.textContent).toContain('Notes')
  expect(poll).toHaveBeenCalledWith(1500)
})

test('someone who may not open the app does not learn its name', async () => {
  installed.apps = []
  const holder = await draw()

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
  await draw(<View plugin={notes} view="one" data={{}} files={files} />)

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
  await draw(<View plugin={notes} view="one" data={{}} />)
  ask()
  expect(headers).toEqual({ 'X-Plugin-Edition': 'a.b' })
})
