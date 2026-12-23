import { useReveal } from '@/ui/hooks/useReveal'
import { usePage } from '@inertiajs/react'
import type { FileEntry } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Avatar } from '@/ui/Avatar'
import { FileTypeIcon } from '@/ui/FileTypeIcon'
import { Icon } from '@/ui/Icon'
import { Button, IconButton } from '@/ui/Button'
import { RowCheck } from '@/ui/RowCheck'
import { Menu, type MenuEntry, type MenuItemEntry } from '@/ui/Menu'
import { useDropTarget } from '@/ui/hooks/dnd'
import { cn } from '@/ui/cn'
import { prefetchFolder, type EntryBinding } from './binding'
import { EllipsisVerticalIcon, StarIcon, UserPlusIcon, UsersIcon } from 'lucide-react'

type Props = { entry: FileEntry; index: number; selected: boolean; active: boolean; binding: EntryBinding }

function isShare(entry: MenuEntry): entry is MenuItemEntry & { onSelect: () => void } {
  return (entry.kind === undefined || entry.kind === 'item') && entry.id === 'share' && entry.onSelect !== undefined
}

export const CELL = 'flex h-row min-w-0 items-center px-2'
export const COLUMNS = {
  owner: 'hidden w-48 flex-none @3xl:flex',
  modified: 'hidden w-48 flex-none @lg:flex',
  size: 'hidden w-24 flex-none @2xl:flex',
  actions: 'w-20 flex-none justify-end',
}

export function EntryRow({ entry, index, selected, active, binding }: Props) {
  const t = useT()
  const format = useFormat()
  const me = usePage().props.me
  const reveal = useReveal<HTMLDivElement>(active)
  const drop = useDropTarget({ enabled: entry.isDir && binding.canDrop, onEntries: binding.onDropEntries, onFiles: binding.onDropFiles })
  const when = format.modified(entry.modifiedAt)
  const modifier = entry.modifiedBy ?? null
  const modifiedText = modifier === null ? when : modifier.id === me?.id ? t('files.modifiedByMe', { when }) : t('files.modifiedBy', { when, name: modifier.displayName })
  const entries = binding.menu()
  const share = entries.find(isShare)
  return (
    <div
      id={`entry-${entry.id}`}
      ref={reveal}
      role="row"
      aria-rowindex={index + 2}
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
      className={cn('group flex h-row cursor-default items-center border-b border-border text-sm', selected ? 'bg-selected' : 'hover:bg-accent', drop.isOver && 'ring-2 ring-inset ring-primary')}
    >
      <div role="gridcell" className={cn(CELL, 'flex-1 gap-3 pl-4')}>
        <div onClick={(event) => event.stopPropagation()} onDoubleClick={(event) => event.stopPropagation()}>
          <RowCheck checked={selected} onChange={binding.onToggle} label={t('files.selectEntry', { name: entry.name })} />
        </div>
        <FileTypeIcon mime={entry.mime} name={entry.name} isDir={entry.isDir} shared={entry.isShared} size={20} />
        {binding.editor ?? (
          <Button compact variant="name" onClick={binding.onNameClick} onDoubleClick={(event) => event.stopPropagation()}>
            <span className="truncate">{entry.name}</span>
          </Button>
        )}
        {entry.isStarred ? <Icon icon={StarIcon} filled size={14} className="text-signal-amber" /> : null}
        {entry.isShared ? <Icon icon={UsersIcon} size={14} className="text-subtle" /> : null}
      </div>
      <div role="gridcell" className={cn(CELL, COLUMNS.owner, 'gap-2 text-muted-foreground')}>
        <Avatar name={entry.owner.displayName} id={entry.owner.id} size={20} />
        <span className="truncate">{entry.owner.id === me?.id ? t('files.owner.me') : entry.owner.displayName}</span>
      </div>
      <div role="gridcell" className={cn(CELL, COLUMNS.modified, 'text-muted-foreground')}>
        <span className="truncate">{modifiedText}</span>
      </div>
      <div role="gridcell" className={cn(CELL, COLUMNS.size, 'text-muted-foreground')}>
        <span className="truncate">{entry.isDir ? t('files.folderSize') : format.bytes(entry.size)}</span>
      </div>
      <div role="gridcell" className={cn(CELL, COLUMNS.actions, 'gap-0.5 pr-2')} onClick={(event) => event.stopPropagation()} onDoubleClick={(event) => event.stopPropagation()}>
        {share ? <IconButton small icon={UserPlusIcon} label={t('files.action.share')} onClick={share.onSelect} /> : null}
        <Menu align="end" onOpenChange={(open) => { if (open) binding.onContextMenu() }} trigger={<IconButton small icon={EllipsisVerticalIcon} label={t('files.moreActions')} />} entries={entries} />
      </div>
    </div>
  )
}
