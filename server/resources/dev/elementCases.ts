import type { WireNode } from '@a-cloud/ui/protocol'

const tag = (label: string, signal: string, hideOnNarrow = false) => ({ kind: 'tag', label, signal, ...(hideOnNarrow ? { hideOnNarrow } : {}) })
const bug = [{ kind: 'icon', icon: 'bug', label: 'Bug' }]
const person = { kind: 'avatar', name: 'Mira Holt' }

const issue = (id: number, title: string, extra: object = {}): WireNode => [
  id,
  'ListItem',
  { id: `HAR-${id}`, title, leading: bug, trailing: [tag('harbour', 'blue', true), { kind: 'text', text: `HAR-${id}`, tone: 'muted' }, tag('in progress', 'amber'), person], ...extra },
  ['check'],
  [],
]

const titles = ['Order ropes', 'Repaint the fender rail on the north quay before the first ferry of the spring arrives', 'Renew the lamp']

const rows = (id: number, label: string, from: number, extra: object): WireNode[] => [
  [id, 'List', { id: `list-${id}`, label, selectable: true }, ['select'], [...titles.map((_, at) => from + at), from + 3]],
  ...titles.map((title, at) => issue(from + at, title, extra)),
  [from + 3, 'ListItem', { id: `HAR-${from + 3}`, title: 'No marks yet', leading: bug, ...extra }, ['check'], []],
]

const entry = (id: string, title: string, day: string, extra: object = {}) => ({ id, title, start: day, end: day, allDay: true, ...extra })

const at = (id: string, title: string, from: string, to: string, extra: object = {}) => ({ id, title, start: `2027-01-${from}:00Z`, end: `2027-01-${to}:00Z`, ...extra })
const week = (clock: '12' | '24'): WireNode => [
  2,
  'Calendar',
  {
    label: 'Berths',
    view: 'week',
    date: '2027-01-05',
    timeZone: 'UTC',
    clock,
    entries: [
      at('a', 'Call', '04T09:00', '04T09:30'),
      at('b', 'Over noon', '05T11:45', '05T12:15'),
      at('c', 'Dock', '05T09:00', '05T11:00', { detail: 'Quay 4', also: ['teal'] }),
      at('d', 'Pay the ropes', '06T09:00', '06T09:30', { check: 'open' }),
      at('e', 'Order the lamp', '06T13:00', '06T15:00', { check: 'done' }),
      at('f', 'Watch', '07T22:00', '08T02:00', { state: 'tentative' }),
      at('g', 'Tides', '08T09:00', '08T10:00'),
      at('h', 'Pilots', '08T09:30', '08T10:30'),
      at('i', '', '09T09:00', '09T09:30'),
    ],
  },
  ['open', 'check', 'change'],
  [],
]

const beside: WireNode = [
  2,
  'Calendar',
  {
    label: 'Watches',
    view: 'day',
    date: '2027-01-05',
    timeZone: 'UTC',
    sideBySide: true,
    lanes: ['Mira Holt', 'Tomas Reed', 'Ana Sousa', 'Lars Vik', 'Ines Prado'].map((name, index) => ({ id: name, name, busy: index === 1 ? [{ start: '2027-01-05T13:00:00Z', end: '2027-01-05T14:00:00Z' }] : [], ...(index === 2 ? { note: 'Free times not shared' } : {}) })),
    entries: [at('a', 'Handover', '05T09:00', '05T10:00', { lanes: ['Mira Holt', 'Lars Vik'] }), entry('b', 'At sea', '2027-01-05', { end: '2027-01-06', lanes: ['Ines Prado'] })],
  },
  ['open'],
  [],
]
const year: WireNode = [2, 'Calendar', { label: 'Tides', view: 'year', date: '2027-01-05', timeZone: 'UTC', entries: [], counts: { '2027-01-05': 2, '2027-03-14': 1 } }, ['day', 'month', 'date'], []]

const LONG_DAYS = ['2027-01-05', '2027-01-06', '2027-02-02', '2027-02-03']
const longDays: WireNode = [
  2,
  'Calendar',
  {
    label: 'Ferries',
    view: 'list',
    date: '2027-01-05',
    days: 40,
    timeZone: 'UTC',
    entries: LONG_DAYS.flatMap((day) => Array.from({ length: 22 }, (_, hour) => ({ id: `${day}-${hour}`, title: `Ferry ${hour + 1}`, start: `${day}T${String(hour).padStart(2, '0')}:00:00Z`, end: `${day}T${String(hour).padStart(2, '0')}:30:00Z` }))),
  },
  ['open'],
  [],
]

const more = [{ id: 'share', label: 'Share' }]
const paragraph = (text: string) => ({ type: 'paragraph', content: [{ type: 'text', text }] })
const words = {
  type: 'doc',
  content: [paragraph('The fender rail on the north quay is painted.'), paragraph('It needs a day to dry before the first ferry arrives, so please keep the northern berth free until Thursday evening and send the pilots a note about it.'), { type: 'heading', attrs: { level: 2 }, content: [{ type: 'text', text: 'Ropes' }] }, paragraph('Two of them are worn.')],
}

export type Case = { children: number[]; wires: WireNode[]; notice?: boolean; rail?: boolean }

export const CASES: Record<string, Case> = {
  rows: {
    children: [2, 30, 40],
    wires: [
      ...rows(2, 'Backlog', 10, {}),
      ...rows(30, 'One line', 50, { oneLine: true }),
      [40, 'List', { label: 'Without marks' }, [], [41]],
      [41, 'ListItem', { title: 'A row without marks' }, [], []],
    ],
  },
  kept: {
    children: [2, 40, 30],
    wires: [
      [2, 'List', { label: 'Trash' }, [], [10, 11]],
      [40, 'List', { label: 'Plans' }, [], [41]],
      [41, 'ListItem', { title: 'Mooring plan', actions: [{ id: 'restore', icon: 'restore', label: 'Restore it with every entry, Mooring plan', text: 'Restore it with every entry' }] }, ['action'], []],
      ...['Tide tables', titles[1]].map((title, at): WireNode => [10 + at, 'ListItem', { title, description: 'Pier · deleted today', actions: [{ id: 'restore', icon: 'restore', label: `Restore ${title}`, text: 'Restore' }, { id: 'drop', icon: 'trash', label: `Delete ${title}`, danger: true }] }, ['action'], []]),
      [30, 'List', { label: 'More', loading: true }, [], []],
    ],
  },
  hidden: {
    children: [2],
    wires: [
      [2, 'List', { label: 'Pages' }, [], [10, 11]],
      ...['Pier', 'Quay'].map((title, at): WireNode => [10 + at, 'ListItem', { title, trailing: [tag('harbour', 'blue', true), tag('open', 'amber', true)] }, ['press'], at === 0 ? [20] : []]),
      [20, 'Callout', { tone: 'warning', title: 'Delete Pier for good?' }, [], []],
    ],
  },
  block: {
    children: [2],
    wires: [[2, 'RichText', { label: 'Page', value: { type: 'doc', content: [{ type: 'appBlock', attrs: { key: 'pages' } }, { type: 'appBlock', attrs: { key: 'none' } }] }, blocks: [{ key: 'pages', label: 'Pages', links: [{ title: 'Tide tables', to: '/pages/3', note: 'changed today' }] }, { key: 'none', label: 'Tasks', empty: 'No tasks yet' }] }, [], []]],
  },
  facts: {
    children: [2],
    wires: [[2, 'Section', { title: 'Contact', hint: 'How to reach her', facts: ['mira@example.org', '+43 660 0000000', 'Harbour master', 'Northern office'].map((label) => tag(label, 'blue')) }, [], []]],
  },
  rail: {
    children: [2, 10, 20],
    rail: true,
    wires: [
      [2, 'NavSection', {}, [], [3]],
      [3, 'MonthPicker', { label: 'Go to a day', value: '2027-01-05' }, ['change'], []],
      [10, 'NavSection', {}, [], [11]],
      [11, 'NavItem', { label: 'Harbour', icon: 'people', to: '/harbour', menu: more }, ['choose'], []],
      [20, 'NavSection', { title: 'Calendars' }, [], [21, 22, 23]],
      [21, 'NavItem', { label: 'Tides of the northern harbour', signal: 'teal', pressed: true, menu: more }, ['press', 'choose'], []],
      [22, 'NavItem', { label: 'Ferries', signal: 'red', menu: more }, ['press', 'choose'], []],
      [23, 'NavItem', { label: 'Holidays', signal: 'amber', pressed: true, menu: more, problem: { text: 'The address does not answer', action: 'Try again' } }, ['press', 'choose', 'problem'], []],
    ],
  },
  comment: { children: [2, 3], wires: [[2, 'RichText', { label: 'Comment', value: words, readOnly: true }, [], []], [3, 'Text', {}, [], ['Below']]] },
  description: { children: [2, 3], wires: [[2, 'RichText', { label: 'Description', value: words }, ['save'], []], [3, 'Text', {}, [], ['Below']]] },
  undescribed: { children: [2, 3], wires: [[2, 'RichText', { label: 'Description', value: null }, ['save'], []], [3, 'Text', {}, [], ['Below']]] },
  composer: { children: [2, 3], wires: [[2, 'RichText', { label: 'Message', value: null }, ['change'], []], [3, 'Text', {}, [], ['Below']]] },
  letter: { children: [2, 3], wires: [[2, 'RichText', { label: 'Message', value: null, tools: 'below' }, ['change'], []], [3, 'Text', {}, [], ['Below']]] },
  tabs: { children: [2], wires: [[2, 'Tabs', { label: 'Views', items: [{ id: 'a', label: 'Board' }, { id: 'b', label: 'Backlog' }], active: 'a' }, ['change'], []]] },
  table: {
    children: [2],
    wires: [[2, 'Table', { label: 'Issues', selectable: true, columns: [{ key: 'a', title: 'Summary', grow: true }], rows: [{ id: '1', cells: ['Order ropes'], actions: [{ id: 'x', icon: 'trash', label: 'Remove' }] }] }, ['action', 'select'], []]],
  },
  timeline: {
    children: [2],
    wires: [[2, 'Timeline', { label: 'Roadmap', column: 'Work', scale: 'month', rows: [{ id: 'a', title: 'Quay', start: '2027-01-02', end: '2027-02-01' }], markers: [{ date: '2027-01-20', label: 'Release' }] }, [], []]],
  },
  week: { children: [2, 3], wires: [week('12'), [3, 'Text', {}, [], ['Below']]] },
  form: {
    children: [2],
    wires: [
      [2, 'Stack', { gap: 4 }, [], [3, 6, 9, 12]],
      [3, 'Row', { gap: 2 }, [], [4, 5]],
      [4, 'DateField', { label: 'Start', value: '2027-01-05' }, ['change'], []],
      [5, 'TimeField', { label: 'Start time', value: '16:00', clock: '24' }, ['change'], []],
      [6, 'Row', { gap: 1 }, [], [7, 8]],
      [7, 'Select', { label: 'Notice', value: 'a', options: [{ value: 'a', label: 'An hour before' }] }, ['change'], []],
      [8, 'IconButton', { icon: 'close', label: 'Remove' }, ['press'], []],
      [9, 'Row', { gap: 1 }, [], [10, 11]],
      [10, 'Select', { label: 'Time zone', search: true, value: 'a', options: [{ value: 'a', label: 'Europe/Lisbon' }] }, ['change'], []],
      [11, 'IconButton', { icon: 'close', label: 'Own zone' }, ['press'], []],
      [12, 'RichText', { label: 'Notes', value: null, placeholder: 'Add notes', variant: 'field' }, ['change'], []],
    ],
  },
  beside: { children: [2], wires: [beside] },
  year: { children: [2], wires: [year] },
  'long-days': { children: [2], wires: [longDays] },
  paper: { children: [2, 3], wires: [week('24'), [3, 'Print', { title: 'January 2027' }, [], [4]], [4, 'Calendar', { ...week('24')[2] }, [], []]] },
  'week-24': { children: [2], wires: [week('24')] },
  calendar: {
    children: [2],
    wires: [
      [2, 'Calendar', { label: 'Team', view: 'month', date: '2027-01-05', timeZone: 'UTC', entries: [entry('a', 'Dry dock', '2027-01-05'), entry('b', 'Inspection', '2027-01-05'), { id: 'c', title: 'Call', start: '2027-01-05T09:00:00Z', end: '2027-01-05T10:00:00Z' }] }, ['open'], []],
    ],
  },
}

for (const name of ['calendar', 'table', 'timeline'] as const) {
  const found = CASES[name]
  if (found) CASES[`called-${name}`] = { ...found, notice: true }
}
