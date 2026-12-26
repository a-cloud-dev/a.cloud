import type { FileEntry } from '@/types/api'
import { FilesBrowser } from '@/features/files/FilesBrowser'

type Props = {
  collection: 'recent' | 'starred' | 'shared' | 'trash' | 'search'
  entries: FileEntry[]
  query?: string
}

export default function Collection({ collection, entries, query = '' }: Props) {
  return <FilesBrowser source={{ view: collection, entries, folder: null, crumbs: [], query }} />
}
