import { use, useRef, useState } from 'react'
import { MoreVerticalIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { foldedEntries } from '@/ui/fileBar/entries'
import { useShrinkToFit } from '@/ui/hooks/useShrinkToFit'
import { Menu } from '@/ui/Menu'
import { Row } from '@/ui/Stack'
import { StayingRow } from '@/ui/StayingRow'
import { isBarred, useTold } from './pageActions.ts'
import type { PartProps } from './part.ts'
import { WindowFoot } from './windowRoom.ts'

const BUTTONS: ReadonlySet<string> = new Set(['Button', 'IconButton', 'Menu'])

function FoldingRow({ session, node, children = [] }: PartProps<'Row'>) {
  const t = useT()
  const tell = useTold(session)
  const row = useRef<HTMLDivElement>(null)
  const parts = node.children.map((child) => (typeof child === 'number' ? session.node(child) : undefined))
  const actions = parts.flatMap((part, at) => {
    const told = part && isBarred(part) ? tell(part) : null
    return told ? [{ at, ...told }] : []
  })
  const own = actions.filter(({ action }) => action.icon === 'more' && action.items)
  const leaving = [...own, ...actions.filter((action) => !own.includes(action)).reverse()]
  const folded = useShrinkToFit(row, leaving.length, JSON.stringify(parts.map((part) => [part?.id, part?.props])))
  const away = actions.filter((action) => leaving.indexOf(action) < folded)
  const run = new Map(away.flatMap((one) => [...one.run]))
  const values = new Map(away.flatMap((one) => one.values))
  const more = away.length > 0 && (
    <Menu key="more" align="end" trigger={<IconButton icon={MoreVerticalIcon} label={t('shell.nav.more')} />} entries={foldedEntries(away.map(({ action }) => action), values, (id) => run.get(id)?.())} />
  )
  return (
    <StayingRow ref={row} gap={node.props.gap} align={node.props.align} cross={node.props.cross}>
      {children.flatMap((child, at) => (away[0]?.at === at ? [more] : away.some((action) => action.at === at) ? [] : [child]))}
    </StayingRow>
  )
}

export function RowPart(props: PartProps<'Row'>) {
  const { session, node, children } = props
  const { gap, align, cross, wrap, stays } = node.props
  const foot = use(WindowFoot)
  const [rowsAt, setRowsAt] = useState<HTMLElement | null>(null)
  if (stays) return <FoldingRow {...props} />
  const row = (
    <Row gap={gap} align={align} cross={cross} wrap={wrap}>
      {children}
    </Row>
  )
  const types = node.children.flatMap((child) => (typeof child === 'number' ? (session.node(child)?.type ?? []) : []))
  if (foot || !types.includes('FileField') || !types.some((type) => BUTTONS.has(type))) return row
  return (
    <WindowFoot value={{ rowsAt }}>
      {row}
      <div ref={setRowsAt} className="flex flex-col gap-2 empty:hidden" />
    </WindowFoot>
  )
}
