import { useLocale, useT } from '@/i18n'
import { cn } from '../cn'
import { ScheduleTextContext, useScheduleText } from './context'
import { clockLocale, makeFormatter } from './format'
import { itemsOf, type Item } from './items'
import { itemsOn, PaperEntries } from './PaperEntries'
import { daysFrom, monthWeekStarts, timeGridDays, weekdayShown } from './range'
import { addMonthsToDay, dayOfIso, formatLocalDate, startOfWeekDay, ymdOfDay } from './time'
import type { ScheduleGridProps } from './types'
import { yearMonths } from './year'

const CELL = 'border border-border p-1 align-top text-left'
const LIST_DAYS = 14

type Table = { items: readonly Item[]; weeks: readonly (readonly number[])[]; month?: number }

function Weeks({ items, weeks, month }: Table) {
  const { fmt } = useScheduleText()
  const isMonth = month !== undefined
  return (
    <table className="w-full table-fixed border-collapse">
      <thead>
        <tr>{weeks[0]?.map((day) => <th key={day} scope="col" className={cn(CELL, 'text-xs font-medium')}>{isMonth ? fmt.weekdayShort(day) : `${fmt.weekdayShort(day)} ${ymdOfDay(day).day}`}</th>)}</tr>
      </thead>
      <tbody>
        {weeks.map((week) => (
          <tr key={week[0]} className="break-inside-avoid">
            {week.map((day) => (
              <td key={day} className={cn(CELL, isMonth ? 'h-24' : 'h-96')}>
                {isMonth ? <p className={cn('mb-1 text-xs tabular-nums', ymdOfDay(day).month === month ? 'font-medium' : 'text-subtle')}>{ymdOfDay(day).day}</p> : null}
                <PaperEntries items={itemsOn(items, day)} day={day} />
              </td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  )
}

function Days({ items, days }: { items: readonly Item[]; days: readonly number[] }) {
  const { fmt } = useScheduleText()
  const t = useT()
  const full = days.map((day) => ({ day, found: itemsOn(items, day) })).filter(({ found }) => found.length > 0)
  if (full.length === 0) return <p className="text-sm">{t('plugin.calendar.empty')}</p>
  return full.map(({ day, found }) => (
    <section key={day} className="mb-3 break-inside-avoid">
      <h2 className="m-0 mb-1 border-b border-border pb-1 text-sm font-medium">{fmt.dayLong(day)}</h2>
      <PaperEntries items={found} day={day} withEnd />
    </section>
  ))
}

function Year({ anchor, weekStart, counts }: { anchor: number; weekStart: number; counts: ScheduleGridProps['counts'] }) {
  const { fmt } = useScheduleText()
  return (
    <div className="grid grid-cols-3 gap-4">
      {yearMonths(anchor).map((first) => {
        const start = startOfWeekDay(first, weekStart)
        return (
          <section key={first} className="break-inside-avoid text-xs">
            <h2 className="m-0 mb-1 text-sm font-medium">{fmt.monthLong(first)}</h2>
            <div className="grid grid-cols-7 text-center tabular-nums">
              {daysFrom(start, 7).map((day) => <span key={`w${day}`} className="text-subtle">{fmt.weekdayShort(day).slice(0, 1)}</span>)}
              {daysFrom(start, addMonthsToDay(first, 1) - start).map((day) => <span key={day} className={hasEntries(counts, day) ? 'font-semibold underline' : undefined}>{day < first ? null : ymdOfDay(day).day}</span>)}
            </div>
          </section>
        )
      })}
    </div>
  )
}

const hasEntries = (counts: ScheduleGridProps['counts'], day: number) => (counts?.[formatLocalDate(day)] ?? 0) > 0

export function PaperSchedule(props: Pick<ScheduleGridProps, 'view' | 'date' | 'dayCount' | 'weekStart' | 'hiddenWeekdays' | 'entries' | 'timeZone' | 'counts' | 'clock'>) {
  const { view, timeZone: zone, weekStart = 1, hiddenWeekdays = [] } = props
  const locale = useLocale()
  const anchor = dayOfIso(props.date)
  const items = itemsOf(props.entries, zone, Number.NEGATIVE_INFINITY)
  const columns = () => timeGridDays(view === 'week' ? 'week' : 'day', anchor, props.dayCount ?? 1, weekStart, hiddenWeekdays)
  const draw = () => {
    if (view === 'year') return <Year anchor={anchor} weekStart={weekStart} counts={props.counts} />
    if (view === 'month') return <Weeks items={items} month={ymdOfDay(anchor).month} weeks={monthWeekStarts(anchor, weekStart).map((first) => daysFrom(first, 7).filter((day) => weekdayShown(day, hiddenWeekdays)))} />
    if (view === 'list') return <Days items={items} days={daysFrom(anchor, props.dayCount ?? LIST_DAYS)} />
    return columns().length > 1 ? <Weeks items={items} weeks={[columns()]} /> : <Days items={items} days={columns()} />
  }
  return <ScheduleTextContext value={{ fmt: makeFormatter(clockLocale(locale, props.clock ?? 'auto'), zone), zone }}>{draw()}</ScheduleTextContext>
}
