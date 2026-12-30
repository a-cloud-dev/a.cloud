import { afterEach, beforeAll, beforeEach, vi } from 'vitest'
import type { GuestMessage, HostMessage, Json, WireNode } from '@a-cloud/ui/protocol'
import { carry, type Carried } from './carried.ts'
import { prepareLateParts } from './lateParts.ts'
import { createSession } from './session.ts'

type Input = { down: number; at: number; target: Element | null; typed: boolean }
const world = vi.hoisted(() => {
  const input: { last: { down: number; at: number; target: Element | null; typed: boolean } | null; stirred: number; inFrame: boolean } = { last: null, stirred: -Infinity, inFrame: false }
  return { input, now: 0, handOver: vi.fn(), takeBack: vi.fn(), call: vi.fn() }
})

vi.mock('@/ui/dom/realInput', () => ({
  isPressedNow: () => true,
  lastInput: (): Input | null => world.input.last,
  lastStir: () => world.input.stirred,
  isPressedInFrame: () => world.input.inFrame,
  onInput: () => () => undefined,
}))
vi.mock('@/http/client', async (original) => ({ ...(await original<typeof import('@/http/client')>()), httpApi: { handOver: world.handOver, takeBackBegun: world.takeBack } }))
vi.mock('@/http/pluginCall', () => ({ callPlugin: world.call }))

const PLUGIN = { id: 'planner', name: 'Planner', icon: 'calendar' as const, nav: [], bundle: '/x.js', digest: 'x' }
export const FILE = { id: 'begun-1-x', name: 'offer.pdf', size: 3, type: 'application/pdf' }
export const SECOND = { id: 'begun-2-x', name: 'plan.pdf', size: 4, type: 'application/pdf' }
export const carried = (app = 'planner', files = [FILE]): Carried => ({
  app,
  message: { what: 'event', values: { title: 'Offer', files } },
  nodes: Object.fromEntries(files.map(({ id }, index) => [id, 41 + index])),
  from: { app: 'letters', name: 'Letters', address: '/apps/letters', icon: 'inbox' },
  isTab: false,
})
export const [TITLE, SAVE, FORM, KEYS, OTHER] = [2, 4, 5, 6, 7]
export const [BOLD, PINNED, MORE, PLAIN, NEXT] = [11, 12, 13, 14, 15]
export const [ASK, DANGER, SNOOZE, LATER, TOOL, LOOSE, SEARCH, TABS] = [30, 31, 32, 34, 35, 36, 37, 39]
const nodes: WireNode[] = [
  [1, 'Page', { title: 'New' }, [], [FORM, ASK, DANGER, 33, LOOSE, TABS]],
  [FORM, 'Form', {}, ['submit'], [TITLE, 3, SAVE, KEYS, OTHER, 10, PINNED, MORE, PLAIN, NEXT, SNOOZE, SEARCH]],
  [TITLE, 'TextField', { label: 'Title', value: 'Offer' }, ['change'], []],
  [3, 'BegunFiles', { files: [FILE] }, ['remove'], []],
  [KEYS, 'Hotkey', { keys: 'mod+enter', label: 'Save' }, ['press'], []],
  [OTHER, 'Hotkey', { keys: 'j', label: 'Next' }, ['press'], []],
  [SAVE, 'Button', { type: 'submit' }, ['press'], ['Save']],
  [10, 'SelectionBar', { count: 1 }, [], [BOLD, TOOL]],
  [BOLD, 'IconButton', { icon: 'check', label: 'Bold' }, ['press'], []],
  [PINNED, 'IconButton', { icon: 'pin', label: 'Pin', pressed: false }, ['press'], []],
  [MORE, 'Button', { expanded: false }, ['press'], ['More']],
  [PLAIN, 'Button', {}, ['press'], ['Send later']],
  [NEXT, 'Button', {}, ['press'], ['Sent']],
  [ASK, 'Dialog', { title: 'Without a title?', open: false, confirm: { label: 'Send' } }, ['confirm', 'close'], []],
  [DANGER, 'Dialog', { title: 'Delete it?', open: false, confirm: { label: 'Delete', danger: true } }, ['confirm', 'close'], []],
  [SNOOZE, 'MomentPicker', { label: 'Remind me', choices: [] }, ['choose'], []],
  [33, 'Row', {}, [], [LATER, 38]],
  [LATER, 'MomentPicker', { label: 'Send later', choices: [] }, ['choose'], []],
  [38, 'Button', { variant: 'filled' }, ['press'], ['Send']],
  [TOOL, 'Button', { type: 'submit' }, ['press'], ['Apply']],
  [LOOSE, 'Button', { type: 'submit' }, ['press'], ['Look']],
  [SEARCH, 'SearchField', { label: 'Search', value: '' }, ['submit'], []],
  [TABS, 'Tabs', { label: 'Parts', items: [{ id: 'a', label: 'A' }], active: 'a' }, ['change'], []],
]

export function opened() {
  const said: HostMessage[] = []
  let say: (message: GuestMessage) => void = () => undefined
  const destroyed = vi.fn()
  const session = createSession(PLUGIN, (_plugin, { message }) => {
    say = message
    return { post: (message) => void said.push(message), destroy: destroyed }
  })
  let instance = 0
  const mount = (view = 'New') => {
    instance += 1
    session.mount({ view, data: {}, errors: {}, locale: 'en' })
    if (instance === 1) say({ t: 'ready' })
    say({ t: 'commit', i: instance, nodes, roots: [1], ack: 0 })
  }
  mount()
  const windows = (...ids: number[]) =>
    say({ t: 'commit', i: instance, nodes: [...nodes, [20, 'Windows', {}, [], ids], ...ids.map((one): WireNode => [one, 'DockWindow', { title: 'New' }, ['close'], []])], roots: [1, 20], ack: 0 })
  const handled = (more: WireNode[] = []) => say({ t: 'commit', i: instance, nodes: more, roots: [1], ack: session.sequence() })
  let id = 0
  const send = async (method: 'get' | 'post', data: Record<string, Json> = {}) => {
    id += 1
    const mine = id
    say({ t: 'call', i: instance, id: mine, method, path: '/', data })
    return vi.waitFor(() => {
      const answer = said.find((message) => message.t === 'visited' && message.id === mine)
      if (answer?.t !== 'visited') throw new Error('no answer yet')
      return answer.errors
    })
  }
  const input = (down = world.now, at = down, target: Element | null = null, typed = true) => (world.input.last = { down, at, target, typed })
  const act = (node: number, name: string, detail: Json = null) => session.emit(node, name, detail)
  const visit = (path: string, method: 'get' | 'post' = 'get', asks?: true) => say({ t: 'visit', i: instance, id: (id += 1), method, path, ...(asks && { asks }) })
  const show = (node: number) => say({ t: 'show', i: instance, node })
  return { session, said, send, visit, show, windows, mount, handled, input, act, destroyed, ready: () => say({ t: 'ready' }), remember: (value: Json) => say({ t: 'remember', i: instance, key: 'k', value }) }
}

export function begun(files = [FILE]) {
  carry(carried('planner', files), '/apps/planner/new')
  const page = opened()
  world.now += 1000
  const stop = page.session.begun.rows.attach(() => files.map(({ id }) => id))
  return { ...page, stop }
}

export const REFUSED = { visit: 'begun' }

export const theWorld = () => world

export const startAnew = () => {
  beforeAll(prepareLateParts)
  beforeEach(() => {
    world.now = 10_000
    vi.spyOn(performance, 'now').mockImplementation(() => world.now)
    world.input = { last: null, stirred: -Infinity, inFrame: false }
    world.handOver.mockReset().mockImplementation(async (_app: string, { nodes }: { nodes: number[] }) => nodes.map((node) => ({ id: String(node), isCopy: false, isNew: true })))
    world.takeBack.mockReset().mockResolvedValue(undefined)
    world.call.mockReset().mockResolvedValue({ errors: {}, value: null })
    sessionStorage.clear()
  })
  afterEach(() => vi.restoreAllMocks())
}
