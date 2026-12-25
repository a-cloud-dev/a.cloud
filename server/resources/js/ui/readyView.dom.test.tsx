import { act, Component, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { readyView } from './readyView'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []
afterEach(() => stops.splice(0).forEach((stop) => stop()))

const Tide = ({ at }: { at: string }) => <p>High water at {at}</p>

class Caught extends Component<{ children: ReactNode }, { reason: string }> {
  override state = { reason: '' }
  static getDerivedStateFromError = (reason: Error) => ({ reason: reason.message })
  override render = () => this.state.reason || this.props.children
}

function show(view: ReactNode) {
  const container = document.createElement('div')
  const root = createRoot(container)
  stops.push(() => act(() => root.unmount()))
  act(() => root.render(view))
  return container
}

test('a prepared view is drawn at once, not only after its code was asked for again', async () => {
  const load = vi.fn(async () => Tide)
  const { View, prepare } = readyView(load)
  await prepare()

  expect(show(<View at="noon" />).textContent).toBe('High water at noon')
  expect(load).toHaveBeenCalledOnce()
})

test('a view nobody prepared comes as soon as its code is there', async () => {
  const { View } = readyView(async () => Tide)

  const shown = show(<View at="noon" />)
  expect(shown.textContent).toBe('')
  await act(async () => undefined)

  expect(shown.textContent).toBe('High water at noon')
})

test('a view that failed to be prepared is asked for again when shown, and says so when it fails again', async () => {
  vi.spyOn(console, 'error').mockImplementation(() => undefined)
  const load = vi.fn(async (): Promise<typeof Tide> => Promise.reject(new Error('no connection')))
  const { View, prepare } = readyView(load)
  await expect(prepare()).rejects.toThrow('no connection')

  const failed = show(<Caught><View at="noon" /></Caught>)
  await act(async () => undefined)
  expect(failed.textContent).toBe('no connection')

  load.mockResolvedValue(Tide)
  const shown = show(<Caught><View at="noon" /></Caught>)
  await act(async () => undefined)
  expect(shown.textContent).toBe('High water at noon')
})
