import { useRef, type KeyboardEvent } from 'react'
import { useT } from '@/i18n'
import { cn } from '../cn'
import { sideways, vertical } from '../keys'
import { RowButton } from '../kit/RowButton'
import { useScheduleText } from './context'
import { daysFrom, weekdayShown } from './range'
import { addMonthsToDay, formatLocalDate, monthStartDay, startOfWeekDay, ymdOfDay } from './time'
import { yearMonths } from './year'

type Props = {
  anchor: number
  today: number
  weekStart: number
  hiddenWeekdays: readonly number[]
  counts: Readonly<Record<string, number>>
  onMove: (day: number) => void
  onOpenDay: (day: number) => void
  onOpenMonth?: (day: number) => void
}

const reached = (key: string, day: number): number | null => {
  const by = sideways(key) + vertical(key) * 7
  if (by !== 0) return day + by
  if (key === 'PageUp' || key === 'PageDown') return addMonthsToDay(day, key === 'PageUp' ? -1 : 1)
  return null
}

function Month({ first, takeFocus, ...props }: Props & { first: number; takeFocus: (button: HTMLElement | null) => void }) {
  const { fmt } = useScheduleText()
  const t = useT()
  const { anchor, today, counts } = props
  const start = startOfWeekDay(first, props.weekStart)
  const next = addMonthsToDay(first, 1)
  const isShown = (day: number) => weekdayShown(day, props.hiddenWeekdays)
  const week = daysFrom(start, 7).filter(isShown)
  const days = daysFrom(start, next - start).filter(isShown)
  const name = fmt.monthYear(first)
  return (
    <section aria-label={name} data-month={formatLocalDate(first)} className="min-w-0">
      {props.onOpenMonth ? (
        <RowButton onClick={() => props.onOpenMonth?.(first)} aria-label={t('plugin.calendar.openMonth', { month: name })} className="h-dense min-h-0 w-full justify-start rounded-md px-2 text-sm font-medium">
          {fmt.monthLong(first)}
        </RowButton>
      ) : (
        <h2 className="m-0 flex h-dense items-center px-2 text-sm font-medium">{fmt.monthLong(first)}</h2>
      )}
      <div className={cn('grid text-center', YEAR_COLUMNS[week.length])}>
        {week.map((day) => <span key={day} aria-hidden="true" className="h-6 text-xs leading-6 text-subtle uppercase">{fmt.weekdayShort(day).slice(0, 1)}</span>)}
        {days.map((day) => {
          if (day < first) return <span key={day} />
          const count = counts[formatLocalDate(day)] ?? 0
          const isToday = day === today
          return (
            <RowButton
              key={day}
              ref={day === anchor ? takeFocus : undefined}
              tabIndex={day === anchor ? 0 : -1}
              onClick={() => props.onOpenDay(day)}
              aria-label={count > 0 ? t(count === 1 ? 'plugin.calendar.cell.one' : 'plugin.calendar.cell.other', { day: fmt.dayLong(day), n: String(count) }) : fmt.dayLong(day)}
              aria-current={isToday ? 'date' : undefined}
              className={cn('relative mx-auto h-7 min-h-0 w-full max-w-7 justify-center rounded-md p-0 text-xs tabular-nums pointer-coarse:h-9', isToday && 'bg-primary font-medium text-primary-foreground hover:bg-primary')}
            >
              {ymdOfDay(day).day}
              {count > 0 ? <span aria-hidden="true" className={cn('absolute bottom-0.5 size-1 rounded-full pointer-coarse:bottom-1', isToday ? 'bg-primary-foreground' : 'bg-primary')} /> : null}
            </RowButton>
          )
        })}
      </div>
    </section>
  )
}

const YEAR_COLUMNS: Readonly<Record<number, string>> = { 1: 'grid-cols-1', 2: 'grid-cols-2', 3: 'grid-cols-3', 4: 'grid-cols-4', 5: 'grid-cols-5', 6: 'grid-cols-6', 7: 'grid-cols-7' }

export function YearGrid(props: Props) {
  const { anchor, onMove } = props
  const { year } = ymdOfDay(anchor)
  const wanted = useRef<number | null>(null)
  const drawn = useRef<number | null>(null)
  const move = (event: KeyboardEvent<HTMLElement>) => {
    const next = reached(event.key, anchor)
    if (next === null || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return
    event.preventDefault()
    wanted.current = next
    onMove(next)
  }
  const takeFocus = (button: HTMLElement | null) => {
    if (!button || wanted.current !== anchor) return
    wanted.current = null
    button.focus()
  }
  const reveal = (list: HTMLElement | null) => {
    if (!list || drawn.current === year) return
    drawn.current = year
    list.querySelector(`[data-month="${formatLocalDate(monthStartDay(anchor))}"]`)?.scrollIntoView({ block: 'nearest' })
  }
  return (
    <div role="group" aria-label={String(year)} data-slot="year" onKeyDown={move} className="scroll-thin min-h-0 flex-1 overflow-y-auto overscroll-contain px-2 pt-2 pb-20 sm:px-6 sm:pb-6">
      <div ref={reveal} className="grid grid-cols-2 gap-x-2 gap-y-4 sm:gap-x-8 md:grid-cols-3 xl:grid-cols-4">
        {yearMonths(anchor).map((first) => <Month key={first} {...props} first={first} takeFocus={takeFocus} />)}
      </div>
    </div>
  )
}
