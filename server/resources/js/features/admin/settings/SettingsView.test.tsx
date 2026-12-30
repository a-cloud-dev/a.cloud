import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test, vi } from 'vitest'
import type { InstanceSettingsView } from '@/types/api'
import { expiryOf } from './model'
import { SettingsView } from './SettingsView'

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()), Head: () => null,
  usePage: () => ({ props: { me: { showsPosition: true }, passwordMinLength: 16 }, url: '/admin' }),
}))

const SETTINGS: InstanceSettingsView = {
  name: 'Acme Cloud',
  language: 'de',
  startPage: 'home',
  linksEnabled: false,
  linkExpiryDays: 14,
  linkPasswordRequired: true,
  nextcloudClients: true,
  ownPosition: false,
  logoVersion: 5,
}

test('the settings page edits name, logo and the sharing policy', () => {
  const html = renderToStaticMarkup(<SettingsView settings={SETTINGS} />)
  expect(html).toContain('Acme Cloud')
  expect(html).toContain('/instance/logo?v=5')
  expect(html).toContain('Allow public links')
  expect(html).not.toContain('Expire new links after')

  expect(expiryOf('99999')).toBe(3650)
  expect(expiryOf('abc')).toBe(0)
})
