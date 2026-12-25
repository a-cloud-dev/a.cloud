import * as v from 'valibot'
import { contract, type PropsOf } from '@a-cloud/ui/contract'
import { useLocale, useT } from '@/i18n'
import { useMinuteClock } from '@/ui/hooks/useMinuteClock'
import { reordered } from '@/ui/timeline/reorder'
import { Timeline } from '@/ui/timeline/Timeline'
import { dateOf, dayOf, isoOf, localDay } from '@/ui/timeline/time'
import { sends, useMoved, type PartProps } from './part.ts'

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

export default function RemoteTimeline({ session, node }: PartProps<'Timeline'>) {
  const { props } = node
  const t = useT()
  const locale = useLocale()
  const now = useMinuteClock()
  const [rows, move] = useMoved<typeof node, Row>(session, node, {
    items: (held) => held.props.rows,
    order: ({ id, parent, start, end }) => [id, parent, start, end],
    apply: (held, detail) => {
      if (v.is(contract.Timeline.events.reorder, detail)) return reordered(held, detail)
      if (v.is(contract.Timeline.events.move, detail)) return held.map((row) => (row.id === detail.id ? { ...row, ...detail } : row))
      return held
    },
  })
  const on = sends(session, node)

  return (
    <Timeline
      label={props.label}
      column={props.column}
      scale={props.scale}
      today={localDay(now)}
      rows={rows.map(dated)}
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
        unlink: (from, to) => t('plugin.timeline.unlink', { from, to }),
        moved: (title) => t('plugin.timeline.moved', { title }),
        scale: t('plugin.timeline.scale'),
        week: t('plugin.timeline.week'),
        month: t('plugin.timeline.month'),
        quarter: t('plugin.timeline.quarter'),
      }}
      onMove={node.events.includes('move') ? (row, span) => move({ id: row, start: isoOf(span.start), end: isoOf(span.end) }) : undefined}
      onOpen={on('open', (row: string) => row)}
      onLink={on('link', (from: string, to: string) => ({ from, to }))}
      onUnlink={on('unlink', (from: string, to: string) => ({ from, to }))}
      onReorder={node.events.includes('reorder') ? (next) => move(next, 'reorder') : undefined}
      onScale={on('scale', (scale: string) => scale)}
    />
  )
}
