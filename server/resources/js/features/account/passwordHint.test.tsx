import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test, vi } from 'vitest'
import { PasswordCard } from './PasswordCard'

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  usePage: () => ({ props: { passwordMinLength: 16 }, url: '/account/security' }),
}))

test('the change of a password names the length the server asks for', () => {
  expect(renderToStaticMarkup(<PasswordCard />)).toContain('At least 16 characters')
})
