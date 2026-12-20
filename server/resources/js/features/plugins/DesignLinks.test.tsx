import { expect, test, vi } from 'vitest'
import type { AccessContextView, SearchAnswer, SearchHit } from '@/types/api'
import { renderWithTheme } from '@/ui/iconAudit'
import { DesignLinks } from './DesignLinks'
import { designDestinationAvailable, designDestinationSearch, designIssueComment, designIssueHref, designLinkPath, designTargets, designWikiEditor } from './designLinks'

vi.mock('@inertiajs/react', () => ({
  Link: 'a',
  router: { visit: vi.fn() },
  usePage: () => ({ props: { locale: 'en' } }),
}))

vi.mock('@/http/client', () => ({ call: vi.fn() }))

const target = (kind: SearchHit['kind'], id: number, open: string): SearchHit => ({
  kind, id, open, title: 'Review', path: '', snippet: null, authorId: null,
  authorName: null, modifiedAt: 0, score: 0, container: null,
})

test('the design editor exposes an explicit link workflow', () => {
  const html = renderWithTheme(<DesignLinks file={{ id: 21 }} dirty={false} />)
  expect(html).toContain('Design link')
  expect(html).not.toContain('Post link as comment')
})

test('creates an authenticated stable design link without filename or public token', () => {
  const path = designLinkPath(21)
  expect(path).toBe('/files/21/edit/design')
  expect(designIssueComment(21, 'https://cloud.example', 'Open design')).toEqual({
    body: {
      type: 'doc',
      content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Open design', marks: [{ type: 'link', attrs: { href: 'https://cloud.example/files/21/edit/design' } }] }] }],
    },
  })
  expect(designWikiEditor(4, 21)).toBe('/wiki/pages/4/edit?designLink=21')
})

test('rejects a locked or disabled destination and unrelated search hits', () => {
  const access: AccessContextView = {
    zone: { id: 'public', label: 'Public', rank: 0 },
    apps: { wiki: { state: 'locked', requiredZone: 'vpn', zoneLabel: 'VPN' } },
    plugins: {},
  }
  expect(designDestinationAvailable('wiki', [], access)).toBe(false)
  expect(designDestinationAvailable('issue', ['projects'], access)).toBe(false)
  expect(designDestinationAvailable('issue', [], access)).toBe(true)
  expect(new URL(designDestinationSearch('wiki', '  Review  '), 'https://cloud.example').searchParams.get('kinds')).toBe('wiki')
  const good = target('issue', 7, '/projects/DESIGN/issues/DESIGN-7')
  const groups = [{ kind: 'issue', hits: [good, target('file', 17, '/files/17'), target('issue', 0, '/projects/X/issues/X-1')], total: 3, approximate: false }] satisfies SearchAnswer['groups']
  const answer = { files: [], people: [], events: [], pages: [], late: [], groups, facets: { kinds: [], people: [], dates: [] }, parsed: [], semantic: false, reranked: false, tookMs: 1, nextCursor: null }
  expect(designTargets(answer, 'issue')).toEqual([good])
  expect(designIssueHref(good)).toBe(good.open)
  expect(designIssueHref(target('issue', 17, '//unrelated.example/projects/DESIGN/issues/DESIGN-7'))).toBeUndefined()
})
