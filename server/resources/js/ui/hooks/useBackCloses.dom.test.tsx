import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, test, vi } from 'vitest'
import { askBeforeBack, useBackCloses, watchBack } from './useBackCloses'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function Over({ close }: { close: () => void }) {
  useBackCloses(true, close)
  return null
}

test('back closes what was opened over the page and keeps the router out of it', async () => {
  const close = vi.fn()
  const router = vi.fn()
  watchBack()
  window.addEventListener('popstate', router)
  const root = createRoot(document.createElement('div'))
  await act(async () => root.render(<Over close={close} />))

  act(() => void window.dispatchEvent(new PopStateEvent('popstate', { state: null })))

  expect([close.mock.calls.length, router.mock.calls.length]).toEqual([1, 0])
  await act(async () => root.unmount())
  window.removeEventListener('popstate', router)
})

const pop = () => void window.dispatchEvent(new PopStateEvent('popstate', { state: null }))

function guarded(asks: boolean) {
  const router = vi.fn()
  const go = vi.spyOn(history, 'go').mockImplementation(() => undefined)
  window.addEventListener('popstate', router)
  let leave = () => {}
  const asked = vi.fn((run: () => void) => (leave = run))
  const release = askBeforeBack({ asks: () => asks, ask: asked })
  const end = () => {
    release()
    go.mockRestore()
    window.removeEventListener('popstate', router)
  }
  return { router, go, asked, leave: () => leave(), end }
}

test('back returns to a page that asks, asks there, and goes on when told', () => {
  const page = guarded(true)

  pop()
  expect([page.go.mock.calls, page.asked.mock.calls.length]).toEqual([[[1]], 0])
  pop()
  expect([page.asked.mock.calls.length, page.router.mock.calls.length]).toEqual([1, 0])

  page.leave()
  expect(page.go.mock.calls.at(-1)).toEqual([-1])
  pop()
  expect([page.asked.mock.calls.length, page.router.mock.calls.length]).toEqual([1, 1])
  page.end()
})

test('back goes on at once when nothing is unsaved', () => {
  const page = guarded(false)

  pop()

  expect([page.go.mock.calls.length, page.asked.mock.calls.length, page.router.mock.calls.length]).toEqual([0, 0, 1])
  page.end()
})
