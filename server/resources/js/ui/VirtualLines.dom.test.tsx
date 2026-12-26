import { act, createRef, useRef } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { VirtualLines } from './VirtualLines'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

afterEach(() => vi.restoreAllMocks())

const line = vi.fn((at: number) => <p>line {at}</p>)
const nothing = () => undefined
const NONE: number[] = []

function List({ count }: { count: number }) {
  const box = useRef<HTMLDivElement>(null)
  return (
    <div ref={box} data-box>
      <VirtualLines ref={createRef()} scroll={box} count={count} keyOf={(at) => at} estimate={() => 40} kept={NONE} onWidth={nothing}>
        {line}
      </VirtualLines>
    </div>
  )
}

test('scrolling draws the lines that come into view and leaves the others alone', async () => {
  vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(400)
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(300)
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(40)
  const host = document.body.appendChild(document.createElement('div'))
  const root = createRoot(host)
  await act(async () => root.render(<List count={90} />))
  await act(async () => root.render(<List count={100} />))
  const box = host.querySelector<HTMLElement>('[data-box]')
  line.mockClear()

  if (box) box.scrollTop = 200
  await act(async () => void box?.dispatchEvent(new Event('scroll')))

  const drawn = line.mock.calls.map(([at]) => at)
  expect(drawn.length).toBeGreaterThan(0)
  expect(drawn).not.toContain(3)
  await act(() => root.unmount())
})
