import { useReducer } from 'react'
import { useLocale, useT } from '@/i18n'
import { IconButton } from '../Button'
import { TextField } from '../Fields'
import { lazyView } from '../lazyView'
import { InlineInput } from './InlineInput'
import { Popover } from '../Popover'
import { formatDateText, isoOf, parseDateText, ymdOfIso, type DateLocale, type Ymd } from './dateText'
import { CalendarDaysIcon } from 'lucide-react'

const MonthPicker = lazyView(() => import('../MonthPicker').then((module) => module.MonthPicker), <div className="h-60" />)

type Props = { plain?: boolean; placeholder?: string; label: string; value: string | null; onChange: (iso: string | null) => void; openLabel?: string; min?: string; error?: string | null; disabled?: boolean; autoFocus?: boolean }

type State = { text: string | null; anchor: HTMLElement | null }
const merge = (state: State, change: Partial<State>): State => ({ ...state, ...change })

const prettyCache = new Map<DateLocale, Intl.DateTimeFormat>()

function formatPretty(locale: DateLocale, ymd: Ymd): string {
  let fmt = prettyCache.get(locale)
  if (!fmt) {
    fmt = new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' })
    prettyCache.set(locale, fmt)
  }
  return fmt.format(Date.UTC(ymd.year, ymd.month - 1, ymd.day))
}

export function DateField({ plain, placeholder, label, value, onChange, openLabel, min, error, disabled, autoFocus }: Props) {
  const t = useT()
  const locale = useLocale()
  const [state, patch] = useReducer(merge, { text: null, anchor: null })
  const current = value ? ymdOfIso(value) : null
  const pretty = current ? formatPretty(locale, current) : ''
  const text = state.text ?? (current ? (plain ? pretty : formatDateText(current, locale)) : '')
  const commit = (raw: string) => {
    if (state.text === null) return
    const parsed = parseDateText(raw, locale)
    patch({ text: null })
    if (parsed) onChange(isoOf(parsed))
    else if (raw.trim() === '') onChange(null)
  }
  const pick = (iso: string) => {
    onChange(iso)
    patch({ text: null, anchor: null })
  }
  const open = (event: { currentTarget: HTMLElement }) => patch({ anchor: event.currentTarget })
  return (
    <>
      {plain ? (
        <InlineInput
          variant="plain"
          width="100%"
          className="min-w-32"
          autoFocus={autoFocus}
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
          data-date
          className="min-w-36 pointer-coarse:min-w-40"
          autoFocus={autoFocus}
          label={label}
          placeholder={placeholder}
          value={text}
          error={error}
          disabled={disabled}
          onChange={(event) => patch({ text: event.target.value })}
          onBlur={(event) => commit(event.target.value)}
          onKeyDown={(event) => (event.key === 'Enter' ? commit(event.currentTarget.value) : undefined)}
          trailing={<IconButton small icon={CalendarDaysIcon} label={openLabel ?? t('plugin.date.open')} disabled={disabled} onClick={open} />}
        />
      )}
      <Popover target={state.anchor} onOpenChange={() => patch({ anchor: null })} label={label} padding="roomy" restoreFocus={false}>
        <div className="w-56 pointer-coarse:w-70">
          <MonthPicker label={label} value={value} min={min} onChange={pick} />
        </div>
      </Popover>
    </>
  )
}
