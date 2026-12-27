import { act, type ComponentType } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { lazyView } from './lazyView'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const room = document.createElement('div')
let root = createRoot(room)

afterEach(() => {
  act(() => root.unmount())
  root = createRoot(room)
})

const Words = ({ text }: { text: string }) => <p>{text}</p>

test('a part shows the moment it has arrived, and at once from then on', async () => {
  let arrive: (view: ComponentType<{ text: string }>) => void = () => undefined
  const load = vi.fn(() => new Promise<ComponentType<{ text: string }>>((resolve) => (arrive = resolve)))
  const Later = lazyView(load, <i>waiting</i>)
  act(() => root.render(<Later text="one" />))
  expect(room.innerHTML).toBe('<i>waiting</i>')
  await act(async () => arrive(Words))
  expect(room.innerHTML).toBe('<p>one</p>')
  act(() => root.render(<><Later text="two" /><Later text="three" /></>))
  expect(room.innerHTML).toBe('<p>two</p><p>three</p>')
  expect(load).toHaveBeenCalledTimes(1)
})
