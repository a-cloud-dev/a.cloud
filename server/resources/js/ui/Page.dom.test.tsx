import { act } from 'react'
import { createInertiaApp } from '@inertiajs/react'
import { expect, test, vi } from 'vitest'
import { Page } from './Page'

vi.unmock('@inertiajs/react')

test.each([
  { names: { title: 'System health' }, tab: 'System health' },
  { names: { title: 'System health', tab: 'Health' }, tab: 'Health' },
  { names: { tab: 'Notes' }, tab: 'Notes' },
])('the browser tab is named by the page: $names', async ({ names, tab }) => {
  document.body.innerHTML = '<div id="app"></div>'
  await act(async () => {
    await createInertiaApp({
      progress: false,
      page: { component: 'Test', url: '/', version: null, props: { errors: {} }, flash: {}, rescuedProps: [], rememberedState: {} },
      resolve: () => () => <Page {...names}>Body</Page>,
    })
  })
  await vi.waitFor(() => expect(document.title).toBe(tab))
})
