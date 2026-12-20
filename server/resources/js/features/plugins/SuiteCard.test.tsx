import { expect, test, vi } from 'vitest'
import type { PluginCatalogItemView } from '@/types/api'
import { renderWithTheme } from '@/ui/iconAudit'
import { CatalogCard } from './CatalogCard'
import { PluginPreviewDialog } from './PluginPreviewDialog'
import { SuiteCard } from './SuiteCard'

vi.mock('@inertiajs/react', () => ({
  Link: ({ href, children }: { href: string; children: React.ReactNode }) => <a href={href}>{children}</a>,
  router: { visit: vi.fn(), reload: vi.fn() },
  usePage: () => ({ url: '/app-store', props: { locale: 'en' } }),
}))

vi.mock('@/ui/Dialog', () => ({
  Dialog: ({
    title,
    description,
    children,
    actions,
  }: {
    title: string
    description?: string
    children?: React.ReactNode
    actions?: React.ReactNode
  }) => (
    <div>
      <h2>{title}</h2>
      {description ? <p>{description}</p> : null}
      {children}
      {actions}
    </div>
  ),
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

test('renders first-party plugin card with hero screenshot, video badge, and preview action', () => {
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

test('switches between screenshot gallery, demo video, and README in PluginPreviewDialog', () => {
  const videoOnly: PluginCatalogItemView = { ...samplePlugin, screenshots: [] }
  const readmeOnly: PluginCatalogItemView = { ...samplePlugin, screenshots: [], videoUrl: null }

  const galleryHtml = renderWithTheme(
    <PluginPreviewDialog
      item={samplePlugin}
      readme={'# Projects\n\nIntegrated boards and sprints.'}
      readmeLoading={false}
      readmeFailed={false}
      onClose={vi.fn()}
    />,
  )
  expect(galleryHtml).toContain('Projects')
  expect(galleryHtml).toContain('1 / 2')
  expect(galleryHtml).toContain('/suite-plugins/projects/docs/board.webp')

  const videoHtml = renderWithTheme(
    <PluginPreviewDialog
      item={videoOnly}
      readme={null}
      readmeLoading={false}
      readmeFailed={false}
      onClose={vi.fn()}
    />,
  )
  expect(videoHtml).toContain('<video')
  expect(videoHtml).toContain('/suite-plugins/projects/docs/demo.mp4')

  const readmeHtml = renderWithTheme(
    <PluginPreviewDialog
      item={readmeOnly}
      readme={'# Projects\n\nIntegrated boards and sprints.'}
      readmeLoading={false}
      readmeFailed={false}
      onClose={vi.fn()}
    />,
  )
  expect(readmeHtml).toContain('Integrated boards and sprints.')
  expect(readmeHtml).toContain('href="/projects"')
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
