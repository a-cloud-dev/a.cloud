import { CheckIcon, XIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { IconButton } from '../Button'
import { ROUND_ACTION_ROOM } from '../RoundAction'
import { cn } from '../cn'
import { Dot } from '../kit/Dot'
import { RowButton } from '../kit/RowButton'
import { useScheduleText } from './context'
import { compareItems, type Item } from './items'
import type { ScheduleAnchor } from './types'

const ACTION_ICONS = { accept: CheckIcon, decline: XIcon }

type Props = {
  days: readonly number[]
  today: number
  items: readonly Item[]
  emptyText: string
  onOpen: (key: string, at: ScheduleAnchor) => void
  onAction?: (key: string, action: string) => void
}

export function EntryList({ days, today, items, emptyText, onOpen, onAction }: Props) {
  const { fmt } = useScheduleText()
  const t = useT()
  const groups = days.map((day) => ({ day, items: items.filter((item) => item.startDay <= day && item.endDay > day).sort(compareItems) })).filter((group) => group.items.length > 0)
  if (groups.length === 0) return <p className="p-6 text-sm text-muted-foreground">{emptyText}</p>
  return (
    <ul className={cn('scroll-thin h-full overflow-y-auto', ROUND_ACTION_ROOM)} aria-label={t('plugin.calendar.list')}>
      {groups.map((group) => (
        <li key={group.day} className="flex gap-4 border-b border-border px-4 py-2 md:px-6">
          <div className={cn('flex w-12 flex-none flex-col md:w-36 md:flex-row md:items-center md:gap-3', group.day === today ? 'text-primary' : 'text-foreground')}>
            <span className="text-lg font-semibold">{fmt.dayNumber(group.day)}</span>
            <span className="text-xs font-medium tracking-wide uppercase">{fmt.weekdayShort(group.day)}</span>
          </div>
          <div className="min-w-0 flex-1">
            {group.items.map(({ key, entry, startMs, endMs }) => (
              <div key={`${key}@${group.day}`} className="flex items-center">
                <RowButton
                  className="min-h-row min-w-0 flex-1 flex-wrap gap-x-3 gap-y-0 px-2 py-1 max-md:items-start"
                  onClick={(event) => {
                    const rect = event.currentTarget.getBoundingClientRect()
                    onOpen(key, { x: rect.left, y: rect.bottom })
                  }}
                >
                  <Dot signal={entry.color} />
                  <span className="flex-none text-sm text-muted-foreground max-md:order-2 max-md:w-full max-md:pl-5 md:w-36">{entry.allDay ? t('plugin.calendar.allDay') : `${fmt.time(startMs)} – ${fmt.time(endMs)}`}</span>
                  <span className={cn('min-w-0 flex-1 truncate font-medium max-md:order-1 max-md:basis-0', entry.declined && 'line-through')}>{entry.title || t('plugin.calendar.untitled')}</span>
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
            ))}
          </div>
        </li>
      ))}
    </ul>
  )
}
