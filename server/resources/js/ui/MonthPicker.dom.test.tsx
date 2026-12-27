import { act, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test } from 'vitest'
import { MonthPicker } from './MonthPicker'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []

afterEach(() => stops.splice(0).forEach((stop) => stop()))

const chosen: string[] = []

function Picker({ weekStart }: { weekStart?: number }) {
  const [value, setValue] = useState('2026-06-30')
  return <MonthPicker label="Go to a day" value={value} weekStart={weekStart} weekNumbers onChange={(date) => { chosen.push(date); setValue(date) }} />
}

async function draw(weekStart?: number) {
  chosen.length = 0
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  await act(async () => root.render(<Picker weekStart={weekStart} />))
  stops.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
  return holder
}

const title = (holder: HTMLElement) => holder.querySelector('[aria-live]')?.textContent
const day = (holder: HTMLElement, name: string) => holder.querySelector<HTMLElement>(`button[aria-label*="${name}"]`)

test('a press tells the day, and turning the page of the month tells nothing', async () => {
  const holder = await draw()
  await act(async () => holder.querySelector<HTMLElement>('button[aria-label="Next month"]')?.click())
  expect([title(holder), chosen]).toEqual(['July 2026', []])
  await act(async () => day(holder, 'July 15')?.click())
  expect(chosen).toEqual(['2026-07-15'])
})

test('arrows go from day to day over the end of the month and keep the focus', async () => {
  const holder = await draw()
  await act(async () => day(holder, 'June 30')?.focus())
  await act(async () => void document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true })))
  await act(async () => void document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true })))
  expect([title(holder), chosen]).toEqual(['July 2026', ['2026-07-01', '2026-07-08']])
  expect(document.activeElement).toBe(day(holder, 'July 8'))
})

test('the week starts where the person wants it, always with six rows', async () => {
  const holder = await draw(7)
  const days = [...holder.querySelectorAll('button[aria-pressed]')]
  expect(days).toHaveLength(42)
  expect(days[0]?.getAttribute('aria-label')).toContain('Sunday')
})

test('without a day it starts at today, and days before the first allowed one cannot be chosen', async () => {
  const picked: string[] = []
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  await act(async () => root.render(<MonthPicker label="Due" value={null} onChange={(date) => void picked.push(date)} />))
  expect(holder.querySelector('[aria-pressed="true"]')).toBeNull()
  expect(holder.querySelector('button[tabindex="0"][aria-current="date"]')).not.toBeNull()

  await act(async () => root.render(<MonthPicker label="Due" value="2026-06-15" min="2026-06-15" onChange={(date) => void picked.push(date)} />))
  expect(day(holder, 'June 14')?.matches(':disabled')).toBe(true)
  await act(async () => day(holder, 'June 15')?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true })))
  expect(picked).toEqual([])
  stops.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
})
