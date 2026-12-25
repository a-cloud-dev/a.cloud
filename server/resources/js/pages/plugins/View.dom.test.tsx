import { act, type ComponentProps } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import View from './View'

const poll = vi.hoisted(() => vi.fn())
const installed = vi.hoisted(() => {
  const apps: { id: string; name: string }[] = []
  return { apps, isAdmin: false }
})

vi.mock('@inertiajs/react', async (original) => ({ ...(await original()), usePoll: poll, Head: () => null, usePage: () => ({ props: { installedApps: installed.apps, me: { isAdmin: installed.isAdmin } } }) }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []

afterEach(() => stops.splice(0).forEach((stop) => stop()))

async function draw(props: ComponentProps<typeof View> = { preparing: 'notes' }) {
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  await act(async () => root.render(<View {...props} />))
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

test('an administrator reads that an app needs an update and gets to it in the App Store', async () => {
  installed.apps = [{ id: 'notes', name: 'Notes' }]
  installed.isAdmin = true
  const holder = await draw({ outdated: 'notes' })

  expect(holder.querySelector('h2')?.textContent).toBe('Notes needs an update')
  expect(holder.textContent).toContain('Its data is kept.')
  expect(holder.textContent).not.toMatch(/try again|ask your administrator/i)
  expect(holder.querySelector('a[href="/admin/apps/notes"]')?.textContent).toBe('Open in the App Store')
})

test('everybody else is sent to their administrator', async () => {
  installed.apps = [{ id: 'notes', name: 'Notes' }]
  installed.isAdmin = false
  const holder = await draw({ outdated: 'notes' })

  expect(holder.textContent).toContain('Its data is kept. Ask your administrator.')
  expect(holder.textContent).not.toMatch(/try again/i)
  expect(holder.querySelector('a, button')).toBeNull()
})
