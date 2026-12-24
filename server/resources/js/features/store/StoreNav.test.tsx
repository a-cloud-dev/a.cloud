import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test, vi } from 'vitest'
import { StoreNav } from './StoreNav'

const page = vi.hoisted((): { categories: string[] } => ({ categories: [] }))

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  usePage: () => ({ url: '/store', props: { view: { section: 'discover', updates: 0, categories: page.categories } } }),
}))

test('a store without apps names no categories', () => {
  page.categories = []

  expect(renderToStaticMarkup(<StoreNav />)).not.toContain('Categories')
})

test('a store with apps lists their categories', () => {
  page.categories = ['productivity']

  const html = renderToStaticMarkup(<StoreNav />)

  expect(html).toContain('Categories')
  expect(html).toContain('category=productivity')
})
