import type { FileEntry } from '@/types/api'
import { useT } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { useStore } from '@/ui/store'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { NameField } from '@/ui/NameField'
import { closes } from '@/ui/closes'
import { FolderIcon } from 'lucide-react'
import type { Dialog } from './dialogState'
import { createFolder, emptyTrash, purgeEntries, renameEntry } from './fileVisits'
import { extensionStart } from './names'
import { newFolder } from './newFolder'

export function RenameField({ entry, parentId, onClose }: { entry: FileEntry; parentId: number; onClose: () => void }) {
  const t = useT()
  const save = async (name: string) => {
    const problem = await renameEntry(entry, parentId, name, { inline: true })
    if (problem === null) onClose()
    return problem === null ? null : (serverError(t, problem) ?? problem)
  }
  return <NameField label={t('files.rename.label')} initial={entry.name} selectTo={extensionStart(entry.name)} saveLabel={t('common.save')} cancelLabel={t('common.cancel')} onSave={save} onCancel={onClose} />
}

function NewFolderField({ asked }: { asked: { parentId: number } }) {
  const t = useT()
  const { parentId } = asked
  const save = async (name: string) => {
    const problem = await createFolder(parentId, name)
    if (problem === null) newFolder.set(closes(asked)(newFolder.get()))
    return problem === null ? null : (serverError(t, problem) ?? problem)
  }
  return (
    <div className="flex h-row flex-none items-center border-b border-border px-4">
      <NameField creates icon={FolderIcon} label={t('files.newFolder.label')} initial={t('files.newFolder.default')} saveLabel={t('files.newFolder.create')} cancelLabel={t('common.cancel')} onSave={save} onCancel={() => newFolder.set(null)} />
    </div>
  )
}

export function InlineTasks({ dialog, parentId, onClose }: { dialog: Dialog; parentId: number | null; onClose: () => void }) {
  const t = useT()
  const asked = useStore(newFolder)
  const run = (task: () => void) => () => {
    task()
    onClose()
  }
  return (
    <>
      {asked !== null && asked.parentId === parentId ? <NewFolderField asked={asked} /> : null}
      {dialog.kind === 'purge' ? <InlineConfirm title={t.plural('files.purge.title', dialog.entries.length)} description={t('files.purge.body')} confirmLabel={t('files.action.purge')} cancelLabel={t('common.cancel')} onConfirm={run(() => purgeEntries(dialog.entries))} onCancel={onClose} /> : null}
      {dialog.kind === 'emptyTrash' ? <InlineConfirm title={t('files.emptyTrash.title')} description={t('files.emptyTrash.body')} confirmLabel={t('files.emptyTrash.confirm')} cancelLabel={t('common.cancel')} onConfirm={run(emptyTrash)} onCancel={onClose} /> : null}
    </>
  )
}
