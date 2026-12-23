import type { ReactNode } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { DragList } from '@/ui/DragList'
import { Empty } from '@/ui/Empty'
import { List } from '@/ui/List'
import { useDraft } from './draft.ts'
import type { Session } from './session.ts'

type Props = { session: Session; id: number; props: PropsOf<'List'>; events: readonly string[]; rows: readonly (number | string)[]; children: ReactNode[] }

export function RemoteList({ session, id, props, events, rows, children }: Props) {
  const t = useT()
  const listens = (name: string) => events.includes(name)
  const [selected, select] = useDraft<string[]>(session, id, props.selected ?? [], listens('select'), 'select')
  const nodes = rows.map((row) => (typeof row === 'string' ? undefined : session.node(row)))
  const held = nodes.map((node, at) => (node?.type === 'ListItem' ? children[at] : <li key={rows[at]}>{children[at]}</li>))
  if (!listens('move') && !listens('add') && !props.selectable) {
    if (children.length === 0) return props.empty ? <Empty layout="note" title={props.empty} /> : null
    return <List label={props.label}>{held}</List>
  }
  const items = nodes.flatMap((node) => (node?.type === 'ListItem' && node.props.id !== undefined ? [node.props.id] : []))
  const listKey = props.id ?? String(id)
  return (
    <DragList
      group={`${session.plugin.id}:${props.group ?? listKey}`}
      listKey={listKey}
      label={props.label ?? ''}
      items={items}
      labels={{
        select: (title) => t('plugin.table.select', { name: title }),
        more: (title) => t('plugin.list.more', { title }),
        up: t('plugin.list.up'),
        down: t('plugin.list.down'),
        moveTo: (list) => t('plugin.list.moveTo', { list }),
        add: props.add ?? t('plugin.list.add'),
      }}
      selection={props.selectable ? { selected, onChange: select } : undefined}
      onMove={listens('move') ? (move) => void session.emit(id, 'move', move) : undefined}
      onAdd={listens('add') ? (title) => void session.emit(id, 'add', title) : undefined}
    >
      <List plain label={props.label}>
        {children.length === 0 ? <li className="flex min-h-row items-center px-3 text-sm text-muted-foreground">{props.empty ?? t('plugin.list.empty')}</li> : held}
      </List>
    </DragList>
  )
}
