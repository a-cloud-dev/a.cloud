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

test('its month is the one of the kit: arrows walk through the days and a press chooses and closes', async () => {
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
  await act(async () => void document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true })))
  expect(chosen).toEqual(['2026-06-24'])
  expect(month()).not.toBeNull()

  await act(async () => day('June 25')?.click())
  expect(chosen).toEqual(['2026-06-24', '2026-06-25'])
  expect(month()).toBeNull()
})
