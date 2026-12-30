import { placeOf } from '@/ui/dom/bringIntoSight'
import { formatMoment } from '@a-cloud/ui/moment'
import { EllipsisVerticalIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { Comment } from '@/ui/Comment'
import { Tooltip } from '@/ui/kit/Tooltip'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { Menu } from '@/ui/Menu'
import { useStoredLocale } from '@/i18n/locale'
import { rowActions } from './actions.tsx'
import { DateMark } from './dates.tsx'
import { AvatarMark, Marks } from './marks.tsx'
import type { PartProps } from './part.ts'

export function RemoteComment({ session, node, children = [] }: PartProps<'Comment'>) {
  const { author, avatar, at, edited, marks = [], quote, current, actions = [] } = node.props
  const t = useT()
  const phone = useIsPhone()
  const locale = useStoredLocale()
  const isAnswer = (index: number) => {
    const child = node.children[index]
    return typeof child === 'number' && session.node(child)?.type === 'Comment'
  }
  const { kept, revealed, folded } = rowActions({ label: t('plugin.row.actions', { title: author }), actions, listens: node.events.includes('action'), send: (action) => void session.emit(node.id, 'action', action) })
  const answers = children.filter((_, index) => isAnswer(index))
  return (
    <Comment
      place={placeOf(session.plugin.id, node.id)}
      author={author}
      face={<AvatarMark session={session} name={author} {...avatar} quiet showName={false} />}
      at={at === undefined ? undefined : (
        <Tooltip label={formatMoment(at, 'datetime', locale)}>
          <span>
            <DateMark value={at} show="relative" tone="muted" size="small" />
          </span>
        </Tooltip>
      )}
      edited={edited}
      marks={marks.length > 0 ? <Marks session={session} marks={marks} links beside={author} /> : undefined}
      quote={quote}
      current={current}
      kept={kept}
      revealed={phone && folded ? <Menu align="end" trigger={<IconButton small tip={false} icon={EllipsisVerticalIcon} label={folded.label} />} entries={[...folded.entries]} /> : revealed}
      answers={answers.length > 0 ? answers : undefined}
    >
      {children.filter((_, index) => !isAnswer(index))}
    </Comment>
  )
}
