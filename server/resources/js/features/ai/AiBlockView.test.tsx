import { expect, test, vi } from 'vitest'
import { renderWithTheme } from '@/ui/iconAudit'
import { AiBlockView } from './AiBlockView'

vi.mock('@inertiajs/react', () => ({
  router: { visit: vi.fn() },
  usePage: () => ({
    url: '/home',
    props: {
      access: {
        zone: { id: 'public', label: 'Public', rank: 10 },
        apps: {},
        plugins: {
          paperless: { state: 'locked', requiredZone: 'vpn', zoneLabel: 'VPN' },
        },
      },
    },
  }),
}))

test('renders entity card with metadata and open button', () => {
  const html = renderWithTheme(
    <AiBlockView
      block={{
        kind: 'entity',
        entityKind: 'issue',
        id: 'PRJ-1',
        title: 'Fix login race condition',
        subtitle: 'PRJ',
        status: 'PRJ-1',
        tone: 'warning',
        href: '/projects/PRJ/issues/PRJ-1',
        meta: [{ label: 'Priority', value: 'P1' }],
        actions: [],
      }}
    />,
  )
  expect(html).toContain('Fix login race condition')
  expect(html).toContain('P1')
})

test('renders visual chart block with export actions', () => {
  const html = renderWithTheme(
    <AiBlockView
      block={{
        kind: 'visual',
        visualKind: 'chart',
        title: 'Revenue Q4',
        chartType: 'bar',
        labels: ['Oct', 'Nov'],
        series: [{ name: 'EUR', values: [12, 18], tone: null }],
        columns: [],
        rows: [],
        diagramSource: null,
        exportable: true,
      }}
    />,
  )
  expect(html).toContain('Revenue Q4')
  expect(html).toContain('<svg')
})
