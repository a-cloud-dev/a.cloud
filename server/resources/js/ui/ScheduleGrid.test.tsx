import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { ScheduleGrid, type ScheduleEntry, type ScheduleGridProps } from './ScheduleGrid'
import { ScheduleTextContext } from './schedule/context'
import { EntryList } from './schedule/EntryList'
import { makeFormatter } from './schedule/format'
import { itemsOf } from './schedule/items'
import { MonthGrid } from './schedule/MonthGrid'
import { monthWeekStarts } from './schedule/range'
import { dayOfIso } from './schedule/time'

const labels: ScheduleGridProps['labels'] = {
  grid: 'Schedule, {range}',
  cell: '{day}, {count} entries',
  week: 'Week {n}',
  allDay: 'All day',
  more: '{n} more',
  untitled: '(No title)',
  list: 'List',
  empty: 'Nothing here',
  emptyDay: 'Nothing today',
  clocksForward: 'Clocks go forward',
  clocksBack: 'Clocks go back',
  shortDay: '23 h',
  longDay: '25 h',
  earlier: 'Earlier days',
  later: 'Later days',
}

function entry(key: string, start: string, end: string, extra: Partial<ScheduleEntry> = {}): ScheduleEntry {
  return { key, title: `Entry ${key}`, start, end, allDay: false, color: 'blue', state: 'firm', editable: true, ...extra }
}

const base = { date: '2026-06-17', timeZone: 'Europe/Berlin', locale: 'en-GB', labels }

function blocks(html: string): Array<{ key: string; label: string; style: string }> {
  return [...html.matchAll(/<div role="button"[^>]*>/g)].map(([tag]) => ({
    key: /data-occ="([^"]*)"/.exec(tag)?.[1] ?? '',
    label: /aria-label="([^"]*)"/.exec(tag)?.[1] ?? '',
    style: /style="([^"]*)"/.exec(tag)?.[1] ?? '',
  }))
}

describe('ScheduleGrid', () => {
  test('places a timed entry by the wall clock of the shown time zone', () => {
    const entries = [entry('a', '2026-06-17T08:00:00Z', '2026-06-17T09:30:00Z')]
    const berlin = blocks(renderToStaticMarkup(<ScheduleGrid {...base} view="day" entries={entries} hourHeight={48} />))
    const tokyo = blocks(renderToStaticMarkup(<ScheduleGrid {...base} timeZone="Asia/Tokyo" view="day" entries={entries} hourHeight={48} />))
    expect(berlin).toHaveLength(1)
    expect(berlin[0]?.label).toBe('Entry a, 10:00 – 11:30')
    expect(berlin[0]?.style).toContain('top:480px')
    expect(tokyo[0]?.label).toBe('Entry a, 17:00 – 18:30')
    expect(tokyo[0]?.style).toContain('top:816px')
  })

  test('puts overlapping entries side by side and leaves a lone one at full width', () => {
    const html = renderToStaticMarkup(
      <ScheduleGrid
        {...base}
        view="day"
        entries={[entry('a', '2026-06-17T08:00:00Z', '2026-06-17T09:00:00Z'), entry('b', '2026-06-17T08:30:00Z', '2026-06-17T09:30:00Z'), entry('c', '2026-06-17T12:00:00Z', '2026-06-17T13:00:00Z')]}
      />,
    )
    const styles = new Map(blocks(html).map(({ key, style }) => [key, style]))
    expect(styles.get('a')).toContain('left:0%')
    expect(styles.get('b')).toContain('left:50%')
    expect(styles.get('c')).toContain('width:calc(100% - 3px)')
  })

  test('offers handles only on entries that may be changed', () => {
    const one = (editable: boolean) => renderToStaticMarkup(<ScheduleGrid {...base} view="day" entries={[entry('a', '2026-06-17T08:00:00Z', '2026-06-17T09:00:00Z', { editable })]} />)
    expect(one(true)).toContain('data-handle="end"')
    expect(one(false)).not.toContain('data-handle')
  })

  test('shows a week from the chosen first day without the hidden weekdays', () => {
    const head = (props: Partial<ScheduleGridProps>) => [...renderToStaticMarkup(<ScheduleGrid {...base} view="week" entries={[]} {...props} />).matchAll(/data-day="(\d+)"/g)].map((match) => Number(match[1]))
    const monday = dayOfIso('2026-06-15')
    expect(new Set(head({ weekStart: 1 }))).toEqual(new Set([0, 1, 2, 3, 4, 5, 6].map((step) => monday + step)))
    expect(new Set(head({ weekStart: 1, hiddenWeekdays: [6, 7] }))).toEqual(new Set([0, 1, 2, 3, 4].map((step) => monday + step)))
  })

  test('has exactly one entry in the tab order, the selected one when there is one', () => {
    const entries = [entry('a', '2026-06-17T08:00:00Z', '2026-06-17T09:00:00Z'), entry('b', '2026-06-17T10:00:00Z', '2026-06-17T11:00:00Z')]
    const reachable = (selectedKey: string | null) => [...renderToStaticMarkup(<ScheduleGrid {...base} view="day" entries={entries} selectedKey={selectedKey} />).matchAll(/<div role="button" tabindex="0"[^>]*data-occ="([^"]*)"/gi)].map((match) => match[1])
    expect(reachable(null)).toEqual(['a'])
    expect(reachable('b')).toEqual(['b'])
  })

  test('ignores an entry whose times cannot be read instead of failing', () => {
    expect(blocks(renderToStaticMarkup(<ScheduleGrid {...base} view="day" entries={[entry('bad', 'soon', 'later')]} />))).toEqual([])
  })
})

const textOf = () => ({ fmt: makeFormatter('en-GB', 'Europe/Berlin'), labels, zone: 'Europe/Berlin' })
const nothing = () => undefined

describe('month and list of a schedule', () => {
  const entries = [entry('trip', '2026-06-16', '2026-06-19', { allDay: true }), entry('call', '2026-06-17T08:00:00Z', '2026-06-17T09:00:00Z', { title: '' })]

  test('the month draws a long entry once per week, counts it on every day and names an entry without a title', () => {
    const items = itemsOf(entries, 'Europe/Berlin')
    const anchor = dayOfIso('2026-06-17')
    const html = renderToStaticMarkup(
      <ScheduleTextContext value={textOf()}>
        <MonthGrid weekStarts={monthWeekStarts(anchor, 1)} anchorMonth={anchor} now={Date.parse('2026-06-17T10:00:00Z')} items={items} itemMap={new Map(items.map((item) => [item.key, item]))} selectedId={null} compact hiddenWeekdays={[]} weekNumbers={false} canCreate canChange onEmit={nothing} onGotoDay={nothing} onItemKey={nothing} register={nothing} />
      </ScheduleTextContext>,
    )
    expect(blocks(html).map(({ key }) => key).sort()).toEqual(['call', 'trip'])
    expect(html).toContain('Wednesday 17 June, 2 entries')
    expect(html).toContain('Thursday 18 June, 1 entries')
    expect(html).toContain('(No title), 10:00')
  })

  test('the list says plainly when there is nothing', () => {
    const list = (shown: typeof entries) =>
      renderToStaticMarkup(
        <ScheduleTextContext value={textOf()}>
          <EntryList days={[dayOfIso('2026-06-17')]} today={dayOfIso('2026-06-17')} items={itemsOf(shown, 'Europe/Berlin')} emptyText="Nothing here" onOpen={nothing} />
        </ScheduleTextContext>,
      )
    expect(list([])).toContain('Nothing here')
    expect(list(entries)).toContain('Entry trip')
    expect(list(entries)).toContain('(No title)')
  })
})
