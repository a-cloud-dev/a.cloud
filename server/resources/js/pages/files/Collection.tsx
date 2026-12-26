import { Head } from '@inertiajs/react'
import type { FileEntry } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { FilesBrowser } from '@/features/files'
import { useT } from '@/i18n'

type Props = {
  collection: 'recent' | 'starred' | 'shared' | 'trash' | 'search'
  entries: FileEntry[]
  query?: string
}

export default function Collection({ collection, entries, query = '' }: Props) {
  const t = useT()
  return (
    <>
      <Head title={t(`nav.title.${collection}`)} />
      <FilesBrowser source={{ view: collection, entries, folder: null, crumbs: [], query }} />
    </>
  )
}

Collection.layout = SuiteLayout
