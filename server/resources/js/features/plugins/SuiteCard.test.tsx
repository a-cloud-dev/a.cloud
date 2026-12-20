import { expect, test, vi } from 'vitest'
import type { PluginCatalogItemView } from '@/types/api'
import { renderWithTheme } from '@/ui/iconAudit'
import { CatalogCard } from './CatalogCard'
import { PluginDetails } from './PluginDetails'
import { pluginDescription, pluginDetailsUrl, pluginFromUrl, releaseNotes } from './pluginShowcase'
import { SuiteCard } from './SuiteCard'

vi.mock('@inertiajs/react', () => ({
  Link: ({ href, children }: { href: string; children: React.ReactNode }) => <a href={href}>{children}</a>,
  router: { visit: vi.fn(), reload: vi.fn() },
  usePage: () => ({ url: '/app-store', props: { locale: 'en' } }),
}))

const samplePlugin: PluginCatalogItemView = {
  id: 'projects',
  name: 'Projects',
  version: '1.0.0',
  description: 'Boards, sprints, roadmaps, reports and plugin-extensible automations',
  category: 'engineering',
  runtime: 'builtin',
  iconUrl: '/suite-plugins/projects/assets/icon.svg',
  screenshots: ['/suite-plugins/projects/docs/board.webp', '/suite-plugins/projects/docs/roadmap.webp'],
  videoUrl: '/suite-plugins/projects/docs/demo.mp4',
  readmeUrl: '/suite-plugins/projects/README.md',
  homeUrl: '/projects',
  author: 'a-cloud-dev/plugins',
  registryId: null,
  minZone: 'public',
  dependsOn: [],
  scopes: [],
  httpHosts: [],
  installed: true,
  enabled: true,
  installedVersion: '1.0.0',
  builtin: true,
  hasUpdate: false,
  status: 'active',
  lastError: null,
  configFields: [],
  slots: [],
}

test('renders first-party plugin card with hero screenshot, video badge, and details action', () => {
  const html = renderWithTheme(
    <SuiteCard
      item={samplePlugin}
      busy={false}
      onToggle={vi.fn()}
      onConfigure={vi.fn()}
      onRemove={vi.fn()}
      onPreview={vi.fn()}
    />,
  )

  expect(html).toContain('Projects')
  expect(html).toContain('v1.0.0')
  expect(html).toContain('First-party plugin')
  expect(html).toContain('role="switch"')
  expect(html).toContain('/suite-plugins/projects/assets/icon.svg')
  expect(html).toContain('/suite-plugins/projects/docs/board.webp')
  expect(html).toContain('href="/projects"')
})

test('renders real screenshot and video entries in a shareable plugin detail view', () => {
  const overview = renderWithTheme(
    <PluginDetails item={samplePlugin} backHref="/app-store" busy={false} canInstall={false} onInstall={vi.fn()} />,
  )
  expect(overview).toContain('Projects')
  expect(overview).toContain('1 / 2')
  expect(overview).toContain('/suite-plugins/projects/docs/board.webp')
  expect(overview).toContain('Demo video')
  expect(overview).toContain('href="/app-store"')
  expect(overview).toContain('href="/projects"')

  const video = renderWithTheme(
    <PluginDetails item={{ ...samplePlugin, screenshots: [] }} backHref="/app-store" busy={false} canInstall={false} onInstall={vi.fn()} />,
  )
  expect(video).toContain('<video')
  expect(video).toContain('/suite-plugins/projects/docs/demo.mp4')
})

test('localizes details and release entries, with sensible fallback', () => {
  const description = { en: 'Track issues', de: 'Tickets verfolgen' }
  const translations = { en: ['Track issues'], de: ['Tickets verfolgen'] }
  expect(pluginDescription({ ...samplePlugin, descriptions: description }, 'de-DE')).toBe('Tickets verfolgen')
  expect(pluginDescription({ ...samplePlugin, descriptions: { 'de-DE': 'Tickets verfolgen', en: 'Track issues' } }, 'de')).toBe('Tickets verfolgen')
  expect(pluginDescription({ ...samplePlugin, descriptions: description }, 'fr')).toBe('Track issues')
  expect(pluginDescription(samplePlugin, 'de')).toBe(samplePlugin.description)
  expect(releaseNotes(translations, 'de-AT')).toEqual(translations.de)
})

test('keeps app links unambiguous across registry and first-party packages', () => {
  const registry = { ...samplePlugin, builtin: false, registryId: 'legacy' }
  const url = pluginDetailsUrl('/app-store?view=installed', samplePlugin)
  expect(pluginFromUrl(url, [registry, samplePlugin], []).item).toBe(samplePlugin)
  expect(pluginFromUrl(pluginDetailsUrl('/app-store', registry), [samplePlugin], [registry]).item).toBe(registry)
  expect(pluginFromUrl('/app-store?app=missing', [samplePlugin], []).requested).toBe(true)
})

test('keeps the original project workspace and previous collections accessible on one card', () => {
  const html = renderWithTheme(
    <SuiteCard
      item={samplePlugin}
      collection={{ ...samplePlugin, builtin: false }}
      busy={false}
      onToggle={vi.fn()}
      onConfigure={vi.fn()}
      onRemove={vi.fn()}
      onPreview={vi.fn()}
    />,
  )
  expect(html).toContain('href="/projects"')
  expect(html).toContain('href="/apps/projects/collections"')
  expect(html.match(/role="switch"/g)).toHaveLength(1)
})

test('offers Install for a catalog-only native app, without an Open link', () => {
  const html = renderWithTheme(
    <CatalogCard
      item={{ ...samplePlugin, installed: false, enabled: false, installedVersion: null }}
      busy={false}
      onInstall={vi.fn()}
      onPreview={vi.fn()}
    />,
  )
  expect(html).toContain('Install')
  expect(html).toContain('By a-cloud-dev/plugins')
  expect(html).not.toContain('href="/projects"')
})

test('keeps the enable switch but no Open or collections link when a native app is disabled', () => {
  const html = renderWithTheme(
    <SuiteCard
      item={{ ...samplePlugin, enabled: false }}
      collection={{ ...samplePlugin, builtin: false }}
      busy={false}
      onToggle={vi.fn()}
      onConfigure={vi.fn()}
      onRemove={vi.fn()}
      onPreview={vi.fn()}
    />,
  )
  expect(html).toContain('role="switch"')
  expect(html).toContain('aria-checked="false"')
  expect(html).not.toContain('href="/projects"')
  expect(html).not.toContain('href="/apps/projects/collections"')
})
