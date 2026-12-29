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

type Made = { name: string; known: ReadonlySet<number> }

type Looked = { id: number | null; revision: number; marked: number | null; made: Made | null }

async function everyFolder(id: number): Promise<FolderView> {
  const view = await httpApi.folders(id, null)
  let entries = view.entries
  let after = view.next
  while (after !== null) {
    const more = await httpApi.folders(id, after)
    entries = [...entries, ...more.entries]
    after = more.next
  }
  return { ...view, entries, next: null }
}

const shortened = (name: string) => (name.length > LONGEST_NAMED ? `${name.slice(0, LONGEST_NAMED - 1)}…` : name)

export function TransferDialog({ entries, mode, startId, onClose }: Props) {
  const t = useT()
  const [looked, setLooked] = useState<Looked>({ id: null, revision: 0, marked: null, made: null })
  const id = looked.id ?? startId
  const found = useAsyncResult<FolderView | null>(`${id}:${looked.revision}`, () => everyFolder(id), null, 0)
  const view = found !== null && found.folder.id === id ? found : null
  const inner = (view?.entries ?? []).filter((entry) => entry.isDir)
  const { made } = looked
  const unknown = made ? inner.filter((entry) => !made.known.has(entry.id)) : []
  const arrived = unknown.find((entry) => entry.name === made?.name) ?? unknown[0]
  const open = (next: number) => setLooked({ id: next, revision: looked.revision, marked: null, made: null })
  if (arrived) open(arrived.id)
  const moving = new Set(entries.map((entry) => entry.id))
  const path = (view?.crumbs ?? []).map((crumb, index) => ({ id: crumb.id, name: index === 0 ? t('nav.myFiles') : crumb.name }))
  const here = path[path.length - 1]
  const marked = inner.find((entry) => entry.id === looked.marked && !moving.has(entry.id))
  const target = marked ?? here
  const writable = (marked ?? view?.folder)?.canEdit !== false
  const folders = view && !arrived ? inner.map((entry) => ({ id: entry.id, name: entry.name, mime: entry.mime, blocked: moving.has(entry.id) })) : null
  const inside = view?.crumbs.some((crumb) => moving.has(crumb.id)) ?? false
  const stays = mode === 'move' && target?.id === startId
  const mark = (next: number | null) => setLooked({ ...looked, marked: next })
  const create = async (name: string) => {
    const known = new Set(inner.map((entry) => entry.id))
    const refused = await createFolder(id, name)
    if (refused === null) setLooked({ id, revision: looked.revision + 1, marked: null, made: { name, known } })
    return refused
  }
  const run = () => {
    if (!target) return
    if (mode === 'move') moveEntries(entries, startId, { ...target, owner: (marked ?? view?.folder)?.owner.id })
    else copyEntries(entries, target.id, target.id === startId)
    onClose()
  }
  return (
    <Dialog
      onClose={onClose}
      title={mode === 'move' ? t.plural('files.move.title', entries.length) : t.plural('files.copy.title', entries.length)}
      width={480}
      focusFirstField={false}
      confirm={{
        label: t(mode === 'move' ? 'files.transfer.move' : 'files.transfer.copy', { folder: shortened(target?.name ?? '…') }),
        run,
        disabled: !target || stays || inside || !writable,
        reason: target && !writable ? t('files.transfer.readOnly', { folder: shortened(target.name) }) : undefined,
      }}
    >
      <FolderBrowser path={path} folders={folders} marked={marked?.id ?? null} onMark={mark} onOpen={open} onCreate={view?.folder.canEdit === false ? undefined : create} />
    </Dialog>
  )
}
