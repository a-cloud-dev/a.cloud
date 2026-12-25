import { Head } from '@inertiajs/react'
import type { Crumb, EntryPage, FileEntry } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { FilesBrowser } from '@/features/files'
import { useT } from '@/i18n'

type Props = { folder: FileEntry; crumbs: Crumb[]; entries: EntryPage }

export default function Folder({ folder, crumbs, entries }: Props) {
  const t = useT()
  const isRoot = crumbs.length <= 1
  return (
    <>
      <Head title={isRoot ? t('nav.myFiles') : folder.name} />
      <FilesBrowser key={folder.id} source={{ view: 'my', entries: entries.data, total: entries.total, folder, crumbs, query: '' }} />
    </>
  )
}

Folder.layout = SuiteLayout
