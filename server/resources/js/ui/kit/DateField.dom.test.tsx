import { act, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { DateField } from './DateField'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let end = () => {}
afterEach(() => end())

const chosen: (string | null)[] = []

function Due() {
  const [value, setValue] = useState<string | null>('2026-06-17')
  const change = (next: string | null) => {
    chosen.push(next)
    setValue(next)
  }
  return <DateField label="Due" value={value} onChange={change} />
}

const month = () => document.querySelector('[data-slot="month-picker"]')
const day = (name: string) => document.querySelector<HTMLElement>(`[data-slot="month-picker"] button[aria-label*="${name}"]`)

const draw = async () => {
  chosen.length = 0
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  end = () => {
    act(() => root.unmount())
    holder.remove()
  }
  await act(async () => root.render(<Due />))
  await act(async () => holder.querySelector('button')?.click())
  await vi.waitFor(() => act(async () => expect(month()).not.toBeNull()))
  await act(async () => day('June 17')?.focus())
}
const press = (key: string) => act(async () => void document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })))

test('walking through the days saves nothing, and Escape leaves the date as it was', async () => {
  await draw()
  await press('ArrowDown')
  await press('ArrowRight')
  expect(document.activeElement).toBe(day('June 25'))
  expect(month()).not.toBeNull()
  await press('Escape')
  expect([month(), chosen]).toEqual([null, []])
})

test('a press on a day chooses it once and closes', async () => {
  await draw()
  await press('ArrowDown')
  await act(async () => day('June 24')?.click())
  expect([month(), chosen]).toEqual([null, ['2026-06-24']])
})
