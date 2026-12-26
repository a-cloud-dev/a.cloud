import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import type { AdminSettingView, StoreCardView } from '@/types/api'
import { AppSettings } from './AppSettings'
import { AppTile } from './AppTile'

const put = vi.hoisted(() => vi.fn())

vi.mock('@inertiajs/react', async (original) => {
  const real = await original<typeof import('@inertiajs/react')>()
  return { ...real, router: { ...real.router, put } }
})

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []

afterEach(() => {
  stops.splice(0).forEach((stop) => stop())
  put.mockReset()
})

async function draw(element: React.ReactElement) {
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  await act(async () => root.render(element))
  stops.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
  return holder
}

const base = { hint: null, example: null, required: false, isMissing: false, choices: [] }

const settings: AdminSettingView[] = [
  { ...base, name: 'place', label: 'Harbour', kind: 'text', value: null, required: true, isMissing: true, hint: 'Tides are shown for this place.', example: 'Hamburg' },
  { ...base, name: 'days', label: 'Days ahead', kind: 'number', value: 7 },
  { ...base, name: 'moon', label: 'Show the moon', kind: 'switch', value: true },
  { ...base, name: 'unit', label: 'Heights in', kind: 'choice', value: 'metre', choices: [{ value: 'metre', label: 'Metres' }, { value: 'foot', label: 'Feet' }] },
]

async function type(input: HTMLInputElement | null | undefined, value: string) {
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set
  await act(async () => {
    if (input) setter?.call(input, value)
    input?.dispatchEvent(new Event('input', { bubbles: true }))
  })
}

const submit = (holder: Element) => act(async () => void holder.querySelector('form')?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })))

test('every kind has its field with name, hint and example, and no name of the code', async () => {
  const holder = await draw(<AppSettings id="harbour" settings={settings} />)

  expect(holder.textContent).toContain('Harbour (required)')
  expect(holder.textContent).toContain('Tides are shown for this place. For example Hamburg')
  expect(holder.querySelectorAll('[data-slot="field"] input')).toHaveLength(2)
  expect(holder.querySelector('[role="switch"]')?.getAttribute('aria-checked')).toBe('true')
  expect(holder.textContent).toContain('Metres')
  expect(holder.textContent).not.toMatch(/\bunit\b/)
})

test('saving sends only what changed or is still needed', async () => {
  const holder = await draw(<AppSettings id="harbour" settings={settings} />)
  const [place, days] = holder.querySelectorAll('input')
  await type(place, 'Bremen')
  await type(days, '14')
  await submit(holder)

  expect(put.mock.calls[0]?.slice(0, 2)).toEqual(['/admin/plugins/harbour/component-settings', { values: { place: 'Bremen', days: '14' } }])
})

test('an error stands at its field', async () => {
  put.mockImplementation((_url: string, _data: object, options: { onError: (errors: Record<string, string>) => void }) => options.onError({ days: 'number' }))
  const holder = await draw(<AppSettings id="harbour" settings={settings} />)
  const days = holder.querySelectorAll('input')[1]
  await type(days, 'many')
  await submit(holder)

  const note = document.getElementById(days?.getAttribute('aria-describedby') ?? '')
  expect(note?.textContent).toBe('Enter a whole number.')
  expect(days?.getAttribute('aria-invalid')).toBe('true')
  expect(days?.value).toBe('many')
})

test('with nothing to save the button rests', async () => {
  const holder = await draw(<AppSettings id="harbour" settings={settings.slice(1)} />)

  expect(holder.querySelector('button[type="submit"]')?.hasAttribute('disabled')).toBe(true)
})

test('an installed app in the list names what it needs and leads there', async () => {
  const card: StoreCardView = { id: 'harbour', name: 'Tides', summary: 'Shows tides', category: '', version: '1.0.0', iconUrl: null, screenshot: null, state: 'installed', isOff: false, openUrl: '/apps/harbour', needs: ['Harbour'], needsUpdate: false }
  const holder = await draw(<AppTile card={card} />)

  expect(holder.textContent).toContain('Tides still needs: Harbour')
  expect(holder.querySelector('[data-slot="warning-sign"] svg')).not.toBeNull()
  expect(holder.querySelector('a[href="/admin/apps/harbour?tab=settings"]')?.getAttribute('aria-label')).toBe('Enter now: Tides')
})

test('an app that needs nothing shows its summary without a warning sign', async () => {
  const card: StoreCardView = { id: 'harbour', name: 'Tides', summary: 'Shows tides', category: '', version: '1.0.0', iconUrl: null, screenshot: null, state: 'installed', isOff: false, openUrl: '/apps/harbour', needs: [], needsUpdate: false }
  const holder = await draw(<AppTile card={card} />)

  expect(holder.textContent).toContain('Shows tides')
  expect(holder.querySelector('[data-slot="warning-sign"]')).toBeNull()
})

test('an app that no longer fits says so and does not offer to open', async () => {
  const card: StoreCardView = { id: 'harbour', name: 'Tides', summary: 'Shows tides', category: '', version: '1.0.0', iconUrl: null, screenshot: null, state: 'installed', isOff: false, openUrl: '/apps/harbour', needs: [], needsUpdate: true }
  const holder = await draw(<AppTile card={card} />)

  expect(holder.textContent).toContain('Does not run until it is updated. Its data is kept.')
  expect(holder.querySelector('a[href="/apps/harbour"]')).toBeNull()
})
