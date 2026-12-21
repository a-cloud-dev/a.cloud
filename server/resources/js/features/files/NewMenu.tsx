import { Suspense, lazy, useRef, useState } from 'react'
import { requestTemplateGallery } from '@/ui/hooks/useTemplateGallery'
import { createOffice, officeTemplates } from '@/features/office/light'
import { usePage } from '@inertiajs/react'
import type { FileEntry, PluginEditorView } from '@/types/api'
import { useT } from '@/i18n'
import { FilePicker } from '@/ui/FilePicker'
import { useContributeNewEntries } from '@/ui/hooks/newEntries'
import type { MenuEntry } from '@/ui/Menu'
import { projectEditors } from './texProject'
import { fromFileList, uploads } from '@/features/upload'
import { FileUpIcon, FolderPlusIcon, FolderUpIcon, LayoutTemplateIcon, FileCodeIcon } from 'lucide-react'
const NewEditorProjectDialog = lazy(() => import('./NewEditorProjectDialog').then((module) => ({ default: module.NewEditorProjectDialog })))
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
  const [projectEditor, setProjectEditor] = useState<PluginEditorView | null>(null)
  const filesRef = useRef<HTMLInputElement>(null)
  const folderRef = useRef<HTMLInputElement>(null)
  const entries: MenuEntry[] = canWrite
    ? [
        { id: 'folder', label: t('files.new.folder'), icon: FolderPlusIcon, onSelect: () => setFolderDialog(true) },
        ...projectEditors(props.pluginEditors).map((editor) => ({
          id: `project:${editor.pluginId}:${editor.id}`,
          label: t('files.project.menu', { editor: editor.title }),
          icon: FileCodeIcon,
          onSelect: () => setProjectEditor(editor),
        })),
        ...officeTemplates.map((template) => ({ id: template.id, label: t(template.label), icon: template.icon, onSelect: () => createOffice(template, t, parentId) })),
        { id: 'templates', label: t('shell.template.title'), icon: LayoutTemplateIcon, onSelect: () => requestTemplateGallery(parentId) },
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
      {projectEditor ? (
        <Suspense fallback={null}>
          <NewEditorProjectDialog editor={projectEditor} onClose={() => setProjectEditor(null)} />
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
