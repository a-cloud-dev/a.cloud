import { csvFile, filler, pdfFile, photoSvg, textFile, wavTone } from './content.ts'

export type Person = { id: number; username: string; displayName: string }

export type User = Person & {
  email: string | null
  isAdmin: boolean
  isDisabled: boolean
  quota: number | null
  password: string
  createdAt: number
}

export type Node = {
  id: number
  parentId: number | null
  name: string
  isDir: boolean
  mime: string
  ownerId: number
  createdAt: number
  modifiedAt: number
  trashedAt: number | null
  starredBy: Set<number>
  body: Buffer | null
  generated: boolean
  versions: { id: number; size: number; modifiedAt: number }[]
}

export type Share = {
  id: number
  nodeId: number
  kind: 'user' | 'group' | 'link'
  targetId: number | null
  role: 'viewer' | 'editor'
  expiresAt: number | null
  password: string | null
  token: string | null
}

export type Group = { id: number; name: string; members: Set<number> }

export const PASSWORD_APPS = [{ id: 'mail', name: 'Mail' }]

export type AppToken = { id: number; userId: number; name: string; createdAt: number; lastUsedAt: number | null; app: { id: string; name: string } | null }

export type Store = {
  users: User[]
  nodes: Map<number, Node>
  shares: Share[]
  groups: Group[]
  tokens: AppToken[]
  flows: Map<string, string>
  nextId: number
  needsSetup: boolean
}

export const now = (): number => Math.floor(Date.now() / 1000)
const DAY = 86_400

export function nodeSize(node: Node): number {
  if (node.isDir) return 0
  if (node.body) return node.body.length
  return 40 + (node.id % 20)
}

export function nodeBody(node: Node): Buffer {
  return node.body ?? Buffer.from(`Generated log line for file ${node.id}\n`.repeat(2))
}

export function createStore(fresh: boolean): Store {
  const store: Store = { users: [], nodes: new Map(), shares: [], groups: [], tokens: [], flows: new Map(), nextId: 100, needsSetup: fresh }
  if (!fresh) seed(store)
  return store
}

export function addNode(store: Store, partial: Partial<Node> & Pick<Node, 'name' | 'parentId' | 'ownerId'>): Node {
  const id = partial.id ?? store.nextId++
  const stamp = partial.modifiedAt ?? now()
  const node: Node = {
    id,
    isDir: false,
    mime: 'application/octet-stream',
    createdAt: stamp,
    modifiedAt: stamp,
    trashedAt: null,
    starredBy: new Set(),
    body: null,
    generated: false,
    versions: [],
    ...partial,
  }
  store.nodes.set(id, node)
  return node
}

function seed(store: Store): void {
  const hour = 3600
  const people: [string, string, string, boolean][] = [
    ['anna', 'Anna Weber', 'anna.weber@example.com', true],
    ['ben', 'Ben Keller', 'ben.keller@example.com', false],
    ['clara', 'Clara Hoffmann', 'clara.hoffmann@example.com', false],
    ['david', 'David Schmitt', 'david.schmitt@example.com', false],
    ['eva', 'Eva Lindqvist', 'eva.lindqvist@example.com', false],
  ]
  people.forEach(([username, displayName, email, isAdmin], index) => {
    store.users.push({
      id: index + 1,
      username,
      displayName,
      email,
      isAdmin,
      isDisabled: username === 'david',
      quota: index === 0 ? null : (index + 1) * 5 * 1024 ** 3,
      password: 'admin',
      createdAt: now() - (60 - index * 9) * DAY,
    })
  })
  store.groups.push({ id: 1, name: 'Design', members: new Set([2, 3]) }, { id: 2, name: 'Engineering', members: new Set([1, 4, 5]) })
  const folder = (id: number, name: string, parentId: number | null, ownerId = 1) =>
    addNode(store, { id, name, parentId, ownerId, isDir: true, mime: 'inode/directory', modifiedAt: now() - id * hour })
  const file = (name: string, parentId: number, mime: string, body: Buffer, age: number, ownerId = 1) =>
    addNode(store, { name, parentId, ownerId, mime, body, modifiedAt: now() - age })
  folder(1, 'root', null)
  folder(2, 'Documents', 1)
  folder(3, 'Photos', 1)
  folder(4, 'Projects', 1)
  folder(5, 'Music', 1)
  folder(6, 'Archive (10,000 files)', 1)
  folder(7, 'Contracts', 2)
  folder(8, 'Invoices', 2)
  folder(9, 'Holiday 2026', 3)
  folder(10, 'Website relaunch', 4)
  file('Q3 report.pdf', 2, 'application/pdf', pdfFile('Q3 report'), 3 * hour)
  file('Budget 2027.csv', 2, 'text/csv', csvFile(), 30 * hour)
  file('Meeting notes.txt', 2, 'text/plain', textFile('Meeting notes'), 5 * hour)
  file('Handbook.md', 2, 'text/markdown', textFile('Employee handbook', 60), 70 * hour)
  file('Offer letter.docx', 7, 'application/vnd.openxmlformats-officedocument.wordprocessingml.document', filler(48_000), 9 * DAY)
  file('NDA Acme.pdf', 7, 'application/pdf', pdfFile('NDA Acme'), 12 * DAY)
  file('Invoice 1042.pdf', 8, 'application/pdf', pdfFile('Invoice 1042'), 20 * DAY)
  file('Forecast.xlsx', 8, 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet', filler(120_000), 40 * DAY)
  const places = ['Lake', 'Alps', 'Harbour', 'Old town', 'Sunrise', 'Forest', 'Market', 'Glacier', 'Beach', 'Bridge', 'Valley', 'Night sky']
  places.forEach((place, index) => {
    const node = file(`${place}.svg`, 9, 'image/svg+xml', photoSvg(index, place), (index + 1) * 6 * hour)
    node.generated = true
  })
  file('Cover.svg', 3, 'image/svg+xml', photoSvg(2, 'Cover'), 2 * DAY)
  file('Roadmap.pptx', 4, 'application/vnd.openxmlformats-officedocument.presentationml.presentation', filler(900_000), 4 * DAY)
  file('Design tokens.json', 10, 'application/json', Buffer.from(JSON.stringify({ primary: '#0b57d0', radius: 16 }, null, 2)), 2 * hour)
  file('Sketch.zip', 10, 'application/zip', filler(2_400_000), 6 * DAY)
  file('Tone A4.wav', 5, 'audio/wav', wavTone(), 14 * DAY)
  file('Welcome.txt', 1, 'text/plain', textFile('Welcome to a.cloud'), DAY)
  for (let index = 1; index <= 10_000; index += 1) {
    const node = addNode(store, { name: `log-${String(index).padStart(5, '0')}.txt`, parentId: 6, ownerId: 1, mime: 'text/plain', modifiedAt: now() - index * 90 })
    node.generated = true
  }
  const shared = file('Brand guidelines.pdf', 1, 'application/pdf', pdfFile('Brand guidelines'), 2 * DAY, 2)
  shared.parentId = null
  const sharedFolder = folder(11, 'Design assets', null, 3)
  addNode(store, { name: 'Logo.svg', parentId: 11, ownerId: 3, mime: 'image/svg+xml', body: photoSvg(4, 'Logo'), modifiedAt: now() - DAY })
  store.shares.push(
    { id: 1, nodeId: shared.id, kind: 'user', targetId: 1, role: 'viewer', expiresAt: null, password: null, token: null },
    { id: 2, nodeId: sharedFolder.id, kind: 'user', targetId: 1, role: 'editor', expiresAt: null, password: null, token: null },
    { id: 3, nodeId: 3, kind: 'user', targetId: 2, role: 'editor', expiresAt: null, password: null, token: null },
    { id: 4, nodeId: 2, kind: 'link', targetId: null, role: 'viewer', expiresAt: null, password: null, token: 'docs-demo' },
    { id: 5, nodeId: 9, kind: 'link', targetId: null, role: 'viewer', expiresAt: null, password: 'secret', token: 'holiday-demo' },
  )
  store.nextId = 20_000
  store.nodes.get(2)?.starredBy.add(1)
  store.nodes.get(9)?.starredBy.add(1)
  store.tokens.push({ id: 1, userId: 1, name: 'Laptop (desktop client)', createdAt: now() - 12 * DAY, lastUsedAt: now() - 3 * hour, app: null })
  store.flows.set('demo-flow', 'a.cloud Desktop on MacBook')
}
