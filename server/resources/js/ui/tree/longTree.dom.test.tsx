import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { SortableTree } from '../SortableTree'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []

afterEach(() => {
  stops.splice(0).forEach((stop) => stop())
  vi.restoreAllMocks()
})

const COUNT = 5000
const nodes = Array.from({ length: COUNT }, (_, at) => ({ key: `n${at}`, parentKey: null, title: `Berth ${at}`, hasChildren: false }))

async function tree(currentKey?: string) {
  const holder = document.body.appendChild(document.createElement('aside'))
  const root = createRoot(holder)
  await act(async () => root.render(<SortableTree nodes={nodes} openKeys={[]} currentKey={currentKey} label="Berths" onOpen={() => undefined} onToggle={() => undefined} />))
  stops.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
  const row = (key: string) => holder.querySelector<HTMLElement>(`[data-tree-key="${key}"]`)
  const press = (key: string) => act(async () => void document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true })))
  return { holder, row, press, rows: () => holder.querySelectorAll('[role=treeitem]').length }
}

test('draws the rows in sight and still says how many there are', async () => {
  const { row, rows } = await tree()
  expect(rows()).toBeLessThan(80)
  expect(['posinset', 'setsize', 'level'].map((name) => row('n3')?.getAttribute(`aria-${name}`))).toEqual(['4', '5000', '1'])
})

test('the keys reach a row that was not drawn, and come back', async () => {
  const { row, press, rows } = await tree()
  expect(row('n4999')).toBeNull()

  act(() => row('n0')?.focus())
  await press('End')
  expect(document.activeElement).toBe(row('n4999'))
  await press('ArrowUp')
  expect(document.activeElement).toBe(row('n4998'))
  await press('Home')
  expect(document.activeElement).toBe(row('n0'))
  expect(rows()).toBeLessThan(80)
})

test('opens with the current row in the middle', async () => {
  const seen = vi.spyOn(Element.prototype, 'scrollIntoView').mockReturnValue()
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 90_000, 100, 28))
  const { row } = await tree('n3000')
  expect(seen).toHaveBeenCalledWith({ block: 'center', inline: 'nearest' })
  expect(seen.mock.contexts).toEqual([row('n3000')])
})

test('a tree that is long from the start draws what a scroll brings', async () => {
  const { holder, row } = await tree()
  expect(row('n1000')).toBeNull()
  vi.spyOn(holder.querySelector('[role=tree]') ?? holder, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, -29_000, 100, 145_000))
  await act(async () => void document.dispatchEvent(new Event('scroll')))
  expect(row('n1000')).not.toBeNull()
})
