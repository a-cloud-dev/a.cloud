import type { WireNode } from '@a-cloud/ui/protocol'
import type { Case } from './elementCases'

const paragraph = (text: string) => ({ type: 'doc', content: [{ type: 'paragraph', content: [{ type: 'text', text }] }] })
const said = (id: number, author: string, at: string, text: string, rest: number[] = []): WireNode[] => [
  [id, 'Comment', { author, at }, [], [id + 1, ...rest]],
  [id + 1, 'RichText', { label: 'Comment', value: paragraph(text), readOnly: true }, [], []],
]
const card = (id: string, column: string, title: string, label: string, signal: string, person: string) => ({ id, column, title, leading: [{ kind: 'text', text: id, tone: 'muted' }], marks: [{ kind: 'tag', label, signal }], trailing: [{ kind: 'avatar', name: person }] })
const row = (id: string, title: string, start: string, end: string, extra: object = {}) => ({ id, title, start, end, ...extra })
const berth = (id: string, name: string, state: string, signal: string, person: string) => ({ id, cells: [name, { kind: 'tag', label: state, signal }, [{ kind: 'avatar', name: person }, { kind: 'text', text: person }]] })

export const GUIDE_CASES: Record<string, Case> = {
  'guide-access': {
    children: [2],
    wires: [
      [2, 'Access', {
        roles: [{ value: 'read', label: 'Can read' }, { value: 'write', label: 'Can change' }],
        owner: { id: 'user:1', title: 'Mira Holt' },
        entries: [{ id: 'user:2', title: 'Tomas Reed', role: 'write' }, { id: 'group:3', title: 'Pilots', group: true, role: 'read' }],
        found: { query: '', people: [] },
      }, ['add', 'role', 'remove', 'search'], []],
    ],
  },
  'guide-comments': {
    children: [2, 20],
    wires: [
      ...said(2, 'Mira Holt', '2027-01-04T09:00:00Z', 'The fender rail on the north quay is painted.', [6, 10]),
      [6, 'Reactions', { given: [{ sign: '👍', count: 3, mine: true, people: ['Ana Sousa', 'Lars Vik'] }, { sign: '🎉', count: 1, mine: false, people: ['Ines Prado'] }] }, ['react'], []],
      ...said(10, 'Tomas Reed', '2027-01-04T10:20:00Z', 'It needs a day to dry. I keep the northern berth free.'),
      [20, 'RichText', { label: 'Your comment', value: null, placeholder: 'Write a comment', variant: 'field', tools: 'marked' }, ['change'], []],
    ],
  },
  'guide-files': {
    children: [2],
    wires: [[2, 'Attachments', { label: 'Attached files', files: [{ id: '1', name: 'Berth plan.pdf', size: 482_000 }, { id: '2', name: 'Tide tables.xlsx', size: 38_400 }, { id: '3', name: 'Letter to the pilots.docx', size: 21_700 }] }, ['open', 'remove'], []]],
  },
  'guide-board': {
    children: [2],
    wires: [
      [2, 'Board', {
        label: 'Sprint',
        columns: [{ id: 'todo', title: 'To do', signal: 'gray', add: 'Add to To do' }, { id: 'doing', title: 'In progress', signal: 'amber', limit: 2 }, { id: 'done', title: 'Done', signal: 'green' }],
        cards: [
          card('HAR-4', 'todo', 'Print the list of arrivals', 'ports', 'blue', 'Mira Holt'),
          card('HAR-6', 'todo', 'Order ropes', 'stores', 'teal', 'Ana Sousa'),
          card('HAR-7', 'doing', 'Draw the berth plan', 'ports', 'blue', 'Tomas Reed'),
          card('HAR-2', 'done', 'Renew the lamp', 'quay', 'violet', 'Lars Vik'),
        ],
      }, ['open', 'add', 'move'], []],
    ],
  },
  'guide-chart': {
    children: [2],
    wires: [
      [2, 'Chart', {
        label: 'Burndown of sprint 4',
        kind: 'line',
        x: { kind: 'days', label: 'Day', values: ['2027-01-04', '2027-01-05', '2027-01-06', '2027-01-07', '2027-01-08'] },
        series: [{ id: 'left', label: 'Story points left', signal: 'blue', values: [21, 18, 13, 8, null] }],
        target: { label: 'Ideal', values: [21, 16, 10.5, 5, 0] },
      }, [], []],
    ],
  },
  'guide-timeline': {
    children: [2],
    wires: [
      [2, 'Timeline', {
        label: 'Roadmap',
        column: 'Issue',
        scale: 'month',
        rows: [
          row('HAR-1', 'Harbour app', '2027-01-04', '2027-03-12', { signal: 'violet', progress: 0.4 }),
          row('HAR-4', 'List of arrivals', '2027-01-11', '2027-01-29', { parent: 'HAR-1', signal: 'blue' }),
          row('HAR-7', 'Berth plan', '2027-02-01', '2027-02-26', { parent: 'HAR-1', signal: 'teal' }),
        ],
        links: [{ source: 'HAR-4', target: 'HAR-7' }],
        markers: [{ date: '2027-03-01', label: '1.0' }],
      }, ['move', 'open'], []],
    ],
  },
  'guide-graph': {
    children: [2],
    wires: [
      [2, 'Graph', {
        label: 'Workflow of the issues',
        nodes: [{ id: 'todo', label: 'To do', signal: 'gray', x: 0, y: 0 }, { id: 'doing', label: 'In progress', signal: 'blue', x: 260, y: 0 }, { id: 'done', label: 'Done', signal: 'green', x: 520, y: 0 }],
        edges: [{ source: 'todo', target: 'doing', label: 'Start' }, { source: 'doing', target: 'done', label: 'Finish' }],
      }, [], []],
    ],
  },
  'guide-properties': {
    children: [2],
    wires: [
      [2, 'Properties', {}, [], [3, 5, 7, 9]],
      [3, 'Property', { label: 'Status' }, [], [4]],
      [4, 'Select', { label: 'Status', value: 'todo', options: [{ value: 'todo', label: 'To do', signal: 'gray' }] }, ['change'], []],
      [5, 'Property', { label: 'Labels' }, [], [6]],
      [6, 'MultiSelectField', { label: 'Labels', values: ['ports'], options: [{ value: 'ports', label: 'ports' }] }, ['change'], []],
      [7, 'Property', { label: 'Due' }, [], [8]],
      [8, 'DateField', { label: 'Due', value: '2027-01-29' }, ['change'], []],
      [9, 'Property', { label: 'Points' }, [], [10]],
      [10, 'TextField', { label: 'Points', value: '3' }, ['commit'], []],
    ],
  },
  'guide-table': {
    children: [2],
    wires: [
      [2, 'Table', {
        label: 'Berths',
        selectable: true,
        columns: [{ key: 'name', title: 'Berth', grow: true }, { key: 'state', title: 'State' }, { key: 'who', title: 'Harbour master' }],
        rows: [berth('1', 'North quay 1', 'free', 'green', 'Mira Holt'), berth('2', 'North quay 2', 'taken', 'amber', 'Tomas Reed'), berth('3', 'Pier B', 'closed', 'red', 'Ana Sousa')],
      }, ['select', 'press'], []],
    ],
  },
  'guide-text': {
    children: [2],
    wires: [[2, 'RichText', { label: 'Text', value: { type: 'doc', content: [{ type: 'heading', attrs: { level: 2 }, content: [{ type: 'text', text: 'Winter' }] }, ...paragraph('Boats stay at pier B until April.').content, ...['Check the ropes every Monday', 'Write down the water level'].map((text) => ({ ...paragraph(text).content[0], attrs: { list: { level: 0, kind: 'bullet', format: 'bullet', text: '•' } } }))] } }, ['change'], []]],
  },
}
