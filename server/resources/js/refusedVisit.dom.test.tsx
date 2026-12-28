import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { router } from '@inertiajs/react'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { setLocale } from '@/i18n'
import { SnackbarHost } from '@/ui/Snackbar'
import { dismissSnackbar } from '@/ui/dom/snackbar'
import { plainVisit, tellRefusal, type Underway } from './refusedVisit'

const CALENDAR = '/apps/calendar?day=2026-12-27'
const shown = { product: 'a.cloud', installedApps: [{ id: 'calendar', name: 'Kalender' }] }
const visit = (address: string, method: 'get' | 'post' = 'get'): Underway => ({ url: new URL(address, window.location.href), method, preserveState: true })
const refused = (url: string, busy?: boolean) => ({ status: 503, data: { component: 'Error', url, props: { error: { status: 503, busy } } } })

const told = () => document.querySelector('[data-sonner-toast]')?.textContent ?? ''
const button = () => [...document.querySelectorAll<HTMLButtonElement>('[data-sonner-toast] button')].find(({ textContent }) => textContent === 'Erneut versuchen')
let root: Root

async function refuse(...told: Parameters<typeof tellRefusal>) {
  await act(() => tellRefusal(...told))
  await act(() => new Promise((done) => setTimeout(done, 50)))
}

beforeEach(async () => {
  document.body.innerHTML = ''
  root = createRoot(document.body.appendChild(document.createElement('div')))
  await act(async () => {
    setLocale('de')
    root.render(<SnackbarHost />)
    await import('@/ui/shadcn/sonner')
  })
})

afterEach(async () => {
  dismissSnackbar()
  await act(async () => root.unmount())
  setLocale('en')
  vi.restoreAllMocks()
})

test('a click that finds no room is told by the name of the app and asked once more only when wanted', async () => {
  const again = vi.spyOn(router, 'visit').mockImplementation(() => undefined)
  const forget = vi.spyOn(router, 'flushAll')
  await refuse(refused(CALENDAR, true), [visit(CALENDAR)], shown)

  expect(told()).toContain('Kalender ist gerade ausgelastet.')
  expect(again).not.toHaveBeenCalled()
  await act(async () => button()?.click())

  expect(forget).toHaveBeenCalledBefore(again)
  expect(again).toHaveBeenCalledOnce()
  expect(String(again.mock.calls[0]?.[0])).toMatch(/\/apps\/calendar\?day=2026-12-27$/)
  expect(again.mock.calls[0]?.[1]).toMatchObject({ method: 'get', preserveState: true })
})

test('something broken keeps its words and may be asked for again', async () => {
  await refuse(refused('/files'), [visit('/files')], shown)

  expect(told()).toContain('Etwas ist schiefgelaufen. Bitte versuche es noch einmal.')
  expect(button()).toBeDefined()
})

test('a change is never offered again, because it may have happened', async () => {
  await refuse(refused('/apps/calendar', true), [visit('/apps/calendar', 'post')], shown)

  expect(told()).toContain('Kalender ist gerade ausgelastet.')
  expect(button()).toBeUndefined()
})

test('only the visit that was refused is asked again', () => {
  const [opened, saved, looked] = [visit(CALENDAR), visit('/apps/notes/3', 'post'), visit('/files')]

  expect(plainVisit([opened, saved, looked], CALENDAR)).toBe(opened)
  expect(plainVisit([saved], '/apps/notes')).toBeUndefined()
  expect(plainVisit([saved, looked], undefined)).toBeUndefined()
  expect(plainVisit([looked], undefined)).toBe(looked)
})
