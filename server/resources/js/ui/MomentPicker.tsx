import { useId, useState, type ComponentProps } from 'react'
import { useLocale, useT } from '@/i18n'
import { Dialog } from './Dialog'
import { useNow } from './hooks/useNow'
import { DateField } from './kit/DateField'
import { formatClockText, isoOf, ymdOfIso, type Clock, type DateLocale } from './kit/dateText'
import { RowButton } from './kit/RowButton'
import { TimeField } from './kit/TimeField'
import { Menu } from './Menu'

const MINUTE = 60_000
const DAY = 1440 * MINUTE
const MORNING = 8 * 60

type NamedMoment = { label: string } & ({ at: string } | { in: number })
type Offered = { id: string; label: string; at: number; beside: string }
type Props = { label: string; choices?: readonly NamedMoment[]; clock?: Clock; onChoose: (at: string) => void }

const momentOf = (choice: NamedMoment, now: number) => ('in' in choice ? now + choice.in * MINUTE : Date.parse(choice.at))
const dayOf = (at: number) => {
  const date = new Date(at)
  return isoOf({ year: date.getFullYear(), month: date.getMonth() + 1, day: date.getDate() })
}

function words(at: number, now: number, locale: DateLocale, clock?: Clock): string {
  const date = new Date(at)
  const time = formatClockText(date.getHours() * 60 + date.getMinutes(), locale, clock)
  if (dayOf(at) === dayOf(now)) return time
  const isNear = at - now < 6 * DAY
  const year = date.getFullYear() === new Date(now).getFullYear() ? undefined : 'numeric'
  return `${date.toLocaleDateString(locale, isNear ? { weekday: 'short' } : { day: 'numeric', month: 'short', year })}, ${time}`
}

function useOffered(choices: readonly NamedMoment[] = [], clock?: Clock): Offered[] {
  const locale = useLocale()
  const now = useNow()
  return choices.flatMap((choice, index) => {
    const at = momentOf(choice, now)
    return at > now ? [{ id: String(index), label: choice.label, at, beside: words(at, now, locale, clock) }] : []
  })
}

function chosen(choice: NamedMoment | undefined, onChoose: (at: string) => void): void {
  if (choice) onChoose(new Date(momentOf(choice, Date.now())).toISOString())
}

export function MomentDialog({ label, choices, clock, onChoose, onClose }: Props & { onClose: () => void }) {
  const t = useT()
  const form = useId()
  const now = useNow()
  const offered = useOffered(choices, clock)
  const [day, setDay] = useState<string | null>(() => dayOf(now + DAY))
  const [minutes, setMinutes] = useState<number | null>(MORNING)
  const ymd = day === null ? null : ymdOfIso(day)
  const at = ymd === null || minutes === null ? null : new Date(ymd.year, ymd.month - 1, ymd.day, 0, minutes)
  const isPast = at !== null && at.getTime() <= now
  return (
    <Dialog title={label} width={400} onClose={onClose} confirm={{ label, form, disabled: at === null || isPast }}>
      {offered.length > 0 ? (
        <ul aria-label={label} className="mb-3 border-b border-border pb-3">
          {offered.map((one) => (
            <li key={one.id}>
              <RowButton onClick={() => chosen(choices?.[Number(one.id)], onChoose)}>
                <span className="min-w-0 flex-1 truncate">{one.label}</span>
                <span className="shrink-0 text-xs text-muted-foreground">{one.beside}</span>
              </RowButton>
            </li>
          ))}
        </ul>
      ) : null}
      <form
        id={form}
        className="grid grid-cols-2 items-start gap-3"
        onSubmit={(event) => {
          event.preventDefault()
          if (at !== null && at.getTime() > Date.now()) onChoose(at.toISOString())
        }}
      >
        <DateField label={t('plugin.moment.day')} value={day} min={dayOf(now)} onChange={setDay} />
        <TimeField label={t('plugin.moment.time')} value={minutes} clock={clock} error={isPast ? t('plugin.moment.past') : undefined} onChange={setMinutes} onClear={() => setMinutes(null)} />
      </form>
    </Dialog>
  )
}

export function MomentMenu({ trigger, ...props }: Props & { trigger: ComponentProps<typeof Menu>['trigger'] }) {
  const { label, choices, clock, onChoose } = props
  const t = useT()
  const offered = useOffered(choices, clock)
  const [isAsking, setAsking] = useState(false)
  const entries = offered.map((one) => ({ id: one.id, label: one.label, shortcut: one.beside, onSelect: () => chosen(choices?.[Number(one.id)], onChoose) }))
  const other = { id: 'other', label: t('plugin.moment.choose'), onSelect: () => setAsking(true) }
  return (
    <>
      <Menu trigger={trigger} entries={entries.length > 0 ? [...entries, { kind: 'separator', id: 'line' }, other] : [other]} />
      {isAsking ? (
        <MomentDialog
          label={label}
          clock={clock}
          onClose={() => setAsking(false)}
          onChoose={(at) => {
            setAsking(false)
            onChoose(at)
          }}
        />
      ) : null}
    </>
  )
}
