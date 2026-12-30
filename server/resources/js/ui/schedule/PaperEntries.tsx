import { useT } from '@/i18n'
import { cn } from '../cn'
import { ENTRY_GROUND } from '../theme/entryFill'
import { EntryIcon } from './chip'
import { useScheduleText } from './context'
import { compareItems, type Item } from './items'

export const itemsOn = (items: readonly Item[], day: number): Item[] => items.filter(({ startDay, endDay, entry }) => startDay <= day && day < endDay && !entry.declined).sort(compareItems)

export function PaperEntries({ items, day, withEnd }: { items: readonly Item[]; day: number; withEnd?: boolean }) {
  const { fmt } = useScheduleText()
  const t = useT()
  const timeOf = ({ allDay, startDay, endDay, startMs, endMs }: Item): string => {
    if (allDay) return ''
    if (startDay < day) return endDay - 1 > day ? '' : `– ${fmt.time(endMs)} `
    return `${withEnd ? fmt.timeRange(startMs, endMs) : fmt.time(startMs)} `
  }
  return (
    <ul className="m-0 flex list-none flex-col gap-0.5 p-0">
      {items.map((item) => ({ ...item, time: timeOf(item) })).map(({ key, entry, time }) => (
        <li key={key} className="flex break-inside-avoid items-baseline gap-1 text-xs">
          <span aria-hidden="true" className={cn('size-2 shrink-0 rounded-full', ENTRY_GROUND[entry.color])} />
          <span className="min-w-0 wrap-anywhere">
            <span className="tabular-nums">{time}</span>
            <span className="font-medium"><EntryIcon icon={entry.icon} className="size-3" />{entry.title || t('plugin.calendar.untitled')}</span>
            {entry.detail ? `, ${entry.detail}` : null}
          </span>
        </li>
      ))}
    </ul>
  )
}
