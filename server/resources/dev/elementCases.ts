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

type Case = { children: number[]; wires: WireNode[]; notice?: boolean }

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
  tabs: { children: [2], wires: [[2, 'Tabs', { label: 'Views', items: [{ id: 'a', label: 'Board' }, { id: 'b', label: 'Backlog' }], active: 'a' }, ['change'], []]] },
  table: {
    children: [2],
    wires: [[2, 'Table', { label: 'Issues', selectable: true, columns: [{ key: 'a', title: 'Summary', grow: true }], rows: [{ id: '1', cells: ['Order ropes'], actions: [{ id: 'x', icon: 'trash', label: 'Remove' }] }] }, ['action', 'select'], []]],
  },
  timeline: {
    children: [2],
    wires: [[2, 'Timeline', { label: 'Roadmap', column: 'Work', scale: 'month', rows: [{ id: 'a', title: 'Quay', start: '2027-01-02', end: '2027-02-01' }], markers: [{ date: '2027-01-20', label: 'Release' }] }, [], []]],
  },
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
