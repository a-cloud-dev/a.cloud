import { useReducer } from 'react'
import { IconButton } from '../Button'
import { TextField } from '../Fields'
import { cn } from '../shadcn/utils'
import { InlineInput } from './InlineInput'
import { Surface } from './Surface'
import { formatDateText, isoOf, parseDateText, ymdOfIso, type DateLocale, type Ymd } from './dateText'
import { CalendarDaysIcon, ChevronLeftIcon, ChevronRightIcon } from 'lucide-react'

type Props = { compact?: boolean; bare?: boolean; plain?: boolean; placeholder?: string; locale: DateLocale; label: string; value: string | null; onChange: (iso: string | null) => void; openLabel: string; min?: string; error?: string | null; disabled?: boolean }

type State = { text: string | null; anchor: HTMLElement | null; shown: { year: number; month: number } | null }
const merge = (state: State, change: Partial<State>): State => ({ ...state, ...change })

function daysOf(year: number, month: number): Array<Ymd | null> {
  const first = new Date(Date.UTC(year, month - 1, 1))
  const offset = (first.getUTCDay() + 6) % 7
  const count = new Date(Date.UTC(year, month, 0)).getUTCDate()
  return [...Array.from({ length: offset }, () => null), ...Array.from({ length: count }, (_, index) => ({ year, month, day: index + 1 }))]
}

const prettyCache = new Map<DateLocale, Intl.DateTimeFormat>()
const monthCache = new Map<DateLocale, Intl.DateTimeFormat>()
const weekdayCache = new Map<DateLocale, readonly string[]>()

function formatPretty(locale: DateLocale, ymd: Ymd): string {
  let fmt = prettyCache.get(locale)
  if (!fmt) {
    fmt = new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' })
    prettyCache.set(locale, fmt)
  }
  return fmt.format(Date.UTC(ymd.year, ymd.month - 1, ymd.day))
}

function formatMonth(locale: DateLocale, year: number, month: number): string {
  let fmt = monthCache.get(locale)
  if (!fmt) {
    fmt = new Intl.DateTimeFormat(locale, { month: 'long', year: 'numeric', timeZone: 'UTC' })
    monthCache.set(locale, fmt)
  }
  return fmt.format(Date.UTC(year, month - 1, 1))
}

function weekdaysOf(locale: DateLocale): readonly string[] {
  const cached = weekdayCache.get(locale)
  if (cached) return cached
  const fmt = new Intl.DateTimeFormat(locale, { weekday: 'narrow', timeZone: 'UTC' })
  const list = Array.from({ length: 7 }, (_, index) => fmt.format(Date.UTC(2026, 11, 14 + index)))
  weekdayCache.set(locale, list)
  return list
}

export function DateField({ compact, bare, plain, placeholder, locale, label, value, onChange, openLabel, min, error, disabled }: Props) {
  const [state, patch] = useReducer(merge, { text: null, anchor: null, shown: null })
  const current = value ? ymdOfIso(value) : null
  const pretty = current ? formatPretty(locale, current) : ''
  const text = state.text ?? (current ? (compact || plain ? pretty : formatDateText(current, locale)) : '')
  const shown = state.shown ?? (current ? { year: current.year, month: current.month } : { year: new Date().getFullYear(), month: new Date().getMonth() + 1 })
  const names = formatMonth(locale, shown.year, shown.month)
  const weekdays = weekdaysOf(locale)
  const step = (delta: number) => {
    const date = new Date(Date.UTC(shown.year, shown.month - 1 + delta, 1))
    patch({ shown: { year: date.getUTCFullYear(), month: date.getUTCMonth() + 1 } })
  }
  const commit = (raw: string) => {
    const parsed = parseDateText(raw, locale)
    patch({ text: null })
    if (parsed) onChange(isoOf(parsed))
    else if (raw.trim() === '') onChange(null)
  }
  const open = (event: { currentTarget: HTMLElement }) => patch({ anchor: event.currentTarget })
  return (
    <>
      {plain ? (
        <InlineInput
          variant="plain"
          width="100%"
          label={label}
          disabled={disabled}
          placeholder={placeholder}
          value={text}
          onChange={(event) => patch({ text: event.target.value })}
          onBlur={(event) => (event.target instanceof HTMLInputElement ? commit(event.target.value) : undefined)}
          onKeyDown={(event) => (event.key === 'Enter' && event.target instanceof HTMLInputElement ? commit(event.target.value) : undefined)}
          onClick={open}
        />
      ) : (
        <TextField
          filled={compact || bare}
          label={label}
          value={text}
          error={error}
          disabled={disabled}
          onChange={(event) => patch({ text: event.target.value })}
          onBlur={(event) => commit(event.target.value)}
          onKeyDown={(event) => (event.key === 'Enter' ? commit(event.currentTarget.value) : undefined)}
          onClick={compact ? open : undefined}
          trailing={compact ? undefined : <IconButton small icon={CalendarDaysIcon} label={openLabel} disabled={disabled} onClick={open} />}
        />
      )}
      <Surface open={state.anchor !== null} anchor={state.anchor} onClose={() => patch({ anchor: null })} label={label} padding={12} restoreFocus={false}>
        <div className="w-63">
          <div className="mb-2 flex items-center gap-1">
            <span className="flex-1 text-base font-medium">{names}</span>
            <IconButton small icon={ChevronLeftIcon} label="‹" onClick={() => step(-1)} />
            <IconButton small icon={ChevronRightIcon} label="›" onClick={() => step(1)} />
          </div>
          <div className="grid grid-cols-7 gap-y-0.5 text-center">
            {weekdays.map((name, index) => (
              <span key={index} className="text-xs leading-control text-subtle">
                {name}
              </span>
            ))}
            {daysOf(shown.year, shown.month).map((day, index) => {
              if (day === null) return <span key={`e${index}`} />
              const picked = current !== null && isoOf(current) === isoOf(day)
              return (
                <button
                  key={day.day}
                  type="button"
                  disabled={min !== undefined && isoOf(day) < min}
                  onClick={() => {
                    onChange(isoOf(day))
                    patch({ anchor: null, text: null })
                  }}
                  aria-label={formatDateText(day, locale)}
                  aria-pressed={picked}
                  className={cn('mx-auto size-control cursor-pointer rounded-md text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring/40 disabled:pointer-events-none disabled:opacity-40', picked ? 'bg-primary text-primary-foreground' : 'text-foreground hover:bg-accent')}
                >
                  {day.day}
                </button>
              )
            })}
          </div>
        </div>
      </Surface>
    </>
  )
}
