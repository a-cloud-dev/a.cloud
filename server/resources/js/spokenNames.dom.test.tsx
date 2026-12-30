import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { setLocale } from '@/i18n'
import { watchNames } from './spokenNames'

type Shown = { detail: { page: { props: { language?: string; me: object | null } } } }

const { reload, listeners } = vi.hoisted(() => ({ reload: vi.fn((_: { only: string[] }) => undefined), listeners: new Set<(event: Shown) => void>() }))

vi.mock('@inertiajs/react', () => ({ router: { reload, on: (_: string, listener: (event: Shown) => void) => listeners.add(listener) } }))

const show = (props: Shown['detail']['page']['props']) => listeners.forEach((listener) => listener({ detail: { page: { props } } }))

let stop = () => {}

afterEach(() => stop())

beforeEach(() => {
  localStorage.clear()
  listeners.clear()
  reload.mockClear()
})

test('a German page that came with English names of the apps asks for the German ones, once', () => {
  localStorage.setItem('acloud.locale', 'de')
  stop = watchNames()

  show({ language: 'en', me: {} })
  show({ me: {} })

  expect(reload).toHaveBeenCalledTimes(1)
  expect(reload.mock.calls[0]?.[0].only).toContain('installedApps')
})

test('choosing German in the menu brings the names along, and nobody signed out is asked', () => {
  localStorage.setItem('acloud.locale', 'en')
  stop = watchNames()
  show({ language: 'en', me: null })
  setLocale('de')
  expect(reload).not.toHaveBeenCalled()

  setLocale('en')
  show({ me: {} })
  setLocale('de')
  expect(reload).toHaveBeenCalledTimes(1)
})
