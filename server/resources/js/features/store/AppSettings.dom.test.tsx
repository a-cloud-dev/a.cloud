import { act } from 'react'
import { beforeEach, expect, test } from 'vitest'
import type { AdminSettingView, StoreCardView } from '@/types/api'
import { answerErrors, answerWith, draw, startPage } from '@/test-page'
import { AppSettings } from './AppSettings'
import { AppTile } from './AppTile'

beforeEach(startPage)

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

const submit = (holder: Element) =>
  act(async () => {
    holder.querySelector('form')?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
    await new Promise<void>((done) => setTimeout(done, 20))
  })

test('every kind has its field with name, hint and example, and no name of the code', async () => {
  const holder = await draw(<AppSettings id="harbour" settings={settings} />)

  expect(holder.textContent).toContain('Harbour (required)')
  expect(holder.textContent).toContain('Tides are shown for this place. For example Hamburg')
  expect(holder.querySelectorAll('[data-slot="field"] input')).toHaveLength(2)
  expect(holder.querySelector('[role="switch"]')?.getAttribute('aria-checked')).toBe('true')
  expect(holder.textContent).toContain('Metres')
  expect(holder.textContent).not.toMatch(/\bunit\b/)
})

test('saving sends only what changed or is still needed, then nothing is left to save', async () => {
  const seen = answerWith(() => answerErrors({}))
  const holder = await draw(<AppSettings id="harbour" settings={settings} />)
  const [place, days] = holder.querySelectorAll('input')
  await type(place, 'Bremen')
  await type(days, '14')
  await submit(holder)

  expect(seen).toHaveLength(1)
  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/admin/plugins/harbour/component-settings') })
  expect(seen[0]?.data).toEqual({ values: { place: 'Bremen', days: '14' } })
  expect(days?.value).toBe('7')
})

test('an error stands at its field', async () => {
  answerWith(() => answerErrors({ days: 'number' }))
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
  const card: StoreCardView = { id: 'harbour', name: 'Tides', summary: 'Shows tides', category: '', version: '1.0.0', iconUrl: null, screenshot: null, state: 'installed', isOff: false, openUrl: '/apps/harbour', needs: ['Harbour'], needsUpdate: false, cannotStart: false, needsCloud: null, mustChooseSource: false }
  const holder = await draw(<AppTile card={card} />)

  expect(holder.textContent).toContain('Tides still needs: Harbour')
  expect(holder.querySelector('[data-slot="warning-sign"] svg')).not.toBeNull()
  expect(holder.querySelector('a[href="/admin/apps/harbour?tab=settings"]')?.getAttribute('aria-label')).toBe('Enter now: Tides')
})

test('an app that needs nothing shows its summary without a warning sign', async () => {
  const card: StoreCardView = { id: 'harbour', name: 'Tides', summary: 'Shows tides', category: '', version: '1.0.0', iconUrl: null, screenshot: null, state: 'installed', isOff: false, openUrl: '/apps/harbour', needs: [], needsUpdate: false, cannotStart: false, needsCloud: null, mustChooseSource: false }
  const holder = await draw(<AppTile card={card} />)

  expect(holder.textContent).toContain('Shows tides')
  expect(holder.querySelector('[data-slot="warning-sign"]')).toBeNull()
})

test('an app that no longer fits says so and does not offer to open', async () => {
  const card: StoreCardView = { id: 'harbour', name: 'Tides', summary: 'Shows tides', category: '', version: '1.0.0', iconUrl: null, screenshot: null, state: 'installed', isOff: false, openUrl: '/apps/harbour', needs: [], needsUpdate: true, cannotStart: false, needsCloud: null, mustChooseSource: false }
  const holder = await draw(<AppTile card={card} />)

  expect(holder.textContent).toContain('Does not run until it is updated. Its data is kept.')
  expect(holder.querySelector('a[href="/apps/harbour"]')).toBeNull()
})

test('an app that could not be started says so and offers to try again', async () => {
  const card: StoreCardView = { id: 'harbour', name: 'Tides', summary: 'Shows tides', category: '', version: '1.0.0', iconUrl: null, screenshot: null, state: 'installed', isOff: false, openUrl: '/apps/harbour', needs: [], needsUpdate: false, cannotStart: true, needsCloud: null, mustChooseSource: false }
  const holder = await draw(<AppTile card={card} />)

  expect(holder.textContent).toContain('This app could not be started here. Its data is kept.')
  expect(holder.textContent).not.toContain('updated')
  expect(holder.querySelector('a[href="/apps/harbour"]')).toBeNull()
  expect(holder.querySelector('a[href="/store/apps/harbour?install=true"]')?.getAttribute('aria-label')).toBe('Try again: Tides')
})

test('an app made for a newer a.cloud says which one and offers no button', async () => {
  const card: StoreCardView = { id: 'harbour', name: 'Tides', summary: 'Shows tides', category: '', version: '2.0.0', iconUrl: null, screenshot: null, state: 'available', isOff: false, openUrl: null, needs: [], needsUpdate: false, cannotStart: false, needsCloud: '0.9.0', mustChooseSource: false }
  const holder = await draw(<AppTile card={card} />)

  expect(holder.textContent).toContain('Needs a.cloud 0.9.0. Update a.cloud first.')
  expect(holder.querySelector('a[href*="install"]')).toBeNull()
})

test('an installed app opens as before when only its newer version needs a newer a.cloud', async () => {
  const card: StoreCardView = { id: 'harbour', name: 'Tides', summary: 'Shows tides', category: '', version: '2.0.0', iconUrl: null, screenshot: null, state: 'installed', isOff: false, openUrl: '/apps/harbour', needs: [], needsUpdate: false, cannotStart: false, needsCloud: '0.9.0', mustChooseSource: false }
  const holder = await draw(<AppTile card={card} />)

  expect(holder.textContent).toContain('Shows tides')
  expect(holder.querySelector('a[href="/apps/harbour"]')).not.toBeNull()
})
