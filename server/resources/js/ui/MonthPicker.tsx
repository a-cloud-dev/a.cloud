import { useRef, useState, type KeyboardEvent } from 'react'
import { ChevronLeftIcon, ChevronRightIcon } from 'lucide-react'
import { useLocale, useT } from '@/i18n'
import { IconButton } from './Button'
import { cn } from './cn'
import { useNow } from './hooks/useNow'
import { sideways, vertical } from './keys'
import { RowButton } from './kit/RowButton'
import { makeFormatter } from './schedule/format'
import { daysFrom } from './schedule/range'
import { addMonthsToDay, dayOfIso, formatLocalDate, isoWeekNumber, monthStartDay, startOfWeekDay, ymdOfDay } from './schedule/time'

type Props = { label: string; value: string | null; min?: string; weekStart?: number; weekNumbers?: boolean; takesFocus?: boolean; onChange?: (date: string) => void }

const WEEKS = 6

const todayAt = (now: number) => {
  const date = new Date(now)
  return Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / 86_400_000
}

function reached(key: string, day: number, weekStart: number): number | null {
  const by = sideways(key) + vertical(key) * 7
  if (by !== 0) return day + by
  if (key === 'Home') return startOfWeekDay(day, weekStart)
  if (key === 'End') return startOfWeekDay(day, weekStart) + 6
  if (key === 'PageUp' || key === 'PageDown') return addMonthsToDay(day, key === 'PageUp' ? -1 : 1)
  return null
}

export function MonthPicker({ label, value, min, weekStart = 1, weekNumbers = false, takesFocus = false, onChange }: Props) {
  const t = useT()
  const fmt = makeFormatter(useLocale(), 'UTC')
  const today = todayAt(useNow())
  const picked = value === null ? null : dayOfIso(value)
  const least = min === undefined ? Number.NEGATIVE_INFINITY : dayOfIso(min)
  const [turned, turn] = useState<{ value: string | null; day: number } | null>(null)
  const at = Math.max(turned?.value === value ? turned.day : (picked ?? today), least)
  const wanted = useRef<number | null>(takesFocus ? at : null)
  const first = startOfWeekDay(monthStartDay(at), weekStart)
  const month = ymdOfDay(at).month
  const step = (months: number) => turn({ value, day: Math.max(addMonthsToDay(at, months), least) })
  const move = (event: KeyboardEvent<HTMLElement>) => {
    const next = reached(event.key, at, weekStart)
    if (next === null || event.ctrlKey || event.metaKey || event.altKey) return
    event.preventDefault()
    const day = Math.max(next, least)
    if (day === at) return
    wanted.current = day
    turn({ value, day })
  }
  const takeFocus = (button: HTMLElement | null) => {
    if (!button || wanted.current !== at) return
    wanted.current = null
    button.focus()
  }
  return (
    <div role="group" aria-label={label} data-slot="month-picker" className="px-1 pt-1">
      <div className="flex h-dense items-center pl-1">
        <span aria-live="polite" className="flex-1 truncate text-sm font-medium">{fmt.monthYear(at)}</span>
        <IconButton small icon={ChevronLeftIcon} label={t('plugin.month.earlier')} onClick={() => step(-1)} />
        <IconButton small icon={ChevronRightIcon} label={t('plugin.month.later')} onClick={() => step(1)} />
      </div>
      <div className={cn('mt-1 grid text-center', weekNumbers ? 'grid-cols-8' : 'grid-cols-7')} onKeyDown={move}>
        {weekNumbers ? <span /> : null}
        {daysFrom(first, 7).map((day) => (
          <span key={day} aria-hidden="true" className="h-6 text-xs leading-6 text-subtle uppercase">
            {fmt.weekdayShort(day).slice(0, 1)}
          </span>
        ))}
        {Array.from({ length: WEEKS }, (_, week) => first + week * 7).flatMap((week) => [
          weekNumbers ? (
            <span key={`w${week}`} aria-label={t('plugin.calendar.week', { n: String(isoWeekNumber(week + 3)) })} className="flex items-center justify-center text-xs text-subtle">
              {isoWeekNumber(week + 3)}
            </span>
          ) : null,
          ...daysFrom(week, 7).map((day) => (
            <RowButton
              key={day}
              ref={day === at ? takeFocus : undefined}
              disabled={day < least}
              tabIndex={day === at ? 0 : -1}
              aria-label={fmt.dayLong(day)}
              aria-current={day === today ? 'date' : undefined}
              aria-pressed={day === picked}
              onClick={() => {
                turn({ value, day })
                onChange?.(formatLocalDate(day))
              }}
              className={cn('mx-auto size-7 min-h-0 justify-center rounded-md p-0 text-xs disabled:pointer-events-none disabled:opacity-40 pointer-coarse:size-9', ymdOfDay(day).month !== month && 'text-subtle', day === picked && 'bg-selected font-medium text-selected-foreground', day === today && 'bg-primary font-medium text-primary-foreground hover:bg-primary')}
            >
              {ymdOfDay(day).day}
            </RowButton>
          )),
        ])}
      </div>
    </div>
  )
}
