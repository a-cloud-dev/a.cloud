import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test } from 'vitest'
import { ToastKeys } from './ToastKeys'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []

afterEach(() => stops.splice(0).forEach((stop) => stop()))

function Page({ shown }: { shown: boolean }) {
  return (
    <>
      <button type="button">Beside</button>
      <ToastKeys onFocusCapture={() => {}}>
        {shown ? (
          <div data-sonner-toast="">
            <button type="button">Undo</button>
          </div>
        ) : null}
      </ToastKeys>
    </>
  )
}

const settled = () => act(() => new Promise((done) => setTimeout(done, 20)))
const focused = () => document.activeElement?.textContent
const isTaken = (init: KeyboardEventInit) => !document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { ...init, bubbles: true, cancelable: true }))

async function reached() {
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  const draw = (shown: boolean) => act(async () => root.render(<Page shown={shown} />))
  stops.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
  await draw(true)
  const beside = holder.querySelector('button')
  beside?.focus()
  act(() => void isTaken({ code: 'KeyT', altKey: true }))
  await settled()
  expect(focused()).toBe('Undo')
  return { draw, beside }
}

async function escape() {
  let taken = false
  act(() => void (taken = isTaken({ key: 'Escape' })))
  await settled()
  return taken
}

test('a toast that goes by itself gives the focus back and takes no later escape', async () => {
  const { draw } = await reached()
  await draw(false)
  await settled()
  expect(focused()).toBe('Beside')
  expect(await escape()).toBe(false)
})

test('whoever leaves the toast with the keys has escape for the page again', async () => {
  const { beside } = await reached()
  act(() => beside?.focus())
  expect(await escape()).toBe(false)
})

test('escape on the toast only leads back', async () => {
  await reached()
  expect(await escape()).toBe(true)
  expect(focused()).toBe('Beside')
})
