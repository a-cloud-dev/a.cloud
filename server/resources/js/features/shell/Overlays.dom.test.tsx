import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, test, vi } from 'vitest'
import { Overlays } from './Overlays'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const { loaded } = vi.hoisted(() => ({ loaded: vi.fn() }))

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  usePage: () => ({ props: {}, url: '/files' }),
  usePoll: () => undefined,
}))
vi.mock('./useNews', () => ({ useNews: () => undefined }))
vi.mock('./Palette', () => {
  loaded()
  return { Palette: () => null }
})

test('the search is loaded once the page has nothing else to do, before anybody asks for it', async () => {
  vi.useFakeTimers()
  const root = createRoot(document.createElement('div'))
  await act(async () => root.render(<Overlays />))
  expect(loaded).not.toHaveBeenCalled()

  await act(() => vi.advanceTimersByTimeAsync(3000))
  vi.useRealTimers()

  await vi.waitFor(() => expect(loaded).toHaveBeenCalledOnce())
  await act(async () => root.unmount())
})
