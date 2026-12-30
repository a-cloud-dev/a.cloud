import { createContext } from 'react'
import { EllipsisVerticalIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { Menu } from '@/ui/Menu'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { Tile } from '@/ui/Tile'
import { cn } from '@/ui/cn'
import { placeOf } from '@/ui/dom/bringIntoSight'
import { HELD_BY_FINGER } from '@/ui/drag'
import { useHold } from '@/ui/useHold'
import { Cover, isCover } from './cover.tsx'
import { linkOf } from './linkOf.ts'
import { Marks } from './marks.tsx'
import { sends, usePageFiles, type PartProps } from './part.ts'
import { FilePlaceMark } from './place.tsx'
import { pressOf } from './press.ts'
import { RowMark } from './rowMark.tsx'
import { fileAddress } from './session.ts'

export const Tiled = createContext(false)

export function TileItem({ session, node }: PartProps<'ListItem'>) {
  const t = useT()
  const { title, description, leading = [], trailing = [], actions = [], selected } = node.props
  const source = fileAddress(usePageFiles(session), node.props.file)
  const cover = leading.find(isCover)
  const marks = leading.filter((mark) => !isCover(mark))
  const place = trailing.find((mark) => 'kind' in mark && mark.kind === 'place')
  const ends = trailing.filter((mark) => !('kind' in mark) || mark.kind !== 'place')
  const listens = node.events.includes('action')
  const entries = actions.map((action) => ({
    id: action.id,
    label: action.label,
    icon: PLUGIN_ICON_GLYPHS[action.icon],
    danger: action.danger,
    checked: action.pressed,
    disabled: action.disabled || !listens,
    onSelect: () => session.emit(node.id, 'action', action.id),
  }))
  const hold = useHold(sends(session, node)('hold'))
  return (
    <li data-slot="tile-item" data-place={placeOf(session.plugin.id, node.id)} title={title} {...hold} className={cn('relative grid min-w-0', hold && HELD_BY_FINGER)}>
      <Tile
        flush
        titleLines={2}
        title={title}
        selected={selected}
        href={source ?? linkOf(session, node.props.to) ?? undefined}
        download={source !== undefined}
        onClick={pressOf(session, node)}
        leading={marks.length > 0 ? <Marks session={session} marks={marks} links={false} beside={title} /> : undefined}
        description={
          description || trailing.length > 0 ? (
            <span className="grid min-w-0 gap-0.5">
              {description || ends.length > 0 ? (
                <span className="flex min-w-0 items-center gap-2">
                  {description ? <span className={node.props.lines === 2 ? 'line-clamp-2 wrap-anywhere whitespace-normal' : 'truncate'}>{description}</span> : null}
                  {ends.length > 0 ? <Marks session={session} marks={ends} own={(mark) => <RowMark session={session} mark={mark} name={title} readOnly />} links={false} beside={title} /> : null}
                </span>
              ) : null}
              {place && 'file' in place ? <FilePlaceMark session={session} file={place.file} /> : null}
            </span>
          ) : undefined
        }
        trailing={entries.length > 0 ? <span className="size-control shrink-0" /> : undefined}
      >
        {cover ? <Cover session={session} mark={cover} title={title} large /> : null}
      </Tile>
      {entries.length > 0 ? (
        <span className="absolute right-2 bottom-3">
          <Menu align="end" trigger={<IconButton small tip={false} icon={EllipsisVerticalIcon} label={t('plugin.row.actions', { title })} />} entries={entries} />
        </span>
      ) : null}
    </li>
  )
}
