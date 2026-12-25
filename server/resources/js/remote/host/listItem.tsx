import type { ReactNode } from 'react'
import type { TreeNode } from '@a-cloud/ui/check'
import { useT } from '@/i18n'
import { Item } from '@/ui/List'
import { Marked } from '@/ui/Marked'
import { RowCheck } from '@/ui/RowCheck'
import { Text } from '@/ui/Text'
import { rowActions } from './actions.tsx'
import { CopyButton } from './copy.tsx'
import { useDraft } from './draft.ts'
import { linkOf } from './linkOf.ts'
import { Marks } from './marks.tsx'
import { fileAddress, type Session } from './session.ts'

type Props = { session: Session; id: number; node: Extract<TreeNode, { type: 'ListItem' }>; files: Record<string, string> | undefined; below: ReactNode[] }

export function RemoteListItem({ session, id, node, files, below }: Props) {
  const t = useT()
  const [checked, check] = useDraft(session, id, node.props.checked ?? false, node.events.includes('check'), 'check')
  const source = fileAddress(files, node.props.file)
  const href = source ?? linkOf(session, node.props.to) ?? undefined
  const onPress = node.events.includes('press') ? () => void session.emit(id, 'press', null) : undefined
  const pressable = href !== undefined || onPress !== undefined
  const marks = node.props.trailing?.length ? <Marks session={session} marks={node.props.trailing} links /> : undefined
  const send = (action: string) => void session.emit(id, 'action', action)
  const actions = rowActions({ label: t('plugin.row.actions', { title: node.props.title }), actions: node.props.actions ?? [], listens: node.events.includes('action'), send })
  const marked = (text: string) => (node.props.marked ? <Marked text={text} words={node.props.marked} /> : text)
  return (
    <Item
      itemKey={node.props.id}
      name={node.props.title}
      title={node.props.struck ? <Text struck>{marked(node.props.title)}</Text> : marked(node.props.title)}
      description={node.props.description && marked(node.props.description)}
      meta={node.props.meta}
      leading={node.props.leading ? <Marks session={session} marks={node.props.leading} links={!pressable} beside={node.props.title} /> : undefined}
      ends={marks ? <span data-ends className="contents">{marks}</span> : null}
      endsWide={node.props.trailing?.every((mark) => 'hideOnNarrow' in mark && mark.hideOnNarrow === true)}
      below={below.length > 0 ? <div className="flex flex-col gap-3 p-3">{below}</div> : undefined}
      oneLine={node.props.oneLine}
      trailing={
        actions.kept || node.props.copy ? (
          <>
            {node.props.copy ? <CopyButton text={node.props.copy} /> : null}
            {actions.kept}
          </>
        ) : undefined
      }
      check={node.props.checked === undefined ? undefined : <RowCheck checked={checked} disabled={!node.events.includes('check')} onChange={check} label={node.props.title} />}
      actions={actions.revealed}
      folded={actions.folded}
      selected={node.props.selected}
      unread={node.props.strong}
      href={href}
      download={source !== undefined}
      onClick={onPress}
    />
  )
}
