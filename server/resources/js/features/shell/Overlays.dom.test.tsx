import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, test, vi } from 'vitest'
import { Overlays } from './Overlays'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const { loaded, polled, reloaded, navigated, stream } = vi.hoisted(() => ({ loaded: vi.fn(), polled: vi.fn(), reloaded: vi.fn(), navigated: new Set<(event: unknown) => void>(), stream: { isLive: false } }))

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  usePage: () => ({ props: {}, url: '/files' }),
  usePoll: () => polled(),
  router: { reload: reloaded, visit: vi.fn(), on: (_: string, run: (event: unknown) => void) => (navigated.add(run), () => navigated.delete(run)) },
}))
vi.mock('./useNews', () => ({ useNews: () => stream.isLive }))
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

async function shown() {
  const root = createRoot(document.createElement('div'))
  await act(async () => root.render(<Overlays />))
  return () => act(async () => root.unmount())
}

test('the notices are asked for by the clock only while the stream is down', async () => {
  stream.isLive = true
  polled.mockClear()
  const leave = await shown()
  expect(polled).not.toHaveBeenCalled()
  await leave()

  stream.isLive = false
  const leaveAgain = await shown()
  expect(polled).toHaveBeenCalled()
  await leaveAgain()
})

test('a step back in the history loads the notices the restored page kept from before', async () => {
  const leave = await shown()

  window.dispatchEvent(new PopStateEvent('popstate'))
  const arrive = () => navigated.forEach((run) => run({ detail: { page: { url: '/files', component: 'files/Folder', props: {} } } }))
  arrive()
  arrive()

  expect(reloaded.mock.calls).toEqual([[{ only: ['notifications'] }]])
  await leave()
})
