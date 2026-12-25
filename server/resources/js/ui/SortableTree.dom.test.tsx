import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { SortableTree, type TreeMove } from './SortableTree'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []

afterEach(() => {
  stops.splice(0).forEach((stop) => stop())
  vi.useRealTimers()
})

const labels = { tree: 'Pages', expand: 'Expand', collapse: 'Collapse', untitled: 'Untitled', addChild: 'Add', moveKeys: 'Shift and arrows move' }
const nodes = ['one', 'two'].map((key) => ({ key, parentKey: null, title: key, hasChildren: false }))

async function tree() {
  const moves: TreeMove[] = []
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  await act(async () => root.render(<SortableTree nodes={nodes} openKeys={[]} labels={labels} onOpen={() => undefined} onToggle={() => undefined} onMove={(move) => void moves.push(move)} />))
  stops.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
  const row = (key: string): HTMLElement => {
    const found = holder.querySelector<HTMLElement>(`[data-tree-key="${key}"]`)
    if (!found) throw new Error(`no row ${key}`)
    return found
  }
  const touch = async (target: Element, type: string, x = 0, y = 0) => {
    const event = new Event(type, { bubbles: true, cancelable: true })
    const at = [{ clientX: x, clientY: y }]
    Object.assign(event, { touches: type === 'touchend' ? [] : at, changedTouches: at })
    await act(async () => void target.dispatchEvent(event))
    return { scrolls: !event.defaultPrevented }
  }
  return { moves, row, touch }
}

test('a row held by a finger moves to where the finger lets go', async () => {
  vi.useFakeTimers()
  const { moves, row, touch } = await tree()
  document.elementFromPoint = () => row('one')

  await touch(row('two'), 'touchstart', 10, 40)
  await act(async () => void vi.advanceTimersByTime(500))
  expect(await touch(row('two'), 'touchmove', 10, -5)).toEqual({ scrolls: false })
  await touch(row('two'), 'touchend', 10, -5)

  expect(moves).toEqual([{ key: 'two', parentKey: null, beforeKey: 'one' }])
})

test('a finger that moves on at once scrolls and takes nothing along', async () => {
  vi.useFakeTimers()
  const { moves, row, touch } = await tree()
  document.elementFromPoint = () => row('one')

  await touch(row('two'), 'touchstart', 10, 40)
  expect(await touch(row('two'), 'touchmove', 10, 80)).toEqual({ scrolls: true })
  await act(async () => void vi.advanceTimersByTime(500))
  await touch(row('two'), 'touchend', 10, -5)

  expect(moves).toEqual([])
})
