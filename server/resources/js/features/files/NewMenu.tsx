import { Suspense, lazy, useRef, useState } from 'react'
import { requestTemplateGallery } from '@/ui/hooks/useTemplateGallery'
import { availableOfficeTemplates, createOffice } from '@/features/office/light'
import { usePage } from '@inertiajs/react'
import type { FileEntry } from '@/types/api'
import { useT } from '@/i18n'
import { FilePicker } from '@/ui/FilePicker'
import { useContributeNewEntries } from '@/ui/hooks/newEntries'
import type { MenuEntry } from '@/ui/Menu'
import { canCreateDesign, createDesign } from './design'
import { canCreateTexProject } from './texProject'
import { fromFileList, uploads } from '@/features/upload'
import { FileUpIcon, FolderPlusIcon, FolderUpIcon, LayoutTemplateIcon, FileCodeIcon, PenToolIcon } from 'lucide-react'
const NewTexProjectDialog = lazy(() => import('./NewTexProjectDialog').then((module) => ({ default: module.NewTexProjectDialog })))
const NewFolderDialog = lazy(() => import('./NewFolderDialog').then((module) => ({ default: module.NewFolderDialog })))

export function newTarget(folder: FileEntry | undefined): { parentId: number | null; canWrite: boolean } {
  const parentId = folder?.id ?? null
  return { parentId, canWrite: parentId !== null && folder?.canEdit !== false }
}

export function NewMenu() {
  const t = useT()
  const { props } = usePage<{ folder?: FileEntry }>()
  const { parentId, canWrite } = newTarget(props.folder)
  const [folderDialog, setFolderDialog] = useState(false)
  const [texDialog, setTexDialog] = useState(false)
  const filesRef = useRef<HTMLInputElement>(null)
  const folderRef = useRef<HTMLInputElement>(null)
  const officeTemplates = availableOfficeTemplates(props.pluginEditors)
  const entries: MenuEntry[] = canWrite
    ? [
        { id: 'folder', label: t('files.new.folder'), icon: FolderPlusIcon, onSelect: () => setFolderDialog(true) },
        ...(canCreateTexProject(props.pluginEditors) ? [{ id: 'tex', label: t('files.new.tex'), icon: FileCodeIcon, onSelect: () => setTexDialog(true) }] : []),
        ...(canCreateDesign(props.pluginEditors) ? [{ id: 'design', label: t('shell.new.design'), icon: PenToolIcon, onSelect: () => createDesign(t, parentId) }] : []),
        ...officeTemplates.map((template) => ({ id: template.id, label: t(template.label), icon: template.icon, onSelect: () => createOffice(template, t, parentId) })),
        ...(officeTemplates.length ? [{ id: 'templates', label: t('shell.template.title'), icon: LayoutTemplateIcon, onSelect: () => requestTemplateGallery(parentId) }] : []),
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
      {texDialog ? (
        <Suspense fallback={null}>
          <NewTexProjectDialog onClose={() => setTexDialog(false)} />
        </Suspense>
      ) : null}
      {folderDialog && parentId !== null ? (
        <Suspense fallback={null}>
          <NewFolderDialog parentId={parentId} onClose={() => setFolderDialog(false)} />
        </Suspense>
      ) : null}
    </>
  )
}
