import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import View from './View'

const poll = vi.hoisted(() => vi.fn())

vi.mock('@inertiajs/react', async (original) => ({ ...(await original()), usePoll: poll, Head: () => null }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []

afterEach(() => stops.splice(0).forEach((stop) => stop()))

test('an app that is not ready says so and asks again on its own', async () => {
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  await act(async () => root.render(<View preparing="Notes" />))
  stops.push(() => {
    act(() => root.unmount())
    holder.remove()
  })

  expect(holder.querySelector('[role="status"]')?.textContent).toContain('Getting ready')
  expect(holder.textContent).toContain('Notes')
  expect(poll).toHaveBeenCalledWith(1500)
})
