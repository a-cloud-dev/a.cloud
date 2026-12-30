import { afterEach, beforeEach, expect, test, vi } from 'vitest'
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
const FILE = { id: 'begun-1-x', name: 'offer.pdf', size: 3, type: 'application/pdf' }
const SECOND = { id: 'begun-2-x', name: 'plan.pdf', size: 4, type: 'application/pdf' }
const carried = (app = 'planner', files = [FILE]): Carried => ({
  app,
  message: { what: 'event', values: { title: 'Offer', files } },
  nodes: Object.fromEntries(files.map(({ id }, index) => [id, 41 + index])),
  from: { app: 'letters', name: 'Letters', address: '/apps/letters', icon: 'inbox' },
  isTab: false,
})
const [TITLE, SAVE, FORM, KEYS, OTHER] = [2, 4, 5, 6, 7]
const nodes: WireNode[] = [
  [1, 'Page', { title: 'New' }, [], [FORM]],
  [FORM, 'Form', {}, ['submit'], [TITLE, 3, SAVE, KEYS, OTHER]],
  [TITLE, 'TextField', { label: 'Title', value: 'Offer' }, ['change'], []],
  [3, 'BegunFiles', { files: [FILE] }, ['remove'], []],
  [KEYS, 'Hotkey', { keys: 'mod+enter', label: 'Save' }, ['press'], []],
  [OTHER, 'Hotkey', { keys: 'j', label: 'Next' }, ['press'], []],
  [SAVE, 'Button', {}, ['press'], ['Save']],
]

function opened() {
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

function begun(files = [FILE]) {
  carry(carried('planner', files), '/apps/planner/new')
  const page = opened()
  world.now += 1000
  const stop = page.session.begun.rows.attach(() => files.map(({ id }) => id))
  return { ...page, stop }
}

const REFUSED = { visit: 'begun' }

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

test('what was begun reaches the page once, and nothing tells it which file it is', () => {
  const { said } = begun()
  const mounted = said.filter((message) => message.t === 'mount')

  expect(mounted).toHaveLength(1)
  expect(mounted[0]).toMatchObject({ begun: { what: 'event', values: { title: 'Offer', files: [FILE] } } })
  expect(JSON.stringify(mounted)).not.toContain('letters')
  expect(JSON.stringify(mounted)).not.toContain('41')
  expect(opened().said.find((message) => message.t === 'mount')).not.toHaveProperty('begun')
})

test('what was begun for another app is dropped', () => {
  carry(carried('chat'), '/apps/chat/new')
  expect(opened().said.find((message) => message.t === 'mount')).not.toHaveProperty('begun')
})

test('a page opened as always stores as always and remembers as always', async () => {
  const { send, remember } = opened()
  expect(await send('post', { read: true })).toEqual({})
  remember('open')
  expect(sessionStorage.getItem('plugin:planner:New')).toContain('open')
})

test('nothing is stored before the person does something in the form, reading goes on and only reads', async () => {
  const { session, send } = begun()

  expect(await send('post', { title: 'Offer' })).toEqual(REFUSED)
  expect(world.call).not.toHaveBeenCalled()
  expect(await send('get')).toEqual({})
  expect(world.call.mock.calls[0]?.[0]).toMatchObject({ headers: { 'X-Begun': 'held' } })
  expect(session.begun.holdsBack()).toBe(true)
})

test('another view of the app keeps the guard, back and forth as well', async () => {
  const { send, mount, act, input } = begun()
  for (const view of ['List', 'New', 'List']) {
    mount(view)
    expect(await send('post')).toEqual(REFUSED)
  }
  input()
  act(TITLE, 'change', 'typed')
  mount('New')
  expect(await send('post')).toEqual({})
})

test('an untouched form ends with its page when the person leaves the app', async () => {
  const { session, destroyed, mount, said } = begun()
  session.left()
  expect(destroyed).toHaveBeenCalled()
  expect(session.begun.now()).toBeNull()
  mount('New')
  expect(said.filter((message) => message.t === 'mount').slice(1).some((message) => 'begun' in message)).toBe(false)
})

test('a touched form stays with its app', () => {
  const { session, destroyed, act, input } = begun()
  input()
  act(TITLE, 'change', 'typed')
  session.left()
  expect(destroyed).not.toHaveBeenCalled()
})

test.each(['visible', 'message', 'close'])('%s is never something the person did', async (name) => {
  const { send, act, input } = begun()
  input()
  act(TITLE, name)
  expect(await send('post')).toEqual(REFUSED)
})

test('a filled field, an old press, one from before and one in the first moment do not count', async () => {
  const { send, act, input } = begun()
  act(TITLE, 'change', 'filled')
  expect(await send('post')).toEqual(REFUSED)
  input(9000, world.now)
  act(TITLE, 'change', 'let go here, pressed elsewhere')
  expect(await send('post')).toEqual(REFUSED)
  input(10_300)
  act(SAVE, 'press')
  expect(await send('post')).toEqual(REFUSED)
  input()
  world.now += 5000
  act(TITLE, 'change', 'filled later')
  expect(await send('post')).toEqual(REFUSED)
  input()
  act(TITLE, 'change', 'typed')
  expect(await send('post')).toEqual({})
})

test('a press inside a surface counts only when it cannot be one from outside', async () => {
  const { send } = begun()
  world.input.inFrame = true
  world.now += 4000
  world.input.stirred = world.now
  expect(await send('post')).toEqual(REFUSED)
  world.now += 6000
  expect(await send('post')).toEqual({})
})

test('what waits for the person runs after the first press', async () => {
  const { session, act, input } = begun()
  const joined = vi.fn()
  void session.begun.free().then(joined)
  await Promise.resolve()
  expect(joined).not.toHaveBeenCalled()
  input()
  act(TITLE, 'change', 'typed')
  await vi.waitFor(() => expect(joined).toHaveBeenCalled())
})

test('a begun form remembers nothing beyond its opening', () => {
  const { session, said, mount, act, input, remember } = begun()
  remember('before')
  input()
  act(TITLE, 'change', 'typed')
  remember('after')
  expect(sessionStorage.length).toBe(0)
  mount('New')
  expect(said.findLast((message) => message.t === 'mount')).toMatchObject({ remembered: { k: 'after' } })
  session.left()
  mount('New')
  expect(said.findLast((message) => message.t === 'mount')).toMatchObject({ remembered: {} })
})

test('files are handed over by a press on a button, once, and their references become their ids', async () => {
  const { send, act, input } = begun()
  input()
  act(TITLE, 'change', 'typed')
  await send('post', { title: 'draft' })
  expect(await send('post', { files: [FILE.id] })).toHaveProperty('files')
  expect(world.handOver).not.toHaveBeenCalled()

  act(SAVE, 'press')
  await send('post', { title: 'Offer', files: [FILE.id] })
  await send('post', { files: [FILE.id] })
  expect(world.handOver.mock.calls).toEqual([['planner', { what: 'event', nodes: [41], from: 'letters' }]])
  expect(world.call.mock.calls[1]?.[0]).toMatchObject({ data: { title: 'Offer', files: ['41'] } })
})

test('a submit hands over as well, a script calling it does not', async () => {
  const { send, act, input } = begun()
  input()
  act(TITLE, 'change', 'typed')
  world.input.last = null
  act(FORM, 'submit')
  expect(await send('post', { files: [FILE.id] })).toHaveProperty('files')
  input()
  act(FORM, 'submit')
  expect(await send('post', { files: [FILE.id] })).toEqual({})
})

test('the keys that submit a form hand over, other keys do not', async () => {
  const { send, act, input } = begun()
  input()
  act(OTHER, 'press')
  expect(await send('post', { files: [FILE.id] })).toHaveProperty('files')
  act(KEYS, 'press')
  expect(await send('post', { files: [FILE.id] })).toEqual({})
})

test('files whose rows are not shown at the press are not handed over', async () => {
  const { send, act, input, stop } = begun()
  stop()
  input()
  act(SAVE, 'press')
  expect(await send('post', { files: [FILE.id] })).toHaveProperty('files')
  expect(world.handOver).not.toHaveBeenCalled()
})

test('all files go in one step, and a save that fails takes them back', async () => {
  const { send, act, input } = begun([FILE, SECOND])
  world.handOver.mockResolvedValueOnce([{ id: '41', isCopy: false, isNew: false }, { id: '42', isCopy: false, isNew: true }])
  world.call.mockResolvedValueOnce({ errors: { title: 'missing' }, value: undefined })
  input()
  act(SAVE, 'press')
  expect(await send('post', { files: [FILE.id, SECOND.id] })).toEqual({ title: 'missing' })
  expect(world.handOver).toHaveBeenCalledWith('planner', { what: 'event', nodes: [41, 42], from: 'letters' })
  expect(world.takeBack).toHaveBeenCalledWith('planner', { links: [42], copies: [] })

  input()
  act(SAVE, 'press')
  expect(await send('post', { files: [FILE.id, SECOND.id] })).toEqual({})
  expect(world.handOver).toHaveBeenCalledTimes(2)
})

test('a refused hand-over stores nothing', async () => {
  world.handOver.mockRejectedValue(new Error('gone'))
  const { send, act, input } = begun()
  input()
  act(SAVE, 'press')
  expect(await send('post', { files: [FILE.id] })).toHaveProperty('files')
  expect(world.call).not.toHaveBeenCalled()
})

test('a second opening keeps the files of the first', async () => {
  const { session, send, act, input, mount } = begun()
  input()
  act(TITLE, 'change', 'typed')
  carry(carried('planner', [SECOND]), '/apps/planner/new')
  mount()
  expect(await send('post')).toEqual(REFUSED)
  world.now += 1000
  session.begun.rows.attach(() => [SECOND.id])
  input()
  act(SAVE, 'press')
  expect(await send('post', { files: [FILE.id] })).toEqual({})
  expect(session.begun.file(SECOND.id)).toEqual(SECOND)
  expect(session.begun.file('begun-9-made-up')).toBeUndefined()
})

test('a page opened by a link of another app is held back in the same way, without values', async () => {
  carry({ ...carried(), message: null, nodes: {} }, '/apps/planner/new?title=x')
  const { said, send, session } = opened()
  expect(said.find((message) => message.t === 'mount')).not.toHaveProperty('begun')
  expect(await send('post')).toEqual(REFUSED)
  expect(session.begun.shown()?.from.name).toBe('Letters')
})
