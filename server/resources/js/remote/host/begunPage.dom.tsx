import { afterEach, beforeEach, vi } from 'vitest'
import type { GuestMessage, HostMessage, Json, WireNode } from '@a-cloud/ui/protocol'
import { carry, type Carried } from './carried.ts'
import { createSession } from './session.ts'

type Input = { down: number; at: number; target: null }
const world = vi.hoisted(() => {
  const input: { last: { down: number; at: number; target: null } | null; stirred: number; inFrame: boolean } = { last: null, stirred: -Infinity, inFrame: false }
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
const nodes: WireNode[] = [
  [1, 'Page', { title: 'New' }, [], [FORM]],
  [FORM, 'Form', {}, ['submit'], [TITLE, 3, SAVE, KEYS, OTHER]],
  [TITLE, 'TextField', { label: 'Title', value: 'Offer' }, ['change'], []],
  [3, 'BegunFiles', { files: [FILE] }, ['remove'], []],
  [KEYS, 'Hotkey', { keys: 'mod+enter', label: 'Save' }, ['press'], []],
  [OTHER, 'Hotkey', { keys: 'j', label: 'Next' }, ['press'], []],
  [SAVE, 'Button', {}, ['press'], ['Save']],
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
  const input = (down = world.now, at = down) => (world.input.last = { down, at, target: null })
  const act = (node: number, name: string, detail: Json = null) => session.emit(node, name, detail)
  return { session, said, send, mount, input, act, destroyed, remember: (value: Json) => say({ t: 'remember', i: instance, key: 'k', value }) }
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
