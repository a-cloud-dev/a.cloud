import { act, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { Popover } from '../Popover'
import { later } from '../timers'
import { Tooltip } from './Tooltip'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let end = () => {}
afterEach(() => {
  end()
  vi.restoreAllMocks()
})

const settle = (ms = 20) => act(() => new Promise<void>((done) => void later(done, ms)))
const tip = () => document.querySelector('[data-slot="tooltip-content"]')
const card = () => document.querySelector('[role="dialog"]')

function Card() {
  const [open, setOpen] = useState(true)
  return (
    <Popover target={{ x: 0, y: 0 }} label="Card" open={open} onOpenChange={setOpen}>
      <Tooltip label="Edit">
        <button type="button">Go</button>
      </Tooltip>
    </Popover>
  )
}

test('one Escape closes a tooltip and what lies below it', async () => {
  const matches = Element.prototype.matches
  vi.spyOn(Element.prototype, 'matches').mockImplementation(function (this: Element, selector: string) {
    return selector === ':hover' || selector === ':focus-visible' ? this.textContent === 'Go' : matches.call(this, selector)
  })
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  end = () => {
    act(() => root.unmount())
    holder.remove()
  }
  await act(async () => root.render(<Card />))
  await settle()
  const button = [...document.querySelectorAll('button')].find((one) => one.textContent === 'Go')
  await act(async () => void button?.dispatchEvent(new MouseEvent('pointermove', { bubbles: true })))
  await settle(600)
  expect(tip()).not.toBeNull()

  await act(async () => void document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })))
  await settle()

  expect(tip()).toBeNull()
  expect(card()).toBeNull()
})
