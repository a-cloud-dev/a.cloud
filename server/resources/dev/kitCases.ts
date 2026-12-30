import type { Case } from './elementCases'

const BRANCHES = 50
const LEAVES = 99

const branches = Array.from({ length: BRANCHES }, (_, at) => ({ key: `quay-${at + 1}`, title: `Quay ${at + 1}`, mark: '⚓' }))
const pages = branches.flatMap((branch) => [branch, ...Array.from({ length: LEAVES }, (_, at) => ({ key: `${branch.key}-berth-${at + 1}`, parent: branch.key, title: `${branch.title}, berth ${at + 1}` }))])

const labels = ['ports', 'stores', 'pilots', 'winter'].map((name) => ({ value: name, label: name }))
const command = (id: string, label: string, icon: string, more: object = {}) => ({ kind: 'button', id, label, icon, ...more })

export const KIT_CASES: Record<string, Case> = {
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
