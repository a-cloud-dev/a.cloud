import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it, vi } from 'vitest'
import { OwnKeys } from './OwnKeys'

vi.mock('@inertiajs/react', () => ({ router: {}, usePage: () => ({ props: { locale: 'en' } }) }))

const made = { tenant: 'default', name: 'letters', label: 'Signs your letters', public: 'PUBLICHALF', createdAt: 1_700_000_000 }

describe('OwnKeys', () => {
  it('shows the public half, the date and a way to delete', () => {
    const page = renderToStaticMarkup(<OwnKeys id="mail" keys={[made]} />)

    expect(page).toContain('Signs your letters')
    expect(page).toContain('PUBLICHALF')
    expect(page).toContain('2023')
    expect(page).toContain('Delete: Signs your letters')
  })
})
