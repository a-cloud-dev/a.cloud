import type { Case } from './elementCases'

const BRANCHES = 50
const LEAVES = 99

const branches = Array.from({ length: BRANCHES }, (_, at) => ({ key: `quay-${at + 1}`, title: `Quay ${at + 1}`, mark: '⚓' }))
const pages = branches.flatMap((branch) => [branch, ...Array.from({ length: LEAVES }, (_, at) => ({ key: `${branch.key}-berth-${at + 1}`, parent: branch.key, title: `${branch.title}, berth ${at + 1}` }))])

const labels = ['ports', 'stores', 'pilots', 'winter'].map((name) => ({ value: name, label: name }))
const command = (id: string, label: string, icon: string, more: object = {}) => ({ kind: 'button', id, label, icon, ...more })

const star = (pressed: boolean) => [{ id: 'star', icon: 'star', label: 'Star', pressed }, { id: 'plan', icon: 'calendar', label: 'Plan' }]
const task = (id: number, title: string, more: object = {}): Case['wires'][number] => [id, 'ListItem', { id: String(id), title, checked: false, actions: star(id === 10), trailing: [{ kind: 'date', value: '2026-07-01' }], ...more }, ['check', 'action', 'rename', 'indent'], []]

const booked = (id: string, title: string, icon: string, from: string, to: string, more: object = {}) => ({ id, title, icon, start: `2027-01-${from}:00Z`, end: `2027-01-${to}:00Z`, ...more })
const booking = [
  booked('leave', 'Lea is on leave', 'bookmark', '05T00:00', '05T00:00', { start: '2027-01-05', end: '2027-01-07', allDay: true, signal: 'green' }),
  booked('call', 'Call the pilots about the tide', 'phone', '05T09:00', '05T11:00'),
  booked('short', 'Handover', 'comment', '06T09:00', '06T09:30', { signal: 'amber' }),
  booked('one', 'Crane', 'link', '07T09:00', '07T10:00'),
  booked('two', 'Ropes', 'file', '07T09:00', '07T10:00', { signal: 'violet' }),
  booked('three', 'Paint', 'star', '07T09:00', '07T10:00', { signal: 'green' }),
]
const schedule = (view: string, more: object = {}): Case => ({ children: [2], wires: [[2, 'Calendar', { label: 'Harbour', view, date: '2027-01-05', timeZone: 'UTC', entries: booking, ...more }, ['open'], []]] })

export const KIT_CASES: Record<string, Case> = {
  'entries-week': schedule('week'),
  'entries-month': schedule('month'),
  'entries-list': schedule('list', { days: 7 }),
  folder: { children: [2], wires: [[2, 'FilePicker', { label: 'Choose a folder', open: true, kind: 'folder', write: 'needed' }, ['choose', 'close'], []]] },
  crew: {
    children: [2, 20],
    wires: [
      [2, 'List', { label: 'Crew' }, [], [10, 11, 12]],
      ...['Mira Holt', 'Tomas Reed', 'Ana Sousa'].map((name, at): Case['wires'][number] => [10 + at, 'ListItem', { title: name, description: at === 1 ? 'Pilot of the north quay' : undefined, leading: [{ kind: 'avatar', name }] }, ['press'], []]),
      [20, 'Menu', { label: 'More', items: [{ id: 'berth', label: 'Berth', icon: 'bookmark', to: '/berths/4' }, { id: 'map', label: 'Map', icon: 'link', to: 'https://maps.example.org/' }, { id: 'drop', label: 'Delete', icon: 'trash', danger: true }] }, ['choose'], []],
    ],
  },
  guests: {
    children: [2],
    wires: [[2, 'PeopleField', { label: 'Guests', value: [], found: { query: 'cr', people: [{ id: 'crew', title: 'Crew', description: 'crew@harbour.example', blocked: '104 people, at most 99' }, { id: 'cruz', title: 'Cruz Vega', description: 'cruz@harbour.example' }] } }, ['change', 'search'], []]],
  },
  pages: {
    rail: true,
    children: [2],
    wires: [[2, 'ListColumn', { label: 'Harbour' }, [], [3]], [3, 'Tree', { label: 'Pages', nodes: pages, current: 'quay-30-berth-50' }, ['open', 'move', 'add'], []]],
  },
  asking: {
    children: [2],
    wires: [
      [2, 'Dialog', { title: 'Leave the harbour?', description: 'The berth is given to the next boat.', open: true, confirm: { label: 'Leave' }, cancel: 'Stay moored' }, ['confirm', 'close'], []],
    ],
  },
  sharing: {
    children: [2],
    wires: [
      [2, 'Dialog', { title: 'Share the berth plan', open: true, cancel: 'Done' }, ['close'], [3]],
      [3, 'Switch', { label: 'Pilots may read it', checked: true }, ['change'], []],
    ],
  },
  callouts: {
    children: [2, 5],
    wires: [
      [2, 'Callout', { tone: 'warning', title: 'The tide tables are a week old' }, [], ['Berths may be too shallow at low tide.', 3]],
      [3, 'Row', { gap: 2 }, [], [4]],
      [4, 'Button', {}, ['press'], ['Get new ones']],
      [5, 'Callout', { tone: 'info' }, [], ['The north quay is closed until Thursday.']],
    ],
  },
  phone: {
    children: [2, 20, 30],
    wires: [
      [2, 'List', { label: 'Invitations' }, [], [10, 11, 12]],
      [10, 'ListItem', { title: 'Harbour office', description: 'Mira Holt asks you to look after the northern berths while she is at sea until the end of March', wrap: true, actions: [{ id: 'join', icon: 'check', label: 'Take over the berths of Harbour office', text: 'Take over the berths' }] }, ['action'], []],
      [11, 'ListItem', { title: 'Pilots', description: 'Eleven people', actions: [{ id: 'join', icon: 'check', label: 'Join Pilots', text: 'Join' }] }, ['action'], []],
      [12, 'ListItem', { title: 'Stores', description: 'Ropes, lamps and paint', checked: false }, ['check', 'press'], []],
      [20, 'Table', { label: 'Berths', columns: [{ key: 'name', title: 'Berth', grow: true }, { key: 'state', title: 'State' }], rows: [{ id: '1', cells: ['North quay 1', { kind: 'tag', label: 'Waiting for the approval of the harbour master', signal: 'amber' }] }, { id: '2', cells: ['Pier B', { kind: 'tag', label: 'free', signal: 'green' }] }] }, [], []],
      [30, 'Row', { gap: 2 }, [], [31, 32]],
      [31, 'Button', {}, ['press'], ['Save']],
      [32, 'IconButton', { icon: 'close', label: 'Put away' }, ['press'], []],
    ],
  },
  tasks: {
    children: [2],
    wires: [
      [2, 'List', { label: 'Tasks' }, [], [10, 11, 12, 13]],
      task(10, 'Repair the crane on the north quay before the big ship comes in'),
      task(11, 'Order the rope', { indent: true }),
      task(12, 'Ask Mira which rope the crane of the north quay takes and how long it has to be', { indent: true }),
      [13, 'ListItem', { id: '13', title: 'Paint the pier', checked: false, actions: star(false), to: '/tasks/13' }, ['check', 'action', 'rename'], []],
    ],
  },
  files: {
    children: [2, 20],
    wires: [
      [2, 'List', { label: 'Files' }, [], [10, 11, 12, 13]],
      [10, 'ListItem', { title: 'Crew plan.txt', node: '7', version: 'a1' }, ['remove'], []],
      [11, 'ListItem', { title: 'North quay.jpg', node: '8', version: 'a1' }, ['remove'], []],
      [12, 'ListItem', { title: 'Berths.pdf', node: '9' }, [], []],
      [13, 'ListItem', { title: 'Depths of the harbour basin and the channel in spring and in autumn.xlsx', node: '10' }, ['remove', 'press'], []],
      [20, 'Attachments', { label: 'Attached files', as: 'rows', files: [{ id: 'a', name: 'North quay.jpg', node: '8', version: 'a1' }, { id: 'b', name: 'Berths.pdf', node: '9', size: 48_000 }] }, ['remove'], []],
    ],
  },
  days: {
    children: [2, 10],
    wires: [
      [2, 'Row', { gap: 2 }, [], [3, 4, 5]],
      [3, 'DateField', { label: 'From', value: '2026-12-30', autoFocus: true }, ['change'], []],
      [4, 'TextField', { label: 'Berth', value: 'North quay 1' }, ['change'], []],
      [5, 'TextField', { label: 'Boat', value: 'Seagull' }, ['change'], []],
      [10, 'MultiSelectField', { label: 'Labels', values: ['ports'], options: labels }, ['change'], []],
    ],
  },
  labels: {
    children: [2],
    wires: [
      [2, 'Row', { gap: 2 }, [], [3, 4]],
      [3, 'MultiSelectField', { label: 'Labels', values: ['ports'], some: ['pilots'], compact: true, options: labels }, ['turn', 'close'], []],
      [4, 'Button', {}, ['press'], ['Archive']],
    ],
  },
  'labels-open': {
    children: [2],
    wires: [[2, 'MultiSelectField', { label: 'Labels', values: ['ports'], some: ['pilots'], open: true, options: labels }, ['turn', 'close'], []]],
  },
  secret: {
    children: [2],
    wires: [
      [2, 'Stack', { gap: 3 }, [], [3, 4]],
      [3, 'TextField', { label: 'Address of the weather service', value: 'https://weather.example.org' }, ['change'], []],
      [4, 'TextField', { label: 'Key of the weather service', value: 'tide-4711', secret: true, hint: 'It is stored on the server only' }, ['change'], []],
    ],
  },
  ribbon: {
    children: [2],
    wires: [
      [2, 'Ribbon', {
        label: 'Tools',
        tabs: [
          {
            id: 'home',
            label: 'Home',
            groups: [
              { id: 'text', label: 'Text', icon: 'font-colour', shrink: 1, controls: [command('bold', 'Bold', 'bold', { size: 'large' }), command('italic', 'Italic', 'italic', { size: 'large' }), command('clear', 'Clear all formatting', 'clear-format', { size: 'large' })] },
              { id: 'pages', label: 'Pages and how they are numbered', icon: 'file', shrink: 2, controls: [command('number', 'Page number', 'page', { size: 'large' })] },
              { id: 'check', label: 'Proofing', icon: 'check', shrink: 3, controls: [command('spelling', 'Spelling', 'spelling', { size: 'large' }), command('words', 'Word count', 'list', { size: 'large' })] },
            ],
          },
        ],
      }, ['command'], []],
    ],
  },
}
