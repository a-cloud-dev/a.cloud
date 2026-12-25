import { useState } from 'react'
import { urls } from '@/http/url'
import { useT } from '@/i18n'
import type { FileEntry } from '@/types/api'
import { useReveal } from '@/ui/hooks/useReveal'
import { Frame } from '@/ui/Box'
import { FileTypeIcon } from '@/ui/FileTypeIcon'
import { Button, IconButton } from '@/ui/Button'
import { RowCheck } from '@/ui/RowCheck'
import { Icon } from '@/ui/Icon'
import { Menu } from '@/ui/Menu'
import { useDropTarget } from '@/ui/hooks/dnd'
import { cn } from '@/ui/cn'
import { prefetchFolder, type EntryBinding } from './binding'
import { EllipsisVerticalIcon, StarIcon } from 'lucide-react'
import { Thumbnail } from '@/ui/Thumbnail'

type Props = { entry: FileEntry; index: number; selected: boolean; active: boolean; binding: EntryBinding }

export function EntryTile({ entry, index, selected, active, binding }: Props) {
  const t = useT()
  const reveal = useReveal<HTMLDivElement>(active)
  const [broken, setBroken] = useState(false)
  const drop = useDropTarget({ enabled: entry.isDir && binding.canDrop, onEntries: binding.onDropEntries, onFiles: binding.onDropFiles })
  const showThumb = !entry.isDir && entry.hasThumbnail && !broken
  return (
    <Frame
      ref={reveal}
      id={`entry-${entry.id}`}
      role="gridcell"
      aria-colindex={index + 1}
      aria-selected={selected}
      data-entry={entry.id}
      data-active={active || undefined}
      draggable={binding.draggable}
      onClick={binding.onClick}
      onDoubleClick={binding.onDoubleClick}
      onContextMenu={binding.onContextMenu}
      onDragStart={binding.onDragStart}
      onDragEnd={binding.onDragEnd}
      onPointerEnter={() => prefetchFolder(entry)}
      {...drop.bind}
      tone={selected ? 'selected' : 'surface'}
      className={cn('flex min-w-0 cursor-default flex-col overflow-hidden', !selected && 'hover:bg-accent', active && 'ring-2 ring-ring/40', drop.isOver && 'border-primary ring-2 ring-primary')}
    >
      <div className="flex h-row flex-none items-center gap-2 pr-0.5 pl-3">
        <div onClick={(event) => event.stopPropagation()} onDoubleClick={(event) => event.stopPropagation()}>
          <RowCheck checked={selected} onChange={binding.onToggle} label={t('files.selectEntry', { name: entry.name })} />
        </div>
        <FileTypeIcon mime={entry.mime} name={entry.name} isDir={entry.isDir} shared={entry.isShared} size={18} />
        {binding.editor ?? (
          <Button compact variant="name" onClick={binding.onNameClick} onDoubleClick={(event) => event.stopPropagation()}>
            <span className="truncate">{entry.name}</span>
          </Button>
        )}
        {entry.isStarred ? <Icon icon={StarIcon} filled size={14} className="text-signal-amber" /> : null}
        <div onClick={(event) => event.stopPropagation()} onDoubleClick={(event) => event.stopPropagation()}>
          <Menu align="end" onOpenChange={(open) => { if (open) binding.onContextMenu() }} trigger={<IconButton small icon={EllipsisVerticalIcon} label={t('files.moreActions')} />} entries={binding.menu()} />
        </div>
      </div>
      {entry.isDir ? null : (
        <div className="mx-2 mb-2 grid aspect-4/3 place-items-center overflow-hidden rounded-sm bg-muted">
          {showThumb ? <Thumbnail src={urls.thumbnail(entry)} mime={entry.mime} loading="lazy" draggable={false} onError={() => setBroken(true)} /> : <FileTypeIcon mime={entry.mime} name={entry.name} isDir={false} size={48} />}
        </div>
      )}
    </Frame>
  )
}
