import { useRef, useState, useSyncExternalStore, type FocusEvent, type MouseEvent } from 'react'
import * as v from 'valibot'
import { useT } from '@/i18n'
import { contract } from '@a-cloud/ui/contract'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { cn } from '@/ui/shadcn/utils'
import { useRegisterHotkeys } from '@/ui/hotkeys'
import { later } from '@/ui/timers'
import { ScheduleGrid, type ScheduleSpan } from '@/ui/ScheduleGrid'
import { HOUR_HEIGHT } from '@/ui/schedule/hourHeight'
import { CalendarCard } from './calendarCard.tsx'
import { CalendarMenu, entryAt, keyIn, type MenuAsked } from './calendarMenu.tsx'
import { useCalendarHeight } from './calendarPlace.tsx'
import { drawnFrom, entryOf, spanOf, type Entry } from './calendarProps.ts'
import { useAsked } from './useAsked.ts'
import { useDraft } from './draft.ts'
import { sends, useMoved, type PartProps } from './part.ts'

type Opened = { entry: string } | { span: ScheduleSpan; sent: number }

const entryIn = (area: HTMLElement | null, key: string) => area?.querySelector<HTMLElement>(`[data-occ="${CSS.escape(key)}"]`)

function useToldKeys({ session, node }: PartProps<'Calendar'>): void {
  const t = useT()
  const told = [
    ['change', 'shift+arrows', t('plugin.calendar.key.move')],
    ['change', 'alt+shift+arrows', t('plugin.calendar.key.resize')],
    ['delete', 'delete', t('plugin.calendar.key.delete')],
  ] as const
  useRegisterHotkeys(told.filter(([event]) => node.events.includes(event)).map(([, keys, label]) => ({ id: `calendar:${session.plugin.id}:${node.id}:${keys}`, keys, label, group: session.plugin.name, run: null })))
}

export default function RemoteCalendar({ session, node, children: card = [] }: PartProps<'Calendar'>) {
  const { id, props, events } = node
  useToldKeys({ session, node })
  const height = useCalendarHeight()
  const on = sends(session, node)
  const listens = (name: string) => events.includes(name)
  const [hourHeight, setHourHeight] = useDraft(session, id, props.hourHeight ?? HOUR_HEIGHT, listens('zoom'), 'zoom')
  const [turnedTo, ask] = useDraft(session, id, props.date, listens('date'), 'date')
  const [stepped, setStepped] = useState<string | null>(null)
  const [opened, setOpened] = useState<Opened | null>(null)
  const [menuAsked, askMenu] = useState<MenuAsked | null>(null)
  const area = useRef<HTMLElement>(null)
  const ack = useSyncExternalStore(session.subscribe, () => session.state().ack)
  const date = listens('date') ? turnedTo : (stepped ?? props.date)
  const [selected, select] = useDraft(session, id, props.selected ?? null, listens('select'), 'select')
  const subject = props.draft ? null : opened && 'entry' in opened ? opened.entry : (selected ?? null)
  const asked = useAsked(session, { isWanted: card.length > 0 && Boolean(props.draft || opened || selected), covers: useIsPhone(), linked: props.linked === true, dismiss: on('close') })
  const putAway = () => {
    if (subject !== null) later(() => entryIn(area.current, subject)?.focus(), 0)
    setOpened(null)
    asked.close()
  }
  const drawn = opened && 'span' in opened && (opened.sent > ack || card.length > 0) ? { ...opened.span, title: '', color: props.newSignal ?? 'blue' } : null
  const [entries, move] = useMoved<typeof node, Entry>(session, node, {
    items: (held) => held.props.entries,
    order: (entry) => [entry.id, entry.start, entry.end],
    apply: (held, detail) => {
      if (!v.is(contract.Calendar.events.change, detail) || detail.copy) return held
      return held.map((entry) => (entry.id === detail.id ? { ...entry, start: detail.start, end: detail.end, allDay: detail.allDay } : entry))
    },
  })

  const askFor = (event: MouseEvent<HTMLElement>) => {
    const entry = entryAt(event)
    if (!entry) return
    event.preventDefault()
    select(entry.key)
    askMenu(entry)
  }
  const reach = ({ target }: FocusEvent<HTMLElement>) => {
    const key = keyIn(target)
    if (key && key !== selected) select(key)
  }
  const edit = (event: MouseEvent<HTMLElement>) => {
    const entry = entryAt(event)
    if (!entry) return
    setOpened(null)
    session.emit(id, 'edit', entry.key)
  }

  return (
    <section ref={area} data-slot="calendar" aria-label={props.label} className={cn('flex min-w-0 flex-col', height)} onFocus={listens('select') ? reach : undefined} onContextMenu={listens('choose') ? askFor : undefined} onDoubleClick={listens('edit') ? edit : undefined}>
      <ScheduleGrid
        {...drawnFrom(props)}
        date={date}
        entries={entries.map((entry) => entryOf(entry, listens('change') || listens('delete')))}
        selectedKey={selected}
        draft={props.draft ? { ...spanOf(props.draft), title: props.draft.title, color: props.draft.signal ?? 'blue' } : drawn}
        onSelect={select}
        onOpen={
          listens('open')
            ? (entry) => {
                setOpened({ entry })
                session.emit(id, 'open', entry)
              }
            : undefined
        }
        onCreate={
          listens('create')
            ? (span) => setOpened({ span, sent: session.emit(id, 'create', span) })
            : undefined
        }
        onChange={listens('change') ? (entry, span, change) => move({ id: entry, ...span, ...change }, 'change') : undefined}
        onCheck={on('check', (entry: string) => entry)}
        onDelete={on('delete', (entry: string) => entry)}
        hourHeight={hourHeight}
        onHourHeight={listens('zoom') ? setHourHeight : undefined}
        onDate={listens('date') ? ask : setStepped}
        onOpenDay={on('day', (day: string) => day)}
        onListEnd={on('end')}
        onOpenMonth={on('month', (day: string) => day)}
      />
      {menuAsked && props.menu && menuAsked.key === props.selected ? <CalendarMenu key={`${menuAsked.x}:${menuAsked.y}`} session={session} asked={menuAsked} items={props.menu} onChoose={(item) => session.emit(id, 'choose', { id: menuAsked.key, item })} onClose={() => askMenu(null)} /> : null}
      {asked.isShown ? (
        <CalendarCard label={props.label} area={area} subject={subject} onAway={putAway}>
          {card}
        </CalendarCard>
      ) : null}
    </section>
  )
}
