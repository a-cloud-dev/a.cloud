import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, test, vi } from 'vitest'
import { useBackCloses, watchBack } from './useBackCloses'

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
