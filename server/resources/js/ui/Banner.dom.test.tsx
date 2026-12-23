import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test } from 'vitest'
import { Banner } from './Banner'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []

afterEach(() => stops.splice(0).forEach((stop) => stop()))

const texts = { choose: 'Change cover', move: 'Move picture', remove: 'Remove cover', save: 'Save position', cancel: 'Cancel', handle: 'Position' }

async function banner() {
  const moved: number[] = []
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  await act(async () => root.render(<Banner src="/cover.png" position={40} texts={texts} onMove={(position) => void moved.push(position)} />))
  stops.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
  const press = (label: string) => act(async () => [...holder.querySelectorAll('button')].find((each) => each.textContent === label || each.getAttribute('aria-label') === label)?.click())
  const key = (name: string) => act(async () => void holder.querySelector('[role="slider"]')?.dispatchEvent(new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true })))
  return { holder, moved, press, key }
}

test('the picture is moved with the arrow keys and kept on saving', async () => {
  const { holder, moved, press, key } = await banner()
  await press('Move picture')
  await key('ArrowDown')
  await key('ArrowDown')
  expect(holder.querySelector('img')?.style.objectPosition).toBe('center 50%')
  await press('Save position')

  expect(moved).toEqual([50])
})

test('cancelling leaves the picture where it was', async () => {
  const { holder, moved, press, key } = await banner()
  await press('Move picture')
  await key('ArrowUp')
  await press('Cancel')

  expect(moved).toEqual([])
  expect(holder.querySelector('img')?.style.objectPosition).toBe('center 40%')
})
