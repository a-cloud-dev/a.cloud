import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test, vi } from 'vitest'
import { InviteForm } from './InviteForm'
import { SetupForm } from './SetupForm'

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()), Head: () => null,
  usePage: () => ({ props: { product: 'a.cloud', passwordMinLength: 16 }, url: '/setup' }),
}))

test('setup and invitation name the length the server asks for', () => {
  const setup = renderToStaticMarkup(<SetupForm />)
  const invite = renderToStaticMarkup(<InviteForm token="t" invite={{ email: 'new@example.test', displayName: 'New', expiresAt: 1_800_000_000 }} />)

  expect(setup).toContain('At least 16 characters')
  expect(invite).toContain('At least 16 characters')
  expect(invite).toContain('minLength="16"')
})
