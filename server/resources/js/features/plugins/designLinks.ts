import type { AccessContextView, CommentRequest, SearchAnswer, SearchHit } from '@/types/api'
import { urls, withQuery } from '@/http/url'
import { accessStateFor } from '@/ui/useAccess'

export type DesignDestination = 'wiki' | 'issue'

function validId(id: number): boolean {
  return Number.isSafeInteger(id) && id > 0
}

export const designLinkPath = urls.designEditor

export function designDestinationAvailable(kind: DesignDestination, disabled: readonly string[], access?: AccessContextView): boolean {
  const app = kind === 'issue' ? 'projects' : 'wiki'
  return !disabled.includes(app) && accessStateFor(access, app).allowed
}

export function designDestinationSearch(kind: DesignDestination, query: string): string {
  return withQuery('/search/full', { q: query.trim(), kinds: kind, limit: 12 })
}

export function designTargets(answer: SearchAnswer, kind: DesignDestination): SearchHit[] {
  return answer.groups.flatMap((group) => group.kind === kind ? group.hits : [])
    .filter((hit) => hit.kind === kind && validId(hit.id))
}

export function designWikiEditor(pageId: number, fileId: number): string {
  return withQuery(`/wiki/pages/${pageId}/edit`, { designLink: fileId })
}

export function designIssueHref(hit: SearchHit): string | undefined {
  return hit.kind === 'issue' && /^\/projects\/[a-z0-9_-]+\/issues\/[a-z0-9_-]+$/i.test(hit.open) ? hit.open : undefined
}

export function designIssueComment(fileId: number, origin: string, label: string): CommentRequest {
  const href = new URL(designLinkPath(fileId), origin).href
  return {
    body: {
      type: 'doc',
      content: [{ type: 'paragraph', content: [{ type: 'text', text: label, marks: [{ type: 'link', attrs: { href } }] }] }],
    },
  }
}
