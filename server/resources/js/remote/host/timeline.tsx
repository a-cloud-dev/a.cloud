import * as v from 'valibot'
import { contract, type PropsOf } from '@a-cloud/ui/contract'
import { useLocale, useT } from '@/i18n'
import { useMinuteClock } from '@/ui/hooks/useMinuteClock'
import { Timeline } from '@/ui/timeline/Timeline'
import { dateOf, dayOf, isoOf, localDay } from '@/ui/timeline/time'
import type { Session } from './session.ts'
import { useMoves } from './useMoves.ts'

type Props = { session: Session; id: number; props: PropsOf<'Timeline'>; events: readonly string[] }

type Row = PropsOf<'Timeline'>['rows'][number]

const dated = ({ start, end, ...row }: Row) => ({ ...row, start: start === undefined ? undefined : dayOf(start), end: end === undefined ? undefined : dayOf(end) })

function formats(locale: string) {
  const format = (options: Intl.DateTimeFormatOptions) => {
    const made = new Intl.DateTimeFormat(locale, { ...options, timeZone: 'UTC' })
    return (day: number) => made.format(dateOf(day))
  }
  const year = format({ year: 'numeric' })
  const percent = new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: 0 })
  return {
    day: format({ day: 'numeric', month: 'short' }),
    dayOfMonth: (day: number) => String(dateOf(day).getUTCDate()),
    month: format({ month: 'long', year: 'numeric' }),
    monthName: format({ month: 'short' }),
    quarter: (day: number) => `Q${Math.floor(dateOf(day).getUTCMonth() / 3) + 1} ${year(day)}`,
    quarterName: (day: number) => `Q${Math.floor(dateOf(day).getUTCMonth() / 3) + 1}`,
    year,
    percent: (share: number) => percent.format(share),
  }
}

export default function RemoteTimeline({ session, id, props, events }: Props) {
  const t = useT()
  const locale = useLocale()
  const now = useMinuteClock()
  const order = () => {
    const held = session.node(id)
    return JSON.stringify(held?.type === 'Timeline' ? held.props.rows.map((row) => [row.id, row.start, row.end]) : [])
  }
  const [sent, move] = useMoves(session, id, `timeline:${id}`, order)
  const moves = new Map(sent.filter((detail) => v.is(contract.Timeline.events.move, detail)).map((detail) => [detail.id, detail]))
  const listens = (name: string) => events.includes(name)

  return (
    <Timeline
      label={props.label}
      column={props.column}
      scale={props.scale}
      today={localDay(now)}
      rows={props.rows.map((row) => dated({ ...row, ...moves.get(row.id) }))}
      links={props.links}
      markers={props.markers?.map(({ date, label }) => ({ day: dayOf(date), label }))}
      empty={props.empty}
      format={formats(locale)}
      texts={{
        help: t('plugin.timeline.help'),
        today: t('plugin.timeline.today'),
        fold: (title) => t('plugin.timeline.fold', { title }),
        unfold: (title) => t('plugin.timeline.unfold', { title }),
        draw: (title) => t('plugin.timeline.draw', { title }),
        show: (title) => t('plugin.timeline.show', { title }),
        linking: (from, to) => t('plugin.timeline.linking', { from, to }),
      }}
      onMove={listens('move') ? (row, span) => move({ id: row, start: isoOf(span.start), end: isoOf(span.end) }) : undefined}
      onOpen={listens('open') ? (row) => void session.emit(id, 'open', row) : undefined}
      onLink={listens('link') ? (from, to) => void session.emit(id, 'link', { from, to }) : undefined}
    />
  )
}
