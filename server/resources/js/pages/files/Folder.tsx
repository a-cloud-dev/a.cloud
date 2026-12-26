import type { Crumb, EntryPage, FileEntry } from '@/types/api'
import { FilesBrowser } from '@/features/files/FilesBrowser'

type Props = { folder: FileEntry; crumbs: Crumb[]; entries: EntryPage }

export default function Folder({ folder, crumbs, entries }: Props) {
  return <FilesBrowser key={folder.id} source={{ view: 'my', entries: entries.data, total: entries.total, folder, crumbs, query: '' }} />
}
