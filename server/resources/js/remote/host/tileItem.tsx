import { createContext } from 'react'
import { EllipsisVerticalIcon } from 'lucide-react'
import type { LeadMark, PreviewMark } from '@a-cloud/ui/marks'
import { urls } from '@/http/url'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { FilePicture } from '@/ui/FilePicture'
import { Menu } from '@/ui/Menu'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { Tile } from '@/ui/Tile'
import { linkOf } from './linkOf.ts'
import { Marks } from './marks.tsx'
import { sends, usePageFiles, type PartProps } from './part.ts'
import { fileAddress } from './session.ts'

export const Tiled = createContext(false)

const isPreview = (mark: LeadMark): mark is PreviewMark => mark.kind === 'preview'

export function PreviewPicture({ mark, title, large }: { mark: PreviewMark; title: string; large?: boolean }) {
  return <FilePicture src={urls.thumbnail({ id: Number(mark.file), etag: mark.version })} name={mark.name ?? title} large={large} />
}

export function TileItem({ session, node }: PartProps<'ListItem'>) {
  const t = useT()
  const { title, description, leading = [], trailing = [], actions = [], selected } = node.props
  const source = fileAddress(usePageFiles(session), node.props.file)
  const picture = leading.find(isPreview)
  const marks = leading.filter((mark) => !isPreview(mark))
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
  return (
    <li data-slot="tile-item" className="relative grid min-w-0">
      <Tile
        flush
        title={title}
        selected={selected}
        href={source ?? linkOf(session, node.props.to) ?? undefined}
        download={source !== undefined}
        onClick={sends(session, node)('press')}
        leading={marks.length > 0 ? <Marks session={session} marks={marks} links={false} beside={title} /> : undefined}
        description={
          description || trailing.length > 0 ? (
            <span className="flex min-w-0 items-center gap-2">
              {description ? <span className="truncate">{description}</span> : null}
              {trailing.length > 0 ? <Marks session={session} marks={trailing} links={false} beside={title} /> : null}
            </span>
          ) : undefined
        }
        trailing={entries.length > 0 ? <span className="size-control shrink-0" /> : undefined}
      >
        {picture ? <PreviewPicture mark={picture} title={title} large /> : null}
      </Tile>
      {entries.length > 0 ? (
        <span className="absolute right-2 bottom-3">
          <Menu align="end" trigger={<IconButton small tip={false} icon={EllipsisVerticalIcon} label={t('plugin.row.actions', { title })} />} entries={entries} />
        </span>
      ) : null}
    </li>
  )
}
