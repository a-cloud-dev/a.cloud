import type { useT } from '@/i18n'
import type { Pages } from '@/ui/Paging'
import { sends, type NodeOf } from './part.ts'
import type { Session } from './session.ts'

export function pagesOf(session: Session, node: NodeOf<'List'> | NodeOf<'Table'>, t: ReturnType<typeof useT>): Pages | undefined {
  const { page } = node.props
  if (!page) return undefined
  const on = sends(session, node)
  return {
    from: page.from,
    range: t('plugin.table.range', { from: page.from, to: page.to, total: page.total }),
    previous: page.from > 1 ? on('page', () => 'previous') : undefined,
    next: page.to < page.total ? on('page', () => 'next') : undefined,
  }
}
