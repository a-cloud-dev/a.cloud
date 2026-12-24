import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { useAppBar } from './hooks/appBar'
import { PageHead } from './PageHead'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let see: (isIntersecting: boolean, top: number) => void = () => {}

class Observer {
  constructor(seen: (entries: object[]) => void) {
    see = (isIntersecting, top) => seen([{ isIntersecting, boundingClientRect: { top, height: 28 } }])
  }
  observe() {}
  disconnect() {}
}

afterEach(() => vi.unstubAllGlobals())

function Bar() {
  return <output>{useAppBar().passed}</output>
}

test('the title stands in the bar once the heading has scrolled away', () => {
  vi.stubGlobal('IntersectionObserver', Observer)
  const container = document.body.appendChild(document.createElement('div'))
  const root = createRoot(container)
  act(() => root.render(<><Bar /><PageHead title="Week 12" /></>))
  const inBar = () => container.querySelector('output')?.textContent

  expect(inBar()).toBe('')
  act(() => see(false, -40))
  expect(inBar()).toBe('Week 12')
  act(() => see(true, 60))
  expect(inBar()).toBe('')
  act(() => root.unmount())
  container.remove()
})
