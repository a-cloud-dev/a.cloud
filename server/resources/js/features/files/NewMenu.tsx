import { useRef } from 'react'
import { usePage } from '@inertiajs/react'
import type { FileEntry } from '@/types/api'
import { useT } from '@/i18n'
import { FilePicker } from '@/ui/FilePicker'
import { useContributeNewEntries } from '@/ui/hooks/newEntries'
import type { MenuEntry } from '@/ui/Menu'
import { newFolder } from './newFolder'
import { fromFileList, uploads } from '@/features/upload'
import { FileUpIcon, FolderPlusIcon, FolderUpIcon } from 'lucide-react'

export function newTarget(folder: FileEntry | undefined): { parentId: number | null; canWrite: boolean } {
  const parentId = folder?.id ?? null
  return { parentId, canWrite: parentId !== null && folder?.canEdit !== false }
}

export function NewMenu() {
  const t = useT()
  const { props } = usePage<{ folder?: FileEntry }>()
  const { parentId, canWrite } = newTarget(props.folder)
  const filesRef = useRef<HTMLInputElement>(null)
  const folderRef = useRef<HTMLInputElement>(null)
  const entries: MenuEntry[] = canWrite
    ? [
        { id: 'folder', label: t('files.new.folder'), icon: FolderPlusIcon, onSelect: () => (parentId === null ? undefined : newFolder.ask({ parentId })) },
        { id: 'files', label: t('files.new.upload'), icon: FileUpIcon, onSelect: () => filesRef.current?.click() },
        { id: 'dir', label: t('files.new.uploadFolder'), icon: FolderUpIcon, onSelect: () => folderRef.current?.click() },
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
