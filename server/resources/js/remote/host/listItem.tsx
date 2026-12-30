import { use } from 'react'
import { useT } from '@/i18n'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { Item } from '@/ui/List'
import { placeOf } from '@/ui/dom/bringIntoSight'
import { Marked } from '@/ui/Marked'
import { RowCheck } from '@/ui/RowCheck'
import { Text } from '@/ui/Text'
import { rowActions } from './actions.tsx'
import { CopyButton } from './copy.tsx'
import { useDraft } from './draft.ts'
import { linkOf } from './linkOf.ts'
import { Marks } from './marks.tsx'
import { RowMark } from './rowMark.tsx'
import { sends, usePageFiles, type PartProps } from './part.ts'
import { fileAddress } from './session.ts'
import { pressOf } from './press.ts'
import { Tiled, TileItem } from './tileItem.tsx'

type Ticked = boolean | 'some'

export function RemoteListItem(props: PartProps<'ListItem'>) {
  return use(Tiled) ? <TileItem {...props} /> : <RowItem {...props} />
}

function RowItem({ session, node, children: below = [] }: PartProps<'ListItem'>) {
  const t = useT()
  const [checked, check] = useDraft<Ticked>(session, node.id, node.props.checked ?? false, node.events.includes('check'), 'check')
  const source = fileAddress(usePageFiles(session), node.props.file)
  const href = source ?? linkOf(session, node.props.to) ?? undefined
  const onPress = pressOf(session, node)
  const pressable = href !== undefined || onPress !== undefined
  const marks = node.props.trailing?.length ? <Marks session={session} marks={node.props.trailing} wrap={node.props.wrap && !node.props.oneLine} own={(mark) => <RowMark session={session} mark={mark} item={node.props.id} name={node.props.title} />} links /> : undefined
  const send = (action: string) => void session.emit(node.id, 'action', action)
  const actions = rowActions({ label: t('plugin.row.actions', { title: node.props.title }), actions: node.props.actions ?? [], listens: node.events.includes('action'), send })
  const phone = useIsPhone()
  const roomy = phone && node.props.leading?.some((mark) => mark.kind === 'avatar' && !mark.square)
  const marked = (text: string) => (node.props.marked ? <Marked text={text} words={node.props.marked} /> : text)
  return (
    <Item
      place={placeOf(session.plugin.id, node.id)}
      itemKey={node.props.id}
      name={node.props.title}
      title={node.props.struck ? <Text struck>{marked(node.props.title)}</Text> : marked(node.props.title)}
      description={node.props.description && marked(node.props.description)}
      meta={node.props.meta}
      leading={node.props.leading ? <Marks session={session} marks={node.props.leading} links={!pressable} beside={node.props.title} touch={phone} /> : undefined}
      roomy={roomy}
      ends={marks ? <span data-ends className="contents">{marks}</span> : null}
      endsWide={node.props.trailing?.every((mark) => 'hideOnNarrow' in mark && mark.hideOnNarrow === true)}
      below={below.length > 0 ? <div className="flex flex-col gap-3 p-3">{below}</div> : undefined}
      expanded={node.props.expanded}
      oneLine={node.props.oneLine}
      wrap={node.props.wrap}
      trailing={
        actions.kept || node.props.copy ? (
          <>
            {node.props.copy ? <CopyButton text={node.props.copy} /> : null}
            {actions.kept}
          </>
        ) : undefined
      }
      check={node.props.checked === undefined ? undefined : <RowCheck checked={checked === 'some' ? 'indeterminate' : checked} disabled={!node.events.includes('check')} onChange={check} label={node.props.title} />}
      actions={actions.revealed}
      folded={actions.folded}
      selected={node.props.selected}
      unread={node.props.strong}
      href={href}
      download={source !== undefined}
      onClick={onPress}
      onHold={sends(session, node)('hold')}
    />
  )
}
