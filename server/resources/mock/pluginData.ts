import { QUAY_FILES } from './quays.ts'
import { harbourBoard } from './harbourData.ts'
type Note = { id: number; title: string; body: string; kind: string; done: boolean }
type Card = { id: string; column: string; title: string; meta: string }
export type PluginData = { notes: Note[]; cards: Card[] | null; received: string[]; draft: { text: unknown; saves: number }; long: Record<string, unknown>; echo: Record<string, unknown>; answers: string[] }
export type Outcome = { data: PluginData; errors: Record<string, string>; location: string }

const COLUMNS = [
  { id: 'todo', title: 'To do' },
  { id: 'doing', title: 'In progress' },
  { id: 'review', title: 'Review' },
  { id: 'done', title: 'Done' },
]

const cardsOf = (count: number): Card[] =>
  Array.from({ length: count }, (_, index) => ({
    id: `c${index + 1}`,
    column: COLUMNS[index % COLUMNS.length]?.id ?? 'todo',
    title: `Card ${index + 1}: prepare the sample work item`,
    meta: `DEMO-${index + 1}`,
  }))

const REQUEST_BYTES = 256 * 1024

const longText = (characters: number) => ({ type: 'doc', content: [{ type: 'paragraph', content: [{ type: 'text', text: 'x'.repeat(characters) }] }] })

const SENDERS = ['Lea Winter', 'Jonas Beck', 'Mira Sand', 'Paul Adler', 'Nora Fink']
const SUBJECTS = ['Tide tables for March', 'Harbour dues', 'The new pier', 'Rooms for the offsite', 'Minutes of Monday']
const LETTERS = Array.from({ length: 30 }, (_, index) => ({ id: index + 1, from: SENDERS[index % 5] ?? '', subject: `${SUBJECTS[(index * 2) % 5]} ${index + 1}` }))

const inbox = (query: string) => ({ query, letters: LETTERS.filter((letter) => `${letter.from} ${letter.subject}`.toLowerCase().includes(query.toLowerCase())) })

export const createPluginData = (): PluginData => ({
  notes: [
    { id: 1, title: 'Plan the offsite', body: 'Rooms, food, train times.', kind: 'task', done: false },
    { id: 2, title: 'Reading list', body: '', kind: 'idea', done: true },
  ],
  cards: null,
  received: [],
  draft: { text: null, saves: 0 },
  long: {},
  echo: { name: '', note: '', heading: '', find: '', points: '', cell: '', ready: false, text: null },
  answers: [],
})

export const pluginTotal = (data: PluginData): number => data.notes.length

const attachedFiles = (late: boolean) => Object.fromEntries(['quay-small', 'quay', 'plan', 'tides', ...(late ? [] : ['crane-small', 'crane'])].map((name) => [name, `/apps/easel/files/${name}`]))

export function pluginData(data: PluginData, id: string, route: string, query: URLSearchParams, only: readonly string[], named: (file: string) => string): { view: string; data: object; files?: Record<string, string> } | null {
  if (id === 'notes' || id === 'tampered') return { view: 'Notes', data: { notes: data.notes.map(({ id: key, title }) => ({ id: key, title })) } }
  if (id === 'harbour') return { view: 'Harbour', data: harbourBoard() }
  if (id === 'showcase') {
    if (route === '/parts') {
      const received = data.received.map(named)
      const comments = only.includes('data.comments') ? { comments: ['Looks good', 'Ship it'] } : {}
      return { view: 'Parts', data: { received, ...comments } }
    }
    if (route === '/board') {
      data.cards ??= cardsOf(Math.min(Number(query.get('cards') ?? 300), 2000))
      return { view: 'Board', data: { columns: COLUMNS, cards: data.cards } }
    }
    if (route === '/inbox') return { view: 'Inbox', data: inbox(query.get('q') ?? '') }
    if (route.startsWith('/talk/')) return { view: 'Talk', data: { open: route.slice('/talk/'.length), names: ['Lea', 'Jonas', 'Mira'] } }
    if (route === '/draft') return { view: 'Draft', data: { draft: data.draft } }
    if (route.startsWith('/long/')) return { view: 'Long', data: { size: route.slice('/long/'.length), text: data.long[route] ?? longText(Number(route.slice('/long/'.length))) } }
    if (route === '/echo') return { view: 'Echo', data: { kept: data.echo } }
    if (route === '/answer') return { view: 'Answer', data: { answers: data.answers } }
    const note = data.notes.find((entry) => `/${entry.id}` === route)
    return note ? { view: 'Editor', data: { note } } : null
  }
  if (id === 'cabinet' || (id === 'easel' && route === '/vault')) return { view: 'Easel', data: { surface: 'vault', sink: '', core: '' } }
  if (id === 'easel' && route === '/letter') return { view: 'Letter', data: { quiet: query.has('quiet') } }
  if (id === 'easel' && route === '/chosen') return { view: 'Chosen', data: { crowded: query.has('crowded') } }
  if (id === 'easel' && route === '/resting') return { view: 'Resting', data: { shape: query.get('shape') ?? 'tabs', filled: query.has('filled') } }
  if (id === 'easel' && route === '/undone') return { view: 'Undone', data: { shape: query.get('shape') ?? 'panel' } }
  if (id === 'easel' && (route === '/assignee' || route === '/assignee/long')) return { view: 'Assignee', data: { long: route !== '/assignee' } }
  if (id === 'easel' && route === '/long-letter') return { view: 'LongLetter', data: {} }
  if (id === 'easel' && route === '/harbour') return { view: 'Harbour', data: { readable: query.has('readable'), deep: query.has('deep') } }
  if (id === 'easel' && route === '/comments') return { view: 'Comments', data: {} }
  if (id === 'easel' && route === '/attached') return { view: 'Attached', data: { plain: query.has('plain'), late: query.has('late') }, files: attachedFiles(query.has('late')) }
  if (id === 'easel' && (route === '/outbox' || route === '/outbox/opened')) return { view: 'Outbox', data: { opened: route !== '/outbox' } }
  if (id === 'easel' && route === '/folds') return { view: 'Folds', data: {} }
  if (id === 'easel' && route === '/report') return { view: 'Report', data: { bare: query.has('bare') } }
  if (id === 'easel' && route === '/epics') return { view: 'Epics', data: {} }
  if (id === 'easel' && route === '/sprints') return { view: 'Sprints', data: {} }
  if (id === 'easel' && route === '/when') return { view: 'When', data: {} }
  if (id === 'easel' && route === '/grows') return { view: 'Grows', data: {} }
  if (id === 'easel' && route === '/leafed') return { view: 'Leafed', data: { moved: query.has('moved') } }
  if (id === 'easel' && route === '/labels') return { view: 'Labels', data: { many: query.has('many') } }
  if (id === 'easel' && route === '/quays') return { view: 'Quays', data: {}, files: QUAY_FILES }
  if (id === 'easel' && route === '/remarks') return { view: 'Remarks', data: {} }
  if (id === 'easel' && route === '/crew') return { view: 'Crew', data: { beside: query.has('beside') } }
  if (id === 'easel' && route === '/backlog') return { view: 'Backlog', data: {} }
  if (id === 'easel' && (route === '/small' || route === '/small/opened')) return { view: 'Small', data: { opened: route !== '/small' } }
  if (id === 'easel' && route === '/comment') return { view: 'Comment', data: {} }
  if (id === 'easel' && route === '/tasks') return { view: 'Tasks', data: {} }
  if (id === 'easel' && route === '/lines') return { view: 'Lines', data: {} }
  if (id === 'easel' && route === '/both') return { view: 'Both', data: {} }
  if (id === 'easel' && route === '/answered') return { view: 'Answered', data: {} }
  if (id === 'easel' && route === '/begin') return { view: 'Begin', data: {} }
  if (id === 'easel' && route === '/staying') return { view: 'Staying', data: {} }
  if (id === 'easel' && route === '/recent') return { view: 'Recent', data: {} }
  if (id === 'easel' && route === '/write') return { view: 'Write', data: { shape: query.get('shape') ?? 'plain' } }
  if (id === 'easel' && route === '/outside') return { view: 'Outside', data: { shape: query.get('shape') ?? 'mail' } }
  if (id === 'easel' && route === '/register') return { view: 'Register', data: { shape: query.get('shape') ?? 'table' } }
  if (id === 'easel' && route === '/shared') return { view: 'Shared', data: {} }
  if (id === 'easel' && route === '/styles') return { view: 'Styles', data: {} }
  if (id === 'easel' && route === '/sheet') return { view: 'Sheet', data: {} }
  if (id === 'easel' && route.startsWith('/year/')) return { view: 'Year', data: { year: Number(route.slice('/year/'.length)) } }
  if (id === 'easel') return { view: route === '/whole' ? 'Whole' : route === '/timer' ? 'Timer' : route === '/looks' ? 'Looks' : 'Easel', data: { surface: route === '/hostile' ? 'hostile' : route === '/asking' ? 'asking' : query.has('vault') ? 'vault' : 'editor', sink: query.get('sink') ?? '', core: query.get('core') ?? '' } }
  if (id === 'trap') return { view: 'Trap', data: {} }
  if (id === 'noise') return { view: 'Noise', data: {} }
  if (id === 'unknown') return { view: 'Unknown', data: {} }
  return { view: 'Buttons', data: { kind: id } }
}

function move(cards: Card[], card: string, column: string, index: number): Card[] {
  const moving = cards.find((entry) => entry.id === card)
  if (!moving) return cards
  const rest = cards.filter((entry) => entry.id !== card)
  const own = rest.filter((entry) => entry.column === column)
  const before = own[index]
  const at = before ? rest.indexOf(before) : rest.length
  return [...rest.slice(0, at), { ...moving, column }, ...rest.slice(at)]
}

export function pluginAction(data: PluginData, path: string, body: Record<string, unknown>): Outcome {
  const title = String(body.title ?? '').trim()
  if (path === '/apps/notes') {
    if (!title) return { data, errors: { title: 'Enter a title.' }, location: '/apps/notes' }
    if (title.length > 80) return { data, errors: { title: 'At most 80 characters.' }, location: '/apps/notes' }
    const note = { id: data.notes.length + 1, title, body: '', kind: 'idea', done: false }
    return { data: { ...data, notes: [...data.notes, note] }, errors: {}, location: '/apps/notes' }
  }
  if (path === '/apps/showcase/board/move') {
    const cards = move(data.cards ?? [], String(body.card), String(body.column), Number(body.index))
    return { data: { ...data, cards }, errors: {}, location: '/apps/showcase/board' }
  }
  if (path === '/apps/showcase/draft') return { data: { ...data, draft: { text: body.text, saves: data.draft.saves + 1 } }, errors: {}, location: path }
  const long = /^\/apps\/showcase(\/long\/\d+)$/.exec(path)?.[1]
  if (long) {
    const isKept = Buffer.byteLength(JSON.stringify(body)) <= REQUEST_BYTES
    return isKept ? { data: { ...data, long: { ...data.long, [long]: body.text } }, errors: {}, location: path } : { data, errors: { text: 'more than a request carries' }, location: path }
  }
  if (path === '/apps/showcase/echo') return { data: { ...data, echo: { ...data.echo, ...body } }, errors: {}, location: path }
  if (path === '/apps/showcase/answer') return { data: { ...data, answers: [...data.answers, String(body.text)] }, errors: {}, location: path }
  const note = /^\/apps\/showcase\/(\d+)$/.exec(path)
  if (note) {
    const id = Number(note[1])
    const errors: Record<string, string> = title ? {} : { title: 'Enter a title.' }
    const notes = title ? data.notes.map((entry) => (entry.id === id ? { id, title, body: String(body.body), kind: String(body.kind), done: body.done === true } : entry)) : data.notes
    return { data: { ...data, notes }, errors, location: `/apps/showcase/${id}` }
  }
  return { data, errors: {}, location: path.split('/').slice(0, 3).join('/') }
}
