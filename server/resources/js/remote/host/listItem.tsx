import { use } from 'react'
import { useT } from '@/i18n'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { Item } from '@/ui/List'
import { FilePicture } from '@/ui/FilePicture'
import { urls } from '@/http/url'
import { placeOf } from '@/ui/dom/bringIntoSight'
import { Marked } from '@/ui/Marked'
import { RowCheck } from '@/ui/RowCheck'
import { Text } from '@/ui/Text'
import { rowActions } from './actions.tsx'
import { CopyButton } from './copy.tsx'
import { useDraft, useSent } from './draft.ts'
import { filesAddress } from './filesAddress.ts'
import { linkOf } from './linkOf.ts'
import { Marks } from './marks.tsx'
import { moreOf } from './rowMore.ts'
import { RowMark } from './rowMark.tsx'
import { sends, usePageFiles, type PartProps } from './part.ts'
import { fileAddress } from './session.ts'
import { pressOf } from './press.ts'
import { Tiled, TileItem } from './tileItem.tsx'

type Ticked = boolean | 'some'

export function RemoteListItem(props: PartProps<'ListItem'>) {
  return use(Tiled) ? <TileItem {...props} /> : <RowItem {...props} />
}

function useTyped({ session, node }: PartProps<'ListItem'>) {
  const [title, change] = useSent(session, node.props.title, (next: string) => session.emit(node.id, 'rename', next), 'committed')
  const [indented, move] = useDraft(session, node.id, node.props.indent ?? false, node.events.includes('indent'), 'indent')
  return {
    title,
    indented,
    rename: node.events.includes('rename') ? (next: string) => change(next) : undefined,
    indent: node.events.includes('indent') ? (into: boolean) => (into === indented ? undefined : move(into)) : undefined,
  }
}

function RowItem({ session, node, children: below = [] }: PartProps<'ListItem'>) {
  const { title, indented, rename, indent } = useTyped({ session, node })
  const { node: given, version } = node.props
  const place = given === undefined ? undefined : filesAddress(Number(given), title)
  const t = useT()
  const [checked, check] = useDraft<Ticked>(session, node.id, node.props.checked ?? false, node.events.includes('check'), 'check')
  const source = fileAddress(usePageFiles(session), node.props.file)
  const onPress = pressOf(session, node)
  const href = source ?? linkOf(session, node.props.to) ?? (onPress ? undefined : place)
  const pressable = href !== undefined || onPress !== undefined
  const marks = node.props.trailing?.length ? <Marks session={session} marks={node.props.trailing} wrap={node.props.wrap && !node.props.oneLine} own={(mark) => <RowMark session={session} mark={mark} item={node.props.id} name={title} />} links /> : undefined
  const send = (action: string) => void session.emit(node.id, 'action', action)
  const more = moreOf(t, { place: place === undefined ? undefined : () => session.follow(place), indent, indented, remove: sends(session, node)('remove') })
  const actions = rowActions({ label: t('plugin.row.actions', { title: title }), actions: node.props.actions ?? [], listens: node.events.includes('action'), send, beside: more(undefined).length })
  const phone = useIsPhone()
  const roomy = phone && node.props.leading?.some((mark) => mark.kind === 'avatar' && !mark.square)
  const marked = (text: string) => (node.props.marked ? <Marked text={text} words={node.props.marked} /> : text)
  const sign = given === undefined ? undefined : <FilePicture name={title} src={version === undefined ? undefined : urls.thumbnail({ id: Number(given), etag: version })} />
  const isLead = !pressable && rename === undefined
  return (
    <Item
      indent={indented}
      onIndent={indent}
      onRename={rename}
      more={more}
      place={placeOf(session.plugin.id, node.id)}
      itemKey={node.props.id}
      name={title}
      title={node.props.struck ? <Text struck>{marked(title)}</Text> : marked(title)}
      description={node.props.description && marked(node.props.description)}
      meta={node.props.meta}
      leading={node.props.leading ? <Marks session={session} marks={node.props.leading} links={isLead} beside={title} touch={phone} /> : sign}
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
      check={node.props.checked === undefined ? undefined : <RowCheck checked={checked === 'some' ? 'indeterminate' : checked} disabled={!node.events.includes('check')} onChange={check} label={title} />}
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
