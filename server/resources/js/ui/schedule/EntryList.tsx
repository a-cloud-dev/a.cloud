import { Fragment, type KeyboardEvent } from 'react'
import { CheckIcon, XIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { IconButton } from '../Button'
import { ROUND_ACTION_ROOM } from '../RoundAction'
import { Seen } from '../Seen'
import { cn } from '../cn'
import { Dot } from '../kit/Dot'
import { RowButton } from '../kit/RowButton'
import { CheckMark, EntryIcon } from './chip'
import { useScheduleText } from './context'
import { compareItems, spokenTitle, type Item } from './items'

const ACTION_ICONS = { accept: CheckIcon, decline: XIcon }

type Props = {
  days: readonly number[]
  today: number
  items: readonly Item[]
  emptyText: string
  onOpen: (key: string) => void
  onEnd?: () => void
  onCheck?: (key: string) => void
  onAction?: (key: string, action: string) => void
}

export function EntryList({ days, today, items, emptyText, onOpen, onEnd, onCheck, onAction }: Props) {
  const { fmt } = useScheduleText()
  const ticks = ({ key, entry }: Item) => {
    if (!entry.check || !onCheck) return {}
    const hold = (event: KeyboardEvent) => (event.key === ' ' ? event.preventDefault() : undefined)
    const tick = (event: KeyboardEvent) => {
      hold(event)
      if (event.key === ' ' && !event.repeat) onCheck(key)
    }
    return { onKeyDown: tick, onKeyUp: hold }
  }
  const t = useT()
  const groups = days.map((day) => ({ day, items: items.filter((item) => item.startDay <= day && item.endDay > day).sort(compareItems) })).filter((group) => group.items.length > 0)
  const end = onEnd ? <Seen key={days.length} onSeen={onEnd} /> : null
  if (groups.length === 0) {
    return (
      <div className="p-6 text-sm text-muted-foreground">
        <p>{emptyText}</p>
        {end}
      </div>
    )
  }
  const monthAt = (at: number) => fmt.monthYear(groups[at]?.day ?? days[0] ?? today)
  const isUnderMonth = (at: number) => monthAt(at) !== monthAt(-1)
  const isNewMonth = (at: number) => monthAt(at) !== monthAt(at - 1)
  return (
    <ul className={cn('scroll-thin h-full scroll-pt-8 overflow-y-auto', ROUND_ACTION_ROOM)} aria-label={t('plugin.calendar.list')}>
      {groups.map((group, at) => (
        <Fragment key={group.day}>
          {isNewMonth(at) ? <li className="sticky top-0 z-1 border-b border-border bg-background px-4 py-1 text-sm font-medium text-muted-foreground md:px-6">{fmt.monthYear(group.day)}</li> : null}
          <li className="flex gap-4 border-b border-border px-4 py-2 md:px-6">
            <div data-slot="list-day" className={cn('sticky flex w-12 flex-none flex-col self-start md:h-row md:w-36 md:flex-row md:items-center md:gap-3', isUnderMonth(at) ? 'top-9' : 'top-2', group.day === today ? 'text-primary' : 'text-foreground')}>
              <span className="text-lg font-semibold">{fmt.dayNumber(group.day)}</span>
              <span className="text-xs font-medium tracking-wide uppercase">{fmt.weekdayShort(group.day)}</span>
            </div>
            <div className="min-w-0 flex-1">
              {group.items.map((item) => {
                const { key, entry, startMs, endMs, isPast } = item
                return (
                <div key={`${key}@${group.day}`} className="flex items-center">
                  <RowButton
                    className="min-h-row min-w-0 flex-1 flex-wrap gap-x-3 gap-y-0 px-2 py-1 max-md:items-start"
                    data-occ={key}
                    onClick={() => onOpen(key)}
                    {...ticks(item)}
                  >
                    <span className="inline-flex h-lh flex-none items-center"><Dot signal={entry.color} /></span>
                    <span className="flex-none text-sm text-muted-foreground max-md:order-2 max-md:w-full max-md:pl-5 md:w-36">{entry.allDay ? t('plugin.calendar.allDay') : fmt.timeRange(startMs, endMs)}</span>
                    <span className={cn('min-w-0 flex-1 truncate font-medium max-md:order-1 max-md:basis-0', isPast && 'text-muted-foreground', entry.declined && 'text-muted-foreground line-through')}>{entry.check ? <CheckMark check={entry.check} /> : null}<EntryIcon icon={entry.icon} className="size-3.5" /><span aria-hidden>{entry.title || t('plugin.calendar.untitled')}</span><span className="sr-only">{spokenTitle(entry, t)}</span></span>
                    {entry.detail ? <span className="hidden max-w-56 truncate text-sm text-muted-foreground md:block">{entry.detail}</span> : null}
                  </RowButton>
                  {onAction && entry.actions && entry.actions.length > 0 ? (
                    <div className="flex flex-none">
                      {entry.actions.map((action) => (
                        <IconButton key={action.id} small icon={ACTION_ICONS[action.icon]} label={`${action.label}: ${entry.title || t('plugin.calendar.untitled')}`} onClick={() => onAction(key, action.id)} />
                      ))}
                    </div>
                  ) : null}
                </div>
                )
              })}
            </div>
          </li>
        </Fragment>
      ))}
      {end ? <li role="presentation">{end}</li> : null}
    </ul>
  )
}
