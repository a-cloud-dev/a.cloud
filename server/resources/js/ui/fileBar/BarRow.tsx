import { useRef, type ReactNode } from 'react'
import { useT } from '@/i18n'
import { MoreVerticalIcon } from 'lucide-react'
import { IconButton } from '../Button'
import { overflows, useShrinkToFit } from '../hooks/useShrinkToFit'
import { Menu, type MenuEntry } from '../Menu'
import { cn } from '../shadcn/utils'
import { foldedEntries } from './entries'
import { FileAction } from './FileAction'
import { useFileValues, type BarAction, type BarTarget } from './state'

const STATUS_ICON = 1
const SEARCH_ICON = 2
const TITLE_MIN = 96
const ROUNDING = 1

type Room = { tight: boolean; small: boolean; short: boolean }

export type InRoom = ReactNode | ((room: Room) => ReactNode)

type Props = {
  of: 'file' | 'page'
  target: BarTarget
  start?: readonly BarAction[]
  end: readonly BarAction[]
  content: string
  phone: boolean
  keepsMain?: boolean
  lead: InRoom
  name: (room: Room) => ReactNode
  field: ReactNode
  lens: ReactNode
  rest: readonly MenuEntry[]
  children: InRoom
}

const inRoom = (part: InRoom, room: Room): ReactNode => (typeof part === 'function' ? part(room) : part)

const NONE: readonly BarAction[] = []

const isIcon = (action: BarAction) => action.icon !== undefined

const isCrowded = (row: HTMLElement) => {
  const title = row.querySelector<HTMLElement>('[data-slot="header-title"]')
  const crushed = title !== null && title.scrollWidth - title.clientWidth > ROUNDING && title.clientWidth < TITLE_MIN
  return crushed || overflows(row)
}

export function BarRow({ of, target, start = NONE, end, content, phone, keepsMain = false, lead, name, field, lens, rest, children }: Props) {
  const row = useRef<HTMLDivElement>(null)
  const main = end.find((action) => action.main)
  const untilActions = SEARCH_ICON + (main ? 1 : 0)
  const shortening = of === 'page' ? 1 : 0
  const most = untilActions + end.length + shortening + (start.length > 0 ? 1 : 0)
  const measured = useShrinkToFit(row, phone ? 0 : most, `${content}|${[...start, ...end].map((action) => action.id).join()}`, isCrowded)
  const folded = phone ? most : measured
  const lasting = keepsMain ? main : undefined
  const others = end.filter((action) => action !== main).reverse()
  const icons = others.filter(isIcon)
  const steps = Math.max(0, folded - untilActions)
  const short = shortening > 0 && steps > icons.length
  const leaving = [...icons, ...others.filter((action) => !isIcon(action)), ...(main && !lasting ? [main] : [])].slice(0, short ? steps - shortening : steps)
  const hasStart = folded < most
  const reach = phone && of === 'file' ? start.slice(0, 1).filter(isIcon) : NONE
  const away = [...(hasStart ? NONE : start.filter((action) => !reach.includes(action))), ...end.filter((action) => leaving.includes(action))]
  const tight = folded === most
  const small = folded >= SEARCH_ICON
  const room = { tight, small: folded >= STATUS_ICON, short }
  return (
    <div ref={row} data-slot={`${of}-bar`} className="flex h-full min-w-0 flex-1 items-center gap-2">
      <div className={cn('flex flex-1 basis-0 items-center gap-1', tight ? 'min-w-0' : 'min-w-max')}>
        {inRoom(lead, room)}
        {hasStart ? start.map((action) => <FileAction key={action.id} target={target} action={action} />) : null}
        {name(room)}
      </div>
      <div className={cn('w-full max-w-105 min-w-60', small && 'hidden')}>{field}</div>
      <div className={cn('flex items-center justify-end gap-1', tight ? 'shrink-0' : 'min-w-max flex-1 basis-0')}>
        {small ? lens : null}
        {reach.map((action) => <FileAction key={action.id} target={target} action={action} />)}
        {end.filter((action) => !leaving.includes(action)).map((action) => (
          <FileAction key={action.id} target={target} action={action} solid={action === lasting} worded={action === main && ((of === 'page' && action === lasting && (phone || !short)) || folded < untilActions)} />
        ))}
        {away.length + rest.length > 0 ? <More target={target} away={away} rest={rest} /> : null}
        {phone ? inRoom(children, room) : <div className="flex items-center gap-1 pl-4">{inRoom(children, room)}</div>}
      </div>
    </div>
  )
}

function More({ target, away, rest }: { target: BarTarget; away: readonly BarAction[]; rest: readonly MenuEntry[] }) {
  const t = useT()
  const values = useFileValues(target.state)
  const separator: MenuEntry[] = away.length > 0 && rest.length > 0 ? [{ kind: 'separator', id: 'rest' }] : []
  return <Menu align="end" trigger={<IconButton icon={MoreVerticalIcon} label={t('shell.nav.more')} />} entries={[...foldedEntries(away, values, target.press), ...separator, ...rest]} />
}
