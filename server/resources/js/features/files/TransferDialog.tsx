import { useState } from 'react'
import type { FileEntry, FolderView } from '@/types/api'
import { httpApi } from '@/http/client'
import { useT } from '@/i18n'
import { Dialog } from '@/ui/Dialog'
import { FolderBrowser } from '@/ui/FolderBrowser'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import type { TransferMode } from './dialogState'
import { copyEntries, createFolder, moveEntries } from './fileVisits'

const LONGEST_NAMED = 28

type Props = { entries: readonly FileEntry[]; mode: TransferMode; startId: number; onClose: () => void }

type Looked = { id: number | null; revision: number; then: string | null }

async function everyFolder(id: number): Promise<FolderView> {
  const view = await httpApi.folders(id, null)
  let after = view.next
  while (after !== null) {
    const more = await httpApi.folders(id, after)
    view.entries.push(...more.entries)
    after = more.next
  }
  return view
}

const shortened = (name: string) => (name.length > LONGEST_NAMED ? `${name.slice(0, LONGEST_NAMED - 1)}…` : name)

export function TransferDialog({ entries, mode, startId, onClose }: Props) {
  const t = useT()
  const [looked, setLooked] = useState<Looked>({ id: null, revision: 0, then: null })
  const id = looked.id ?? startId
  const found = useAsyncResult<FolderView | null>(`${id}:${looked.revision}`, () => everyFolder(id), null, 0)
  const view = found !== null && found.folder.id === id ? found : null
  const made = view?.entries.find((entry) => entry.isDir && entry.name === looked.then)
  if (made) setLooked({ id: made.id, revision: looked.revision, then: null })
  const moving = new Set(entries.map((entry) => entry.id))
  const path = (view?.crumbs ?? []).map((crumb, index) => ({ id: crumb.id, name: index === 0 ? t('nav.myFiles') : crumb.name }))
  const here = path[path.length - 1]
  const folders = view && !made ? view.entries.filter((entry) => entry.isDir).map((entry) => ({ id: entry.id, name: entry.name, mime: entry.mime, blocked: moving.has(entry.id) })) : null
  const inside = view?.crumbs.some((crumb) => moving.has(crumb.id)) ?? false
  const stays = mode === 'move' && id === startId
  const open = (id: number) => setLooked({ id, revision: looked.revision, then: null })
  const create = async (name: string) => {
    const refused = await createFolder(id, name)
    if (refused === null) setLooked({ id, revision: looked.revision + 1, then: name })
    return refused
  }
  const run = () => {
    if (!here) return
    if (mode === 'move') moveEntries(entries, startId, here.id, here.name)
    else copyEntries(entries, here.id, here.id === startId)
    onClose()
  }
  return (
    <Dialog
      onClose={onClose}
      title={mode === 'move' ? t.plural('files.move.title', entries.length) : t.plural('files.copy.title', entries.length)}
      width={480}
      focusFirstField={false}
      confirm={{
        label: t(mode === 'move' ? 'files.transfer.move' : 'files.transfer.copy', { folder: shortened(here?.name ?? '…') }),
        run,
        disabled: !here || stays || inside || view?.folder.canEdit === false,
      }}
    >
      <FolderBrowser path={path} folders={folders} onOpen={open} onCreate={view?.folder.canEdit === false ? undefined : create} />
    </Dialog>
  )
}
