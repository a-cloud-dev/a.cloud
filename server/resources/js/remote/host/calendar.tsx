import { use, useState } from 'react'
import * as v from 'valibot'
import { contract, type PropsOf } from '@a-cloud/ui/contract'
import { useLocale, useT } from '@/i18n'
import { focusEntry, withRoom } from '@/ui/schedule/beside'
import { Popover } from '@/ui/Popover'
import { cn } from '@/ui/shadcn/utils'
import { later } from '@/ui/timers'
import { ScheduleGrid, type ScheduleAnchor, type ScheduleEntry, type ScheduleSpan } from '@/ui/ScheduleGrid'
import { useDraft } from './draft.ts'
import { Filled } from './named.ts'
import { sends, useMoved, type PartProps } from './part.ts'

type Entry = PropsOf<'Calendar'>['entries'][number]

const spanOf = ({ start, end, allDay }: { start: string; end: string; allDay?: boolean }): ScheduleSpan => ({ start, end, allDay: allDay ?? false })

const entryOf = (entry: Entry, changes: boolean): ScheduleEntry => ({
  ...spanOf(entry),
  key: entry.id,
  title: entry.title,
  color: entry.signal ?? 'blue',
  state: entry.state ?? 'firm',
  editable: changes && (entry.editable ?? true),
  declined: entry.declined,
  detail: entry.detail,
})

function useLabels() {
  const t = useT()
  return {
    grid: t('plugin.calendar.grid', { range: '{range}' }),
    cell: t('plugin.calendar.cell', { day: '{day}', count: '{count}' }),
    week: t('plugin.calendar.week', { n: '{n}' }),
    allDay: t('plugin.calendar.allDay'),
    more: t('plugin.calendar.more', { n: '{n}' }),
    untitled: t('plugin.calendar.untitled'),
    list: t('plugin.calendar.list'),
    empty: t('plugin.calendar.empty'),
    emptyDay: t('plugin.calendar.emptyDay'),
    clocksForward: t('plugin.calendar.clocksForward'),
    clocksBack: t('plugin.calendar.clocksBack'),
    shortDay: t('plugin.calendar.shortDay'),
    longDay: t('plugin.calendar.longDay'),
    earlier: t('plugin.calendar.earlier'),
    later: t('plugin.calendar.later'),
  }
}

export default function RemoteCalendar({ session, node, children: card = [] }: PartProps<'Calendar'>) {
  const { id, props, events } = node
  const filled = use(Filled)
  const on = sends(session, node)
  const locale = useLocale()
  const labels = useLabels()
  const listens = (name: string) => events.includes(name)
  const [asked, ask] = useDraft(session, id, props.date, listens('date'), 'date')
  const [stepped, setStepped] = useState<string | null>(null)
  const [opened, setOpened] = useState<{ at: ScheduleAnchor; entry?: string } | null>(null)
  const date = listens('date') ? asked : (stepped ?? props.date)
  const showAt = (at: ScheduleAnchor, entry?: string) => later(() => setOpened({ at: withRoom(at), entry }), 0)
  const putAway = () => {
    const back = opened?.entry
    if (back) later(() => focusEntry(back), 0)
    setOpened(null)
    on('close')?.()
  }
  const [selected, select] = useDraft(session, id, props.selected ?? null, listens('select'), 'select')
  const [entries, move] = useMoved<typeof node, Entry>(session, node, {
    items: (held) => held.props.entries,
    order: (entry) => [entry.id, entry.start, entry.end],
    apply: (held, detail) => {
      if (!v.is(contract.Calendar.events.change, detail) || detail.copy) return held
      return held.map((entry) => (entry.id === detail.id ? { ...entry, start: detail.start, end: detail.end, allDay: detail.allDay } : entry))
    },
  })

  return (
    <section data-slot="calendar" aria-label={props.label} className={cn('flex min-w-0 flex-col', filled ? 'min-h-0 flex-1' : 'h-[max(24rem,calc(100dvh-14rem))]')}>
      <ScheduleGrid
        view={props.view}
        date={date}
        entries={entries.map((entry) => entryOf(entry, listens('change') || listens('delete')))}
        timeZone={props.timeZone ?? Intl.DateTimeFormat().resolvedOptions().timeZone}
        secondTimeZone={props.secondTimeZone}
        locale={locale}
        labels={labels}
        selectedKey={selected}
        draft={props.draft ? { ...spanOf(props.draft), title: props.draft.title, color: props.draft.signal ?? 'blue' } : null}
        suggestion={props.suggestion ? spanOf(props.suggestion) : null}
        newColor={props.newSignal}
        lanes={props.lanes?.map((lane) => ({ key: lane.id, name: lane.name, color: lane.signal ?? 'gray', open: lane.open ?? [], busy: lane.busy.map((busy) => ({ start: busy.start, end: busy.end, tentative: busy.tentative ?? false })) }))}
        weekStart={props.weekStart}
        hiddenWeekdays={props.hiddenWeekdays}
        workHours={props.workHours ? { startMinute: props.workHours.from, endMinute: props.workHours.to, weekdays: props.workHours.weekdays } : undefined}
        weekNumbers={props.weekNumbers}
        onSelect={select}
        onOpen={
          listens('open')
            ? (entry, at) => {
                showAt(at, entry)
                session.emit(id, 'open', entry)
              }
            : undefined
        }
        onCreate={
          listens('create')
            ? (span, at) => {
                showAt(at)
                session.emit(id, 'create', span)
              }
            : undefined
        }
        onChange={listens('change') ? (entry, span, change) => move({ id: entry, ...span, ...change }, 'change') : undefined}
        onDelete={on('delete', (entry: string) => entry)}
        onDate={listens('date') ? ask : setStepped}
        onOpenDay={on('day', (day: string) => day)}
      />
      {card.length > 0 ? (
        <Popover target={opened?.at ?? null} side={opened?.at.side} label={props.label} size="panel" padding="roomy" onOpenChange={(open) => (open ? undefined : putAway())}>
          {card}
        </Popover>
      ) : null}
    </section>
  )
}
