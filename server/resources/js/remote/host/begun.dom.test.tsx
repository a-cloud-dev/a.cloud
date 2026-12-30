import { expect, test, vi } from 'vitest'
import { begun, carried, FILE, NEXT, opened, REFUSED, SAVE, TITLE, theWorld, startAnew } from './begunPage.dom.tsx'
import { carry } from './carried.ts'

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  router: { visit: (_url: string, { onFinish }: { onFinish: () => void }) => onFinish() },
}))

const world = theWorld()
startAnew()

test('what was begun reaches the page once, and nothing tells it which file it is', () => {
  const { said } = begun()
  const mounted = said.filter((message) => message.t === 'mount')

  expect(mounted).toHaveLength(1)
  expect(mounted[0]).toMatchObject({ begun: { what: 'event', values: { title: 'Offer', files: [FILE] } } })
  expect(JSON.stringify(mounted)).not.toContain('letters')
  expect(JSON.stringify(mounted.map((message) => message.begun))).not.toContain('41')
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
  expect(session.begun.isStrict()).toBe(true)
})

test('a page that fails while it may only read is named to its author', async () => {
  const warned = vi.spyOn(console, 'warn').mockImplementation(() => undefined)
  world.call.mockResolvedValue({ errors: { call: 'failed 500' }, value: undefined })
  const { send, input, act } = begun()
  expect(await send('get')).toEqual({ call: 'failed 500' })
  expect(warned.mock.calls).toEqual([[expect.stringContaining('plugin planner: GET / failed.')]])
  input()
  act(TITLE, 'change', 'typed')
  await send('get')
  expect(warned).toHaveBeenCalledTimes(1)
})

test('another view of the app keeps the guard, back and forth as well', async () => {
  const { send, mount, act, input } = begun()
  for (const view of ['List', 'New', 'List']) {
    mount(view)
    expect(await send('post')).toEqual(REFUSED)
  }
  world.now += 1000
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

test('a page opened by a link of another app stores nothing by itself, without values, and reads as always', async () => {
  carry({ ...carried(), message: null, nodes: {}, isLink: true }, '/apps/planner/new?title=x')
  const { said, send, session } = opened()
  await send('get')
  expect(world.call.mock.calls[0]?.[0].headers).not.toHaveProperty('X-Begun')
  expect(session.begun.isStrict()).toBe(false)
  expect(said.find((message) => message.t === 'mount')).not.toHaveProperty('begun')
  expect(await send('post')).toEqual(REFUSED)
  expect(session.begun.shown()?.from.name).toBe('Letters')
})

test('a window that belongs to what was begun is named after it until it is sent, one from before is not', async () => {
  const { session, windows, mount, input, act, visit } = opened()
  windows(21)
  carry(carried(), '/apps/planner/new')
  mount()
  windows(21, 22)
  expect(session.begun.from(21)).toBeUndefined()
  expect(session.begun.from(22)?.name).toBe('Letters')

  world.now += 1000
  input()
  act(TITLE, 'change', 'typed')
  windows(21, 22, 23)
  expect(session.begun.from(22)?.name).toBe('Letters')
  expect(session.begun.from(23)).toBeUndefined()
  visit('/', 'post')
  await vi.waitFor(() => expect(session.begun.from(22)).toBeUndefined())
})

const givenIn = (said: ReturnType<typeof begun>['said']) => said.flatMap((message) => (message.t === 'mount' ? ['begun' in message ? message.begun : null] : []))

test('a form drawn anew gets the values again as long as nobody touched it, and is held as before', async () => {
  const { session, said, mount, send, input, act } = begun()
  input()
  act(NEXT, 'press')
  mount('New')
  expect(givenIn(said)).toEqual([carried().message, carried().message])
  expect(session.begun.shown()?.from.name).toBe('Letters')
  expect(await send('post')).toEqual(REFUSED)
})

test('once somebody typed, the values and the line go together', () => {
  const { session, said, mount, input, act } = begun()
  input()
  act(TITLE, 'change', 'typed')
  mount('New')
  expect(givenIn(said)).toEqual([carried().message, null])
  expect(session.begun.shown()).toBeNull()
})

test('a page that stopped and starts anew gets the values again, or loses the line with them', () => {
  const untouched = begun()
  untouched.session.retry()
  untouched.ready()
  expect(givenIn(untouched.said)).toEqual([carried().message, carried().message])
  const typed = begun()
  typed.input()
  typed.act(TITLE, 'change', 'typed')
  typed.session.retry()
  typed.ready()
  expect(givenIn(typed.said)).toEqual([carried().message, null])
  expect(typed.session.begun.shown()).toBeNull()
})

test('a form that lives on in its window is not given the values a second time, and the line goes when that window is closed', () => {
  const { session, said, mount, windows } = begun()
  windows(22)
  mount('Other')
  expect(givenIn(said)).toEqual([carried().message, null])
  expect(session.begun.shown()).not.toBeNull()
  mount('Other')
  expect(givenIn(said)).toEqual([carried().message, null, null])
  expect(session.begun.shown()).toBeNull()
})
