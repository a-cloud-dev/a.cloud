import type { ReactNode } from 'react'
import { useT } from '@/i18n'
import { cn } from './shadcn/utils'

const REVEAL = 'transition-opacity focus-within:opacity-100 group-hover/comment:opacity-100 group-focus-within/comment:opacity-100 has-data-[state=open]:opacity-100 can-hover:opacity-0'
const ANSWERS = 'mt-3 flex flex-col gap-4 pl-8 in-data-[slot=comment-answers]:pl-0'

type Props = { place?: string; author: string; face: ReactNode; at?: ReactNode; edited?: boolean; marks?: ReactNode; quote?: string; current?: boolean; kept?: ReactNode; revealed?: ReactNode; children: ReactNode; answers?: ReactNode }

export function Comment({ author, face, at, edited = false, marks, quote, current = false, kept, revealed, children, answers, place }: Props) {
  const t = useT()
  return (
    <article data-slot="comment" data-place={place} aria-label={author} aria-current={current || undefined} className="min-w-0">
      <div className={cn('group/comment grid grid-cols-[1.5rem_minmax(0,1fr)] gap-x-2', current && '-mx-2 rounded-md bg-selected px-2 pb-2')}>
        <span className="flex h-control items-center">{face}</span>
        <div className="min-w-0">
          <div className="flex min-h-control min-w-0 items-center gap-2">
            <span className="min-w-0 truncate text-sm font-medium">{author}</span>
            <span className="flex shrink-0 items-center gap-1 text-xs text-muted-foreground">
              {at}
              {edited ? <span>· {t('plugin.comment.edited')}</span> : null}
            </span>
            {marks}
            {kept || revealed ? (
              <span className="ml-auto flex shrink-0 items-center gap-1">
                {kept}
                {revealed ? <span className={cn('flex items-center gap-1', REVEAL)}>{revealed}</span> : null}
              </span>
            ) : null}
          </div>
          {quote === undefined ? null : <blockquote className="mx-0 mt-0 mb-1 border-l-2 border-border pl-2 text-sm wrap-anywhere text-muted-foreground">{quote}</blockquote>}
          <div className="flex min-w-0 flex-col gap-2 text-sm">{children}</div>
        </div>
      </div>
      {answers ? <div data-slot="comment-answers" className={ANSWERS}>{answers}</div> : null}
    </article>
  )
}
