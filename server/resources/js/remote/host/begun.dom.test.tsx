import { beforeEach, expect, test, vi } from 'vitest'
import type { GuestMessage, HostMessage, Json, WireNode } from '@a-cloud/ui/protocol'
import { carry, type Carried } from './carried.ts'
import { createSession } from './session.ts'

const world = vi.hoisted(() => ({ presses: 0, handOver: vi.fn(), call: vi.fn() }))

vi.mock('@/ui/dom/realInput', () => ({ isPressedNow: () => true, realInputs: () => world.presses, isPressedInFrame: () => false }))
vi.mock('@/http/client', async (original) => ({ ...(await original<typeof import('@/http/client')>()), httpApi: { handOver: world.handOver } }))
vi.mock('@/http/pluginCall', () => ({ callPlugin: world.call }))

const PLUGIN = { id: 'planner', name: 'Planner', icon: 'calendar' as const, nav: [], bundle: '/x.js', digest: 'x' }
const FILE = { id: 'begun-1-x', name: 'offer.pdf', size: 3, type: 'application/pdf' }
const carried = (app = 'planner'): Carried => ({
  app,
  message: { what: 'event', values: { title: 'Offer', files: [FILE] } },
  nodes: { [FILE.id]: 41 },
  from: { app: 'letters', name: 'Letters', address: '/apps/letters', icon: 'inbox' },
  isTab: false,
})
const form: WireNode[] = [
  [1, 'Page', { title: 'New' }, [], [2, 3]],
  [2, 'TextField', { label: 'Title', value: 'Offer' }, ['change'], []],
  [3, 'BegunFiles', { files: [FILE] }, ['remove'], []],
]

function opened(nodes = form) {
  const said: HostMessage[] = []
  let say: (message: GuestMessage) => void = () => undefined
  const session = createSession(PLUGIN, (_plugin, { message }) => {
    say = message
    return { post: (message) => void said.push(message), destroy: () => undefined }
  })
  session.mount({ view: 'New', data: {}, errors: {}, locale: 'en' })
  say({ t: 'ready' })
  say({ t: 'commit', i: 1, nodes, roots: [1], ack: 0 })
  let id = 0
  const send = async (method: 'get' | 'post', data: Record<string, Json> = {}) => {
    id += 1
    const mine = id
    say({ t: 'call', i: 1, id: mine, method, path: '/', data })
    return vi.waitFor(() => {
      const answer = said.find((message) => message.t === 'visited' && message.id === mine)
      if (answer?.t !== 'visited') throw new Error('no answer yet')
      return answer
    })
  }
  return { session, said, send }
}

beforeEach(() => {
  world.presses = 0
  world.handOver.mockReset().mockResolvedValue({ id: '41', isCopy: false })
  world.call.mockReset().mockResolvedValue({ errors: {}, value: null })
})

test('what was begun reaches the page once, and nothing tells it which file it is', () => {
  carry(carried(), '/apps/planner/new')
  const { said } = opened()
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

test('nothing is stored before the person does something in the form, reading goes on', async () => {
  carry(carried(), '/apps/planner/new')
  const { session, send } = opened()

  expect((await send('post', { title: 'Offer' })).errors).toEqual({ visit: 'begun' })
  expect(world.call).not.toHaveBeenCalled()
  expect((await send('get')).errors).toEqual({})
  expect(session.begun.holdsBack()).toBe(true)
})

test('a field filled by the browser is no press, a key in the form is one', async () => {
  carry(carried(), '/apps/planner/new')
  const { session, send } = opened()

  session.emit(2, 'change', 'filled')
  expect((await send('post')).errors).toEqual({ visit: 'begun' })
  world.presses += 1
  expect((await send('post')).errors).toEqual({ visit: 'begun' })
  session.emit(2, 'change', 'typed')
  expect((await send('post')).errors).toEqual({})
  expect(session.begun.holdsBack()).toBe(false)
})

test('a page opened as always stores as always', async () => {
  const { send } = opened()
  expect((await send('post', { read: true })).errors).toEqual({})
})

test('a file is handed over when the form is saved, once, and its reference becomes its id', async () => {
  carry(carried(), '/apps/planner/new')
  const { session, send } = opened()
  world.presses += 1
  session.emit(2, 'change', 'typed')

  await send('post', { title: 'draft' })
  expect(world.handOver).not.toHaveBeenCalled()
  await send('post', { title: 'Offer', files: [FILE.id] })
  await send('post', { files: [FILE.id] })

  expect(world.handOver.mock.calls).toEqual([['planner', { what: 'event', node: 41, from: 'letters' }]])
  expect(world.call.mock.calls[1]?.[0]).toMatchObject({ data: { title: 'Offer', files: ['41'] } })
})

test('a file the form does not show is not handed over, a refused one stores nothing', async () => {
  carry(carried(), '/apps/planner/new')
  const hidden = opened(form.slice(0, 2).map((node, index): WireNode => (index === 0 ? [1, 'Page', { title: 'New' }, [], [2]] : node)))
  world.presses += 1
  hidden.session.emit(2, 'change', 'typed')
  expect((await hidden.send('post', { files: [FILE.id] })).errors).toHaveProperty('files')
  expect(world.handOver).not.toHaveBeenCalled()

  carry(carried(), '/apps/planner/new')
  world.handOver.mockRejectedValue(new Error('gone'))
  const { session, send } = opened()
  world.presses += 1
  session.emit(2, 'change', 'typed')
  expect((await send('post', { files: [FILE.id] })).errors).toHaveProperty('files')
  expect(world.call).not.toHaveBeenCalled()
})
