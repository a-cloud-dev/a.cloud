import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test, vi } from 'vitest'
import type { PluginSlotView } from '@/types/api'
import { SlotContent } from './SlotContent'

vi.mock('@inertiajs/react', () => ({
  router: { visit: vi.fn() },
  usePage: () => ({ url: '/files', props: { locale: 'en' } }),
}))

const slot: PluginSlotView = {
  pluginId: 'old',
  pluginVersion: '1.0.0',
  id: 'main',
  target: 'app.main',
  mode: 'unsupported',
  entry: 'assets/worker.js',
  title: 'Old',
  access: { state: 'available' },
}

test('a slot of a removed kind says so and loads nothing of the plugin', () => {
  const html = renderToStaticMarkup(<SlotContent slot={slot} context={{}} />)
  expect(html).toContain('not supported')
  expect(html).not.toContain('plugin-assets')
  expect(html).not.toContain('<iframe')
})
