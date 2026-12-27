import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { router } from '@inertiajs/react'
import { Unopened } from './Unopened'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original()), Head: () => null, usePage: () => ({ props: { installedApps: [{ id: 'office', name: 'Office', logo: null, apps: [] }] } }) }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const file = { app: 'office', file: 7, name: 'Plan.docx', address: '/edit/7?at=3' }
let holder: HTMLElement
let root: ReturnType<typeof createRoot>

beforeEach(async () => {
  vi.useFakeTimers()
  holder = document.body.appendChild(document.createElement('div'))
  root = createRoot(holder)
  await act(async () => root.render(<Unopened file={file} />))
})

afterEach(() => {
  act(() => root.unmount())
  holder.remove()
  vi.useRealTimers()
  vi.restoreAllMocks()
})

const press = () => act(() => holder.querySelector('button')?.click())

test('a file never opened with the app names both and has one button', () => {
  expect(holder.textContent).toContain('Open Plan.docx with Office')
  expect(holder.querySelectorAll('button')).toHaveLength(1)
})

test('nothing is given without a click, nor by a click meant for the page before', async () => {
  const post = vi.spyOn(router, 'post').mockImplementation(() => {})
  await press()
  await act(async () => vi.advanceTimersByTime(60_000))

  expect(post).not.toHaveBeenCalled()
  expect(holder.contains(document.activeElement)).toBe(false)
})

test('the click opens the asked address in place of the question', async () => {
  const post = vi.spyOn(router, 'post').mockImplementation(() => {})
  await act(async () => vi.advanceTimersByTime(1000))
  await press()

  expect(post).toHaveBeenCalledExactlyOnceWith('/files/7/open', { app: 'office', always: false, address: '/edit/7?at=3' }, expect.objectContaining({ replace: true }))
})
