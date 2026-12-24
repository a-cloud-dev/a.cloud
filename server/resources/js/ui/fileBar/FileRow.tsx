import { useRef, type ReactNode } from 'react'
import { ArrowLeftIcon, MoreVerticalIcon } from 'lucide-react'
import { IconButton, IconLink } from '../Button'
import { FILE_TYPE_KIND } from '../fileKind'
import { KindIcon } from '../FileTypeIcon'
import { useFolding } from '../hooks/useFolding'
import { Menu, type MenuEntry } from '../Menu'
import { cn } from '../shadcn/utils'
import { foldedEntries } from './entries'
import { FileAction } from './FileAction'
import { FileName, FileStatus } from './FileName'
import { useFileValues, useHeading, type FileTexts, type OpenFile } from './state'

const ICON_SIZE = 24
const STATUS_ICON = 1
const SEARCH_ICON = 2
const NEVER = -1

type Props = {
  file: OpenFile
  texts: FileTexts
  phone: boolean
  search: (small: boolean) => ReactNode
  rest: readonly MenuEntry[]
  children: ReactNode
}

export function FileRow({ file, texts, phone, search, rest, children }: Props) {
  const row = useRef<HTMLDivElement>(null)
  const { title, status } = useHeading(file.state)
  const { start, end, back } = file
  const main = end.find((action) => action.main)
  const untilActions = SEARCH_ICON + (main ? 1 : 0)
  const most = untilActions + end.length + (start.length > 0 ? 1 : 0)
  const measured = useFolding(row, phone ? NEVER : most - 1, `${title}|${status?.text}|${[...start, ...end].map((action) => action.id).join()}`)
  const folded = phone ? most : measured
  const leaving = [...end.filter((action) => action !== main).reverse(), ...(main ? [main] : [])].slice(0, Math.max(0, folded - untilActions))
  const hasStart = folded < most
  const away = [...(hasStart ? [] : start), ...end.filter((action) => leaving.includes(action))]
  const tight = folded === most
  const small = folded >= SEARCH_ICON
  return (
    <div ref={row} data-slot="file-bar" className="flex h-full min-w-0 flex-1 items-center gap-2">
      <div className={cn('flex flex-1 basis-0 items-center gap-1', tight ? 'min-w-0' : 'min-w-max')}>
        {back ? back.href === undefined ? <IconButton icon={ArrowLeftIcon} label={back.label} tipAlign="start" onClick={back.go} /> : <IconLink href={back.href} icon={ArrowLeftIcon} label={back.label} /> : null}
        <span className="inline-flex shrink-0 px-1">{typeof file.icon === 'string' ? <KindIcon kind={FILE_TYPE_KIND[file.icon]} size={ICON_SIZE} /> : <img src={file.icon.src} alt="" width={ICON_SIZE} height={ICON_SIZE} className="object-contain" />}</span>
        {hasStart ? start.map((action) => <FileAction key={action.id} file={file} action={action} />) : null}
        <FileName file={file} title={title} texts={texts} tight={tight} />
        <FileStatus status={status} small={folded >= STATUS_ICON} />
      </div>
      {small ? null : <div className="w-full max-w-105 min-w-60">{search(false)}</div>}
      <div className={cn('flex items-center justify-end gap-1', tight ? 'shrink-0' : 'min-w-max flex-1 basis-0')}>
        {end.filter((action) => !leaving.includes(action)).map((action) => (
          <FileAction key={action.id} file={file} action={action} worded={action === main && folded < untilActions} />
        ))}
        {small ? search(true) : null}
        {away.length + (phone ? rest.length : 0) > 0 ? <More file={file} label={texts.more} away={away} rest={phone ? rest : []} /> : null}
        {phone ? children : <div className="flex items-center gap-1 pl-4">{children}</div>}
      </div>
    </div>
  )
}

function More({ file, label, away, rest }: { file: OpenFile; label: string; away: OpenFile['end']; rest: readonly MenuEntry[] }) {
  const values = useFileValues(file.state)
  const separator: MenuEntry[] = away.length > 0 && rest.length > 0 ? [{ kind: 'separator', id: 'rest' }] : []
  return <Menu align="end" trigger={<IconButton icon={MoreVerticalIcon} label={label} />} entries={[...foldedEntries(away, values, file.press), ...separator, ...rest]} />
}
