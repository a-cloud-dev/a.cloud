import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { PlusIcon } from 'lucide-react'
import { useAppPrimary } from '@/ui/appBar'
import { RoundCreate } from './CreateMenu'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root
let list: HTMLElement

function Page() {
  useAppPrimary({ label: 'Write', icon: PlusIcon, run: () => undefined })
  return (
    <>
      <div data-list />
      <RoundCreate />
    </>
  )
}

beforeEach(async () => {
  vi.useFakeTimers()
  const container = document.createElement('div')
  document.body.append(container)
  root = createRoot(container)
  await act(async () => root.render(<Page />))
  const found = document.querySelector<HTMLElement>('[data-list]')
  if (!found) throw new Error('no list')
  list = found
  Object.defineProperties(list, { clientHeight: { value: 100 }, scrollHeight: { value: 1000 } })
  await scrollTo(0)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
  vi.useRealTimers()
})

const scrollTo = (top: number) =>
  act(async () => {
    list.scrollTop = top
    list.dispatchEvent(new Event('scroll'))
  })
const button = () => document.querySelector<HTMLElement>('[data-slot="round-action"]')
const isAway = () => button()?.className.includes('opacity-0')

test('the round button goes while scrolling down and comes back with the first bit up', async () => {
  await scrollTo(200)
  expect(isAway()).toBe(true)
  await scrollTo(195)
  expect(isAway()).toBe(false)
})

test('it comes back when scrolling rests at the end', async () => {
  await scrollTo(900)
  expect(isAway()).toBe(true)
  await act(async () => vi.advanceTimersByTime(200))
  expect(isAway()).toBe(false)
})

test('with the focus it stays, and it comes when it gets the focus', async () => {
  await scrollTo(200)
  await act(async () => button()?.focus())
  expect(isAway()).toBe(false)
  await scrollTo(400)
  expect(isAway()).toBe(false)
})
