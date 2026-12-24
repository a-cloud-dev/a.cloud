import { act, createElement } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { SurfaceFrame } from './SurfaceFrame'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

afterEach(() => {
  document.body.replaceChildren()
  vi.useRealTimers()
})

test('a surface not drawn yet is not seen, and says after 300 ms that it loads', async () => {
  vi.useFakeTimers()
  const root = createRoot(document.body.appendChild(document.createElement('div')))
  const draw = (ready: boolean) => act(async () => root.render(createElement(SurfaceFrame, { src: 'about:blank', title: 'Editor', ready, loading: 'Loading…', onOpen: () => undefined, onLeave: () => undefined })))
  const seen = () => [document.querySelector('iframe')?.classList.contains('opacity-0'), document.querySelector('[role="status"]')?.getAttribute('aria-label') ?? null]

  await draw(false)
  await act(() => vi.advanceTimersByTimeAsync(299))
  expect(seen()).toEqual([true, null])
  await act(() => vi.advanceTimersByTimeAsync(1))
  expect(seen()).toEqual([true, 'Loading…'])
  await draw(true)
  expect(seen()).toEqual([false, null])
  act(() => root.unmount())
})
