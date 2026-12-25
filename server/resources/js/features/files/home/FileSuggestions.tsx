import { Link, usePage } from '@inertiajs/react'
import { UsersIcon } from 'lucide-react'
import { useStoredLocale } from '@/i18n/locale'
import { useT } from '@/i18n'
import { Avatar } from '@/ui/Avatar'
import { FileTypeIcon } from '@/ui/FileTypeIcon'
import { Icon } from '@/ui/Icon'
import { TileGrid } from '@/ui/kit'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/ui/Table'
import { Tile } from '@/ui/Tile'
import { useNowSeconds } from '@/ui/hooks/useNowSeconds'
import { entryHref, openEntry } from '../openEntry'
import { reasonText } from './reason'
import type { Suggestion } from './types'

export function FileSuggestions({ files, grid = false }: { files: readonly Suggestion[]; grid?: boolean }) {
  const t = useT()
  const locale = useStoredLocale()
  const { props } = usePage()
  const me = props.me
  const now = new Date(useNowSeconds() * 1000)
  if (grid) {
    return (
      <TileGrid>
        {files.map((suggestion) => (
          <Tile key={suggestion.entry.id} onClick={() => openEntry(suggestion.entry)} leading={<FileTypeIcon mime={suggestion.entry.mime} name={suggestion.entry.name} isDir={false} size={20} />} title={suggestion.entry.name} description={reasonText(suggestion, t, locale, now)} />
        ))}
      </TileGrid>
    )
  }
  return (
    <Table aria-label={t('files.home.files')}>
      <TableHeader>
        <TableRow className="h-9 hover:bg-transparent">
          <TableHead>{t('files.col.name')}</TableHead>
          <TableHead className="hidden md:table-cell">{t('files.home.col.reason')}</TableHead>
          <TableHead className="hidden sm:table-cell">{t('files.home.col.owner')}</TableHead>
          <TableHead className="hidden lg:table-cell">{t('files.col.place')}</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {files.map((suggestion) => {
          const { entry } = suggestion
          return (
            <TableRow key={entry.id} onClick={() => openEntry(entry)} className="h-9 cursor-default hover:bg-accent">
              <TableCell className="max-w-0 w-full">
                <Link href={entryHref(entry)} onClick={(event) => event.stopPropagation()} className="flex min-w-0 items-center gap-3 text-foreground no-underline">
                  <FileTypeIcon mime={entry.mime} name={entry.name} isDir={false} shared={entry.isShared} size={20} />
                  <span className="truncate font-medium">{entry.name}</span>
                  {entry.isShared ? <span className="inline-flex flex-none text-subtle"><Icon icon={UsersIcon} size={14} /></span> : null}
                </Link>
              </TableCell>
              <TableCell className="hidden text-muted-foreground md:table-cell">{reasonText(suggestion, t, locale, now)}</TableCell>
              <TableCell className="hidden sm:table-cell">
                <span className="flex items-center gap-2 text-muted-foreground">
                  <Avatar name={entry.owner.displayName} id={entry.owner.id} size={20} />
                  {entry.owner.id === me?.id ? t('files.owner.me') : entry.owner.displayName}
                </span>
              </TableCell>
              <TableCell className="hidden text-muted-foreground lg:table-cell">{entry.place?.name ?? ''}</TableCell>
            </TableRow>
          )
        })}
      </TableBody>
    </Table>
  )
}
