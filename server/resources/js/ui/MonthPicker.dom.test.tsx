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

const press = (key: string) => act(async () => void document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })))

test('arrows, page and home keys only move the focus, over the end of the month too', async () => {
  const holder = await draw()
  await act(async () => day(holder, 'June 30')?.focus())
  const steps = [['ArrowRight', 'July 1'], ['ArrowDown', 'July 8'], ['Home', 'July 6'], ['End', 'July 12'], ['PageDown', 'August 12'], ['PageUp', 'July 12']] as const
  for (const [key, name] of steps) {
    await press(key)
    expect(document.activeElement).toBe(day(holder, name))
  }
  expect([title(holder), chosen]).toEqual(['July 2026', []])
  expect(day(holder, 'June 30')?.getAttribute('aria-pressed')).toBe('true')

  await act(async () => day(holder, 'July 12')?.click())
  expect(chosen).toEqual(['2026-07-12'])
})

test('after turning the page the keys go on from the day reached there', async () => {
  const holder = await draw()
  await act(async () => holder.querySelector<HTMLElement>('button[aria-label="Next month"]')?.click())
  expect(holder.querySelectorAll('button[aria-pressed][tabindex="0"]')).toHaveLength(1)
  await act(async () => holder.querySelector<HTMLElement>('button[aria-pressed][tabindex="0"]')?.focus())
  await press('ArrowRight')
  expect(document.activeElement).toBe(day(holder, 'July 31'))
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

test('a day before the first allowed one leaves the way in by keyboard to the nearest allowed day', async () => {
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  stops.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
  await act(async () => root.render(<MonthPicker label="Due" value="2026-04-02" min="2026-06-15" />))
  const stop = holder.querySelector<HTMLElement>('button[aria-pressed][tabindex="0"]')
  expect(stop).toBe(day(holder, 'June 15'))
  await act(async () => stop?.focus())
  await press('PageUp')
  expect(document.activeElement).toBe(stop)
})
