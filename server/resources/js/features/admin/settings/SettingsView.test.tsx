import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test, vi } from 'vitest'
import type { InstanceSettingsView } from '@/types/api'
import { draftOf, expiryOf, isDirty, toggled } from './model'

vi.mock('@inertiajs/react', () => ({ router: { put: () => undefined, delete: () => undefined, reload: () => undefined }, Link: 'a', usePage: () => ({ props: {}, url: '/admin/settings' }) }))

const SETTINGS: InstanceSettingsView = {
  name: 'Acme Cloud',
  language: 'de',
  startPage: 'home',
  disabledApps: ['calendar'],
  switchableApps: ['calendar', 'chat', 'contacts', 'mail', 'meet'],
  linksEnabled: false,
  linkExpiryDays: 14,
  linkPasswordRequired: true,
  logoVersion: 5,
}

test('the settings page edits name, logo, apps and the sharing policy, and tracks what changed', async () => {
  const { SettingsView } = await import('./SettingsView')
  const html = renderToStaticMarkup(<SettingsView settings={SETTINGS} />)
  expect(html).toContain('Acme Cloud')
  expect(html).toContain('/instance/logo?v=5')
  expect(html).toContain('Allow public links')
  expect(html).not.toContain('Expire new links after')
  expect(html).toContain('Calendar is on')
  expect(html).not.toContain('Wiki is on')

  expect(toggled(['wiki'], 'chat', false)).toEqual(['chat', 'wiki'])
  expect(toggled(['chat', 'wiki'], 'wiki', true)).toEqual(['chat'])
  expect(expiryOf('99999')).toBe(3650)
  expect(expiryOf('abc')).toBe(0)
  expect(isDirty(draftOf(SETTINGS), SETTINGS)).toBe(false)
  expect(isDirty({ ...draftOf(SETTINGS), name: 'Other' }, SETTINGS)).toBe(true)
})
