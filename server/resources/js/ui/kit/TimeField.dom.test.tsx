import { act, useState } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, test } from 'vitest'
import { Dialog } from '../Dialog'
import { TimeField } from './TimeField'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root

beforeEach(() => {
  const container = document.createElement('div')
  document.body.append(container)
  root = createRoot(container)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 10)))

function Editor() {
  const [open, setOpen] = useState(true)
  const [value, setValue] = useState(13 * 60)
  return (
    <Dialog open={open} onClose={() => setOpen(false)} title="Event">
      <TimeField label="Time" value={value} onChange={setValue} />
      <output>{value}</output>
    </Dialog>
  )
}

const input = () => {
  const found = document.querySelector<HTMLInputElement>('input[role="combobox"]')
  if (!found) throw new Error('no combobox')
  return found
}
const list = () => document.querySelector('[role="listbox"]')
const active = () => document.getElementById(input().getAttribute('aria-activedescendant') ?? '')?.textContent
const committed = () => document.querySelector('output')?.textContent

const open = async () => {
  await act(async () => root.render(<Editor />))
  await settle()
  await act(async () => {
    input().focus()
    input().click()
  })
  await settle()
}

const press = async (key: string) => {
  await act(async () => {
    input().dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }))
  })
  await settle()
}

const type = async (text: string) => {
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set
  await act(async () => {
    setter?.call(input(), text)
    input().dispatchEvent(new Event('input', { bubbles: true }))
  })
  await settle()
}

describe('TimeField', () => {
  test('opens the list of times on click and keeps focus in the input', async () => {
    await act(async () => root.render(<Editor />))
    expect(input().getAttribute('aria-expanded')).toBe('false')
    await open()
    expect(input().getAttribute('aria-expanded')).toBe('true')
    expect(list()?.id).toBe(input().getAttribute('aria-controls'))
    expect(list()?.querySelectorAll('[role="option"]')).toHaveLength(48)
    expect(active()).toBe('1:00 PM')
    expect(document.activeElement).toBe(input())
  })

  test('typing uncovers the controls below without losing the typed time', async () => {
    await open()
    await type('9:15')
    expect(list()).toBeNull()
    expect(input().value).toBe('9:15')
    expect(document.activeElement).toBe(input())
    await press('Enter')
    expect(committed()).toBe(String(9 * 60 + 15))
    expect(input().value).toBe('9:15 AM')
    expect(list()).toBeNull()
  })

  test('moves through the list with the arrow keys and picks with Enter', async () => {
    await open()
    await press('ArrowDown')
    await press('ArrowDown')
    await press('ArrowUp')
    expect(active()).toBe('1:30 PM')
    expect(document.activeElement).toBe(input())
    await press('Enter')
    expect(committed()).toBe(String(13 * 60 + 30))
    expect(list()).toBeNull()
  })

  test('closes the list on Escape and leaves the dialog open', async () => {
    await open()
    await press('Escape')
    expect(list()).toBeNull()
    expect(input().getAttribute('aria-expanded')).toBe('false')
    expect(document.querySelector('[role="dialog"]')).not.toBeNull()
    expect(document.activeElement).toBe(input())
  })

  test('picks a time by click', async () => {
    await open()
    const option = [...(list()?.querySelectorAll<HTMLElement>('[role="option"]') ?? [])].find((item) => item.textContent === '6:00 PM')
    await act(async () => option?.click())
    await settle()
    expect(committed()).toBe(String(18 * 60))
    expect(list()).toBeNull()
  })
})
