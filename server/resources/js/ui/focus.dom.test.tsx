import { act, useRef } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test } from 'vitest'
import { useFocusKeys, type FocusKeys } from './focus'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []

afterEach(() => stops.splice(0).forEach((stop) => stop()))

async function list(first: readonly string[]) {
  const held: { keys?: FocusKeys; left: (string | null)[] } = { left: [] }
  function List({ names }: { names: readonly string[] }) {
    const holder = useRef<HTMLDivElement>(null)
    const keys = useFocusKeys(holder)
    return (
      <div ref={holder} onKeyDown={() => (held.keys = keys)} onBlur={() => void held.left.push(keys.going())}>
        {names.map((name) => (
          <button key={name} type="button" data-focus={name}>{name}</button>
        ))}
      </div>
    )
  }
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  const show = (names: readonly string[]) => act(async () => root.render(<List names={names} />))
  await show(first)
  await act(async () => void holder.firstElementChild?.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true })))
  stops.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
  const press = (name: string) => holder.querySelector<HTMLElement>(`[data-focus="${name}"]`)?.focus()
  const ask = (way: 'focus' | 'follow', name: string) => act(async () => held.keys?.[way](name))
  return { show, press, ask, left: held.left, focused: () => document.activeElement?.textContent }
}

test('the focus waits for an element that is drawn later', async () => {
  const { show, press, ask, focused } = await list(['a'])
  press('a')
  await ask('focus', 'b')
  expect(focused()).toBe('a')

  await show(['a', 'b'])
  expect(focused()).toBe('b')
})

test('what loses the focus on the way still sees where it goes', async () => {
  const { press, ask, left } = await list(['a', 'b'])
  press('a')
  await ask('focus', 'b')

  expect(left).toEqual(['b'])
})

test('a person who went on is not called back', async () => {
  const { show, press, ask, focused } = await list(['a', 'c'])
  press('a')
  await ask('focus', 'b')
  press('c')

  await show(['a', 'b', 'c'])
  expect(focused()).toBe('c')
})

test('a followed element gets the focus back only once it was lost', async () => {
  const { show, press, ask, focused } = await list(['a', 'b'])
  press('a')
  await ask('follow', 'a')
  await show(['b', 'a'])
  expect(focused()).toBe('a')

  await show(['b'])
  await show(['b', 'a'])
  expect(focused()).toBe('a')
})
