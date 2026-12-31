import { act, type ReactNode } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { AdminServerView, AdminSettingView, StorePermissionView } from '@/types/api'
import { loadLocale, setLocale } from '@/i18n'
import { AppKeys } from './AppKeys'
import { AppServers } from './AppServers'
import { ManagedApp } from './ManagedApp'
import { ManagedSettings } from './ManagedSettings'
import { toldBeside } from './managed'
import { OwnKeys } from './OwnKeys'
import { PermissionList } from './PermissionList'
import { TurnedOff } from './TurnedOff'

vi.mock('@inertiajs/react', () => ({ router: {}, Link: 'a', Form: 'form', usePage: () => ({ props: {} }) }))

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
  setLocale('en')
})

const show = (node: ReactNode) => act(async () => root.render(node))
const text = () => document.body.textContent ?? ''
const controls = () => document.querySelectorAll('button, input, select, textarea').length

const setting = (more: Partial<AdminSettingView>): AdminSettingView => ({ name: 'days', label: 'Days ahead', kind: 'number', hint: null, example: null, required: false, value: 14, choices: [], isMissing: false, ...more })

test('the settings of a managed app are words and no fields', async () => {
  await show(<ManagedSettings settings={[setting({}), setting({ name: 'moon', label: 'Moon', kind: 'switch', value: false }), setting({ name: 'unit', label: 'Heights in', kind: 'choice', value: 'ft', choices: [{ value: 'ft', label: 'Feet' }] }), setting({ name: 'place', label: 'Place', kind: 'text', value: null })]} />)

  expect(text()).toContain('Days ahead14')
  expect(text()).toContain('MoonOff')
  expect(text()).toContain('Heights inFeet')
  expect(text()).toContain('PlaceNot set')
  expect(controls()).toBe(0)
})

test('servers, keys and what was turned off offer nothing to change', async () => {
  const server: AdminServerView = { host: 'mail.example.org', port: 993, inNetwork: false, hasOwnAuthority: false, addresses: ['192.0.2.4'], reach: 'own-network' }
  await show(
    <>
      <AppKeys id="mail" secrets={[{ name: 'token', label: 'Token', sentTo: 'mail.example.org', isSigning: false }]} hosts={['mail.example.org']} readOnly />
      <OwnKeys id="mail" keys={[{ tenant: '', name: 'dkim', label: 'Signature', public: 'abc', createdAt: 1 }]} readOnly />
      <AppServers id="mail" needs={[{ name: 'incoming', why: 'Fetches mail', many: true, entries: [server] }]} readOnly />
      <TurnedOff id="mail" app="Mail" entries={[{ refusal: { kind: 'permission', subject: 'config', object: '' }, name: 'Read its settings' }]} readOnly />
    </>,
  )

  expect(text()).toContain('mail.example.org')
  const names = [...document.querySelectorAll('button')].map((button) => button.getAttribute('aria-label') ?? button.textContent)
  expect(names.filter((name) => !name?.includes('Copy'))).toEqual([])
})

test('an app whose only permission was withdrawn is not said to need none', async () => {
  const entry = { permission: { capability: 'config', resource: null }, title: 'Read its settings', hint: '', isNew: false, isTurnedOff: true } as StorePermissionView
  await show(<PermissionList entries={[entry]} />)
  expect(text()).toBe('All permissions of this app are turned off.')

  await show(<PermissionList entries={[]} />)
  expect(text()).toBe('This app needs no permissions.')
})

test('what was withdrawn is told once', () => {
  const withdrawn = { refusal: { kind: 'permission' as const, subject: 'config', object: '' }, name: 'Read its settings' }
  const other = { refusal: { kind: 'event' as const, subject: 'files', object: 'changed' }, name: 'Hears of files' }
  const stop = { by: 'Anna', at: 1_798_700_000, what: 'config', isWholeApp: false, why: 'reads too much' }

  expect(toldBeside(stop, [withdrawn, other])).toEqual([other])
  expect(toldBeside({ ...stop, what: 'files changed' }, [withdrawn, other])).toEqual([withdrawn])
  expect(toldBeside({ ...stop, isWholeApp: true, what: 'app' }, [withdrawn])).toEqual([withdrawn])
  expect(toldBeside(null, [withdrawn])).toEqual([withdrawn])
})

test.each([
  ['en', 'Managed by terraform-prod', 'Read its settings, by Anna on'],
  ['de', 'Verwaltet von terraform-prod', 'Read its settings, von Anna am'],
] as const)('in %s a managed app names its manager and what was withdrawn', async (locale, by, withdrawn) => {
  await loadLocale(locale)
  setLocale(locale)
  const turnedOff = [{ refusal: { kind: 'permission' as const, subject: 'config', object: '' }, name: 'Read its settings' }]
  const stop = { by: 'Anna', at: 1_798_700_000, what: 'config', isWholeApp: false, why: 'reads too much' }
  await show(<ManagedApp app={{ id: 'mail', name: 'Mail', turnedOff }} management={{ managed: { manager: 'terraform-prod', set: 'main', since: 1, lastSeenAt: null, hasKey: true }, stop, ended: [] }} />)

  expect(text()).toContain(by)
  expect(text()).toContain(withdrawn)
})
