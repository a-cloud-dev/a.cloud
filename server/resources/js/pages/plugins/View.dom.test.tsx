import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import View from './View'

const poll = vi.hoisted(() => vi.fn())
const installed = vi.hoisted(() => {
  const apps: { id: string; name: string }[] = []
  return { apps }
})

vi.mock('@inertiajs/react', async (original) => ({ ...(await original()), usePoll: poll, Head: () => null, usePage: () => ({ props: { installedApps: installed.apps } }) }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []

afterEach(() => stops.splice(0).forEach((stop) => stop()))

async function draw() {
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  await act(async () => root.render(<View preparing="notes" />))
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
