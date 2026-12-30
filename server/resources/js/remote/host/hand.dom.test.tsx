import { http, router } from '@inertiajs/react'
import { afterAll, afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { GuestMessage, WireNode } from '@a-cloud/ui/protocol'
import type { RealInput } from '@/ui/dom/realInput'
import { later } from '@/ui/timers'
import { prepareLateParts } from './lateParts.ts'
import { createSession, type Load } from './session.ts'

const world = vi.hoisted((): { last: RealInput | null } => ({ last: null }))
vi.mock('@/ui/dom/realInput', async (original) => ({ ...(await original<typeof import('@/ui/dom/realInput')>()), lastInput: () => world.last }))

const plugin = { id: 'notes', name: 'Notes', icon: 'note' as const, nav: [], bundle: '/apps/notes/bundle/x.js', digest: 'x' }
type Change = { t: 'call' | 'visit'; method: 'get' | 'post' }

const page: WireNode[] = [[1, 'Page', { title: 'x' }, [], []]]
const before = http.getClient()
let sent: Headers[] = []
const leave = (headers: object | undefined) => {
  const left = new Headers()
  for (const [name, value] of Object.entries(headers ?? {})) left.set(name, String(value))
  sent.push(left)
}

const input = (more: Partial<RealInput> = {}): RealInput => {
  const at = performance.now()
  return { down: at, at, target: document.querySelector('#main'), typed: false, ...more }
}

beforeEach(() => {
  document.body.innerHTML = '<nav></nav><main id="main"></main>'
  world.last = null
  sent = []
  http.setClient({
    request: ({ headers }) => {
      leave(headers)
      return Promise.resolve({ status: 200, data: '{}', headers: {} })
    },
  })
  vi.spyOn(router, 'visit').mockImplementation((_url, options) => {
    leave(options?.headers)
    if (options?.onFinish) Reflect.apply(options.onFinish, undefined, [])
  })
})
afterEach(() => void vi.restoreAllMocks())
afterAll(() => http.setClient(before))

async function start() {
  await prepareLateParts()
  let hear: Parameters<Load>[1] | undefined
  const session = createSession(plugin, (_plugin, listener) => {
    hear = listener
    return { post: () => undefined, destroy: () => undefined }
  })
  session.mount({ view: 'home', data: {}, errors: {}, locale: 'en' })
  await new Promise<void>((resolve) => later(resolve, 0))
  hear?.message({ t: 'ready' })
  hear?.message({ t: 'commit', i: 1, nodes: page, roots: [1], ack: 0 })
  let id = 0
  const ask = async (message: Change, more: object = {}) => {
    id += 1
    const count = sent.length
    const asked: GuestMessage = { ...message, i: 1, id, path: '/people' }
    hear?.message(Object.assign(asked, more))
    await vi.waitFor(() => expect(sent.length).toBe(count + 1))
    return sent.at(-1)?.get('X-Plugin-By-Hand') ?? undefined
  }
  const press = (name = 'press', more: Partial<RealInput> = {}) => {
    world.last = input(more)
    session.emit(1, name, null)
  }
  return { session, ask, press }
}

const CALL = { t: 'call', method: 'post' } as const
const VISIT = { t: 'visit', method: 'post' } as const

test('a change an app sends by itself is not by hand', async () => {
  const { session, ask } = await start()

  expect(await ask(CALL)).toBeUndefined()
  expect(await ask(VISIT)).toBeUndefined()
  session.emit(1, 'press', null)
  expect(await ask(CALL)).toBeUndefined()
})

test.each([CALL, VISIT])('one press is one change by hand', async (change) => {
  const { session, ask, press } = await start()
  press()
  expect(await ask({ ...change, method: 'get' })).toBeUndefined()
  expect(await ask(change)).toBe('1')
  expect(await ask(change)).toBeUndefined()
  session.emit(1, 'choose', null)
  expect(await ask(change)).toBeUndefined()
  press()
  expect(await ask(change)).toBe('1')
})

test('a press is too old after five seconds', async () => {
  const { ask, press } = await start()
  press('press', { at: performance.now() - 5001 })
  expect(await ask(CALL)).toBeUndefined()
  press('press', { at: performance.now() - 4000 })
  expect(await ask(CALL)).toBe('1')
})

test('typing, what shows itself and a press outside of the page are no press in the app', async () => {
  const { ask, press } = await start()
  press('change', { typed: true })
  expect(await ask(CALL)).toBeUndefined()
  for (const name of ['visible', 'message', 'close']) {
    press(name)
    expect(await ask(CALL)).toBeUndefined()
  }
  press('commit', { target: document.querySelector('nav') })
  expect(await ask(CALL)).toBeUndefined()
  press('commit')
  expect(await ask(CALL)).toBe('1')
})

test('what a frame of the app says is no press of the person', async () => {
  const { session, ask, press } = await start()
  session.byFrame(() => press())

  expect(await ask(CALL)).toBeUndefined()
})

test('headers an app names never leave', async () => {
  const { ask } = await start()
  const own = { headers: { 'X-Plugin-By-Hand': '1', 'x-own': '1' }, only: ['a'], files: ['X-Plugin-By-Hand: 1'] }

  for (const change of [CALL, VISIT]) {
    expect(await ask(change, own)).toBeUndefined()
    expect(sent.at(-1)?.has('x-own')).toBe(false)
  }
})
