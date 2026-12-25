import { useRef } from 'react'
import { usePage } from '@inertiajs/react'
import type { FileEntry } from '@/types/api'
import { useT } from '@/i18n'
import { fileKind } from '@/ui/fileKind'
import { FilePicker } from '@/ui/FilePicker'
import { KindIcon } from '@/ui/FileTypeIcon'
import { useContributeNewEntries } from '@/ui/newEntries'
import type { MenuEntry } from '@/ui/Menu'
import { pluginGlyph } from '@/ui/pluginIcons'
import { newFolder } from './newFolder'
import { fromFileList, uploads } from '@/features/upload'
import { createFile } from '@/features/opening/light'
import { useStoredLocale } from '@/i18n/locale'
import { FilePlusIcon, FileUpIcon, FolderPlusIcon, FolderUpIcon } from 'lucide-react'

export function newTarget(folder: FileEntry | undefined): { parentId: number | null; canWrite: boolean } {
  const parentId = folder?.id ?? null
  return { parentId, canWrite: parentId !== null && folder?.canEdit !== false }
}

function creationIcon({ extension, icon }: { extension: string; icon: string | null }) {
  const kind = fileKind('', `x.${extension}`, false)
  if (kind !== 'file') return <KindIcon kind={kind} size={16} />
  return (icon === null ? undefined : pluginGlyph(icon)) ?? FilePlusIcon
}

export function NewMenu() {
  const t = useT()
  const { props } = usePage<{ folder?: FileEntry }>()
  const locale = useStoredLocale()
  const { parentId, canWrite } = newTarget(props.folder)
  const filesRef = useRef<HTMLInputElement>(null)
  const folderRef = useRef<HTMLInputElement>(null)
  const offered = (props.openers?.apps ?? []).flatMap((app) => app.creates.map((create) => ({ app, create, name: create.names[locale.slice(0, 2)] ?? create.names.en ?? create.extension })))
  const creations: MenuEntry[] = offered.map(({ app, create, name }) => ({
    id: `new-${app.id}-${create.extension}`,
    label: offered.filter((other) => other.name === name).length > 1 ? `${name} (${app.name})` : name,
    icon: creationIcon(create),
    onSelect: () => (parentId === null ? undefined : createFile(parentId, app.id, create.extension, name)),
  }))
  const entries: MenuEntry[] = canWrite
    ? [
        { id: 'folder', label: t('files.new.folder'), icon: FolderPlusIcon, onSelect: () => (parentId === null ? undefined : newFolder.set({ parentId })) },
        { id: 'files', label: t('files.new.upload'), icon: FileUpIcon, onSelect: () => filesRef.current?.click() },
        { id: 'dir', label: t('files.new.uploadFolder'), icon: FolderUpIcon, onSelect: () => folderRef.current?.click() },
        ...(creations.length > 0 ? [{ kind: 'separator' as const, id: 'new-documents' }, ...creations] : []),
      ]
    : []

  const pick = (files: FileList) => {
    if (parentId !== null) uploads.add(fromFileList(files), parentId)
  }

  useContributeNewEntries('files', entries)

  return (
    <>
      <FilePicker ref={filesRef} multiple onFiles={pick} />
      <FilePicker ref={folderRef} directory onFiles={pick} />
    </>
  )
}
