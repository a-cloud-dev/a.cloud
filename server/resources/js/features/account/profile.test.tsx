import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test, vi } from 'vitest'

const me = { id: 7, username: 'anna', displayName: 'Anna Weber', email: 'anna@example.test', isAdmin: true, startPage: 'home', usage: { used: 512 * 1024 * 1024, trashed: 0, quota: 1024 * 1024 * 1024 } }

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null, usePage: () => ({ props: { me }, url: '/account' }), router: { put: () => undefined }, Link: 'a' }))
vi.mock('@/ui/theme', () => ({ useThemePreference: () => 'system', setThemePreference: () => undefined, chooseTheme: () => undefined }))

test('the profile shows the name, the account and the storage in use', async () => {
  const { ProfileView } = await import('./ProfileView')
  const html = renderToStaticMarkup(<ProfileView />)
  expect(html).toContain('Anna Weber')
  expect(html).toContain('anna@example.test')
  expect(html).toContain('anna')
  expect(html).toContain('Administrator')
  expect(html).toContain('data-slot="progress"')
  expect(html).toContain('aria-valuenow="50"')
  expect(html).toContain('537 MB of 1.1 GB used')
})
