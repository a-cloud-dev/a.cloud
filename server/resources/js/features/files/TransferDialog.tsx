import { useState } from 'react'
import { ArrowLeftIcon } from 'lucide-react'
import type { FileEntry, FolderView } from '@/types/api'
import { httpApi } from '@/http/client'
import { useT } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { FileTypeIcon } from '@/ui/FileTypeIcon'
import { List } from '@/ui/List'
import { Skeleton } from '@/ui/Skeleton'
import { RowButton } from '@/ui/kit'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import type { TransferMode } from './dialogState'
import { copyEntries, moveEntries } from './fileVisits'

type Props = { entries: readonly FileEntry[]; mode: TransferMode; startId: number; onClose: () => void }

type BrowserProps = {
  view: FolderView
  moving: ReadonlySet<number>
  disableAt: number | null
  onOpen: (id: number) => void
  onChoose: (target: { id: number; name: string }) => void
}

function Browser({ view, moving, disableAt, onOpen, onChoose }: BrowserProps) {
  const t = useT()
  const parent = view.crumbs[view.crumbs.length - 2]
  const folders = view.entries.filter((entry) => entry.isDir)
  const blocked = view.crumbs.some((crumb) => moving.has(crumb.id))
  const name = view.crumbs.length === 1 ? t('nav.myFiles') : view.folder.name
  return (
    <>
      <div className="mb-2 flex items-center gap-2">
        {parent ? <IconButton icon={ArrowLeftIcon} label={t('common.back')} onClick={() => onOpen(parent.id)} /> : null}
        <h3 className="text-base font-semibold">{name}</h3>
      </div>
      <List className="scroll-thin h-60 divide-y-0 overflow-y-auto">
        {folders.map((folder) => (
          <li key={folder.id}>
            <RowButton className="h-9 px-3 disabled:opacity-50" disabled={moving.has(folder.id)} onClick={() => onOpen(folder.id)}>
              <FileTypeIcon mime={folder.mime} name={folder.name} isDir size={20} />
              <span className="truncate">{folder.name}</span>
            </RowButton>
          </li>
        ))}
        {folders.length === 0 ? <li className="p-4 text-sm text-muted-foreground">{t('files.transfer.noFolders')}</li> : null}
      </List>
      <div className="mt-4 flex justify-end">
        <Button variant="filled" disabled={blocked || view.folder.id === disableAt} onClick={() => onChoose({ id: view.folder.id, name })}>
          {t('files.transfer.here')}
        </Button>
      </div>
    </>
  )
}

export function TransferDialog({ entries, mode, startId, onClose }: Props) {
  const t = useT()
  const [browsing, setBrowsing] = useState<number | null>(null)
  const folderId = browsing ?? startId
  const view = useAsyncResult<FolderView | null>(String(folderId), (id) => httpApi.children(Number(id)), null, 0)
  const ready = view !== null && view.folder.id === folderId ? view : null
  const moving = new Set(entries.map((entry) => entry.id))
  const choose = (target: { id: number; name: string }) => {
    if (mode === 'move') moveEntries(entries, startId, target.id, target.name)
    else copyEntries(entries, target.id, target.id === startId)
    onClose()
  }
  return (
    <Dialog
      onClose={onClose}
      title={mode === 'move' ? t.plural('files.move.title', entries.length) : t.plural('files.copy.title', entries.length)}
      width={480}
      actions={<Button onClick={onClose}>{t('common.cancel')}</Button>}
    >
      {ready ? <Browser view={ready} moving={moving} disableAt={mode === 'move' ? startId : null} onOpen={setBrowsing} onChoose={choose} /> : <Skeleton className="h-56" />}
    </Dialog>
  )
}
