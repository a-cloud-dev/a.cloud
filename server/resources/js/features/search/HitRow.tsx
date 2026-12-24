import { Link } from '@inertiajs/react'
import type { SearchHit } from '@/types/api'
import { useFormat } from '@/i18n'
import { FileTypeIcon } from '@/ui/FileTypeIcon'
import { Icon } from '@/ui/Icon'
import { KIND_ICON } from './kinds'
import { pieces } from './snippet'

export function HitRow({ hit }: { hit: SearchHit }) {
  const format = useFormat()
  const where = [hit.container, hit.path, hit.authorName].filter((part) => part !== null && part !== '').join(' · ')
  return (
    <li className="flex items-center gap-1 pr-2 hover:bg-sidebar focus-within:bg-sidebar">
      <Link href={hit.open} data-hit className="flex min-w-0 flex-1 flex-col justify-center gap-0.5 px-3 py-1.5 text-foreground no-underline outline-none focus-visible:bg-accent">
        <span className="flex h-6 items-center gap-3">
          {hit.kind === 'file' ? <FileTypeIcon mime="" name={hit.title} isDir={false} size={16} /> : <Icon icon={KIND_ICON[hit.kind]} size={16} className="shrink-0 text-muted-foreground" />}
          <span className="min-w-0 flex-1 truncate text-sm font-medium">{hit.title}</span>
          <span className="hidden max-w-64 shrink-0 truncate text-sm text-muted-foreground sm:block">{where}</span>
          <span className="shrink-0 text-sm text-muted-foreground tabular-nums">{format.modified(hit.modifiedAt)}</span>
        </span>
        {hit.snippet ? (
          <span className="line-clamp-2 pl-7 text-sm text-muted-foreground wrap-anywhere">
            {pieces(hit.snippet.text, hit.snippet.marks).map((piece, index) =>
              piece.marked ? (
                <mark key={index} className="bg-transparent font-medium text-foreground">
                  {piece.text}
                </mark>
              ) : (
                <span key={index}>{piece.text}</span>
              ),
            )}
          </span>
        ) : null}
        <span className="truncate pl-7 text-xs text-subtle sm:hidden">{where}</span>
      </Link>
    </li>
  )
}
