import { useRef, type ReactNode } from 'react'
import { MoreVerticalIcon } from 'lucide-react'
import { IconButton } from '../Button'
import { useFolding } from '../hooks/useFolding'
import { Menu, type MenuEntry } from '../Menu'
import { cn } from '../shadcn/utils'
import { foldedEntries } from './entries'
import { FileAction } from './FileAction'
import { useFileValues, type BarAction, type BarTarget } from './state'

const STATUS_ICON = 1
const SEARCH_ICON = 2
const NEVER = -1

export type Room = { tight: boolean; small: boolean }

type Props = {
  of: 'file' | 'page'
  target: BarTarget
  start?: readonly BarAction[]
  end: readonly BarAction[]
  content: string
  more: string
  phone: boolean
  keepsMain?: boolean
  lead: ReactNode
  name: (room: Room) => ReactNode
  field: ReactNode
  lens: ReactNode
  rest: readonly MenuEntry[]
  children: ReactNode
}

const NONE: readonly BarAction[] = []

export function BarRow({ of, target, start = NONE, end, content, more, phone, keepsMain = false, lead, name, field, lens, rest, children }: Props) {
  const row = useRef<HTMLDivElement>(null)
  const main = end.find((action) => action.main)
  const untilActions = SEARCH_ICON + (main ? 1 : 0)
  const most = untilActions + end.length + (start.length > 0 ? 1 : 0)
  const measured = useFolding(row, phone ? NEVER : most - 1, `${content}|${[...start, ...end].map((action) => action.id).join()}`)
  const folded = phone ? most : measured
  const lasting = keepsMain ? main : undefined
  const leaving = [...end.filter((action) => action !== main).reverse(), ...(main && !lasting ? [main] : [])].slice(0, Math.max(0, folded - untilActions))
  const hasStart = folded < most
  const away = [...(hasStart ? NONE : start), ...end.filter((action) => leaving.includes(action))]
  const tight = folded === most
  const small = folded >= SEARCH_ICON
  return (
    <div ref={row} data-slot={`${of}-bar`} className="flex h-full min-w-0 flex-1 items-center gap-2">
      <div className={cn('flex flex-1 basis-0 items-center gap-1', tight ? 'min-w-0' : 'min-w-max')}>
        {lead}
        {hasStart ? start.map((action) => <FileAction key={action.id} target={target} action={action} />) : null}
        {name({ tight, small: folded >= STATUS_ICON })}
      </div>
      <div className={cn('w-full max-w-105 min-w-60', small && 'hidden')}>{field}</div>
      <div className={cn('flex items-center justify-end gap-1', tight ? 'shrink-0' : 'min-w-max flex-1 basis-0')}>
        {small ? lens : null}
        {end.filter((action) => !leaving.includes(action)).map((action) => (
          <FileAction key={action.id} target={target} action={action} worded={action === main && ((of === 'page' && action === lasting) || folded < untilActions)} />
        ))}
        {away.length + rest.length > 0 ? <More target={target} label={more} away={away} rest={rest} /> : null}
        {phone ? children : <div className="flex items-center gap-1 pl-4">{children}</div>}
      </div>
    </div>
  )
}

function More({ target, label, away, rest }: { target: BarTarget; label: string; away: readonly BarAction[]; rest: readonly MenuEntry[] }) {
  const values = useFileValues(target.state)
  const separator: MenuEntry[] = away.length > 0 && rest.length > 0 ? [{ kind: 'separator', id: 'rest' }] : []
  return <Menu align="end" trigger={<IconButton icon={MoreVerticalIcon} label={label} />} entries={[...foldedEntries(away, values, target.press), ...separator, ...rest]} />
}
