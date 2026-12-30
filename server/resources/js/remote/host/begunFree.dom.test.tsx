import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { ASK, begun, carried, NEXT, opened, SEARCH, startAnew, TABS, theWorld, TITLE } from './begunPage.dom.tsx'
import { inertia, router, went } from './begunRouter.dom.tsx'
import { carry } from './carried.ts'
import { watchCrossings } from './crossings.ts'
import { sessions } from './openSessions.ts'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), router: (await import('./begunRouter.dom.tsx')).router }))

const world = theWorld()
startAnew()
let stop = () => {}
beforeEach(() => {
  inertia.went.length = 0
  history.replaceState(null, '', '/apps/planner/new')
  stop = watchCrossings()
})
afterEach(() => {
  stop()
  sessions.clear()
})

const shownIn = (page: ReturnType<typeof opened>) => {
  sessions.set('planner', page.session)
  return page
}

const waitsFor = async (page: ReturnType<typeof opened>) => {
  const joined = vi.fn()
  void page.session.begun.free().then(joined)
  await Promise.resolve()
  return joined
}

test('a press that leads on lets nothing go that waited for the person', async () => {
  const page = shownIn(begun())
  const joined = await waitsFor(page)
  page.input()
  page.act(NEXT, 'press')
  await went()
  expect(joined).not.toHaveBeenCalled()
  page.visit('/sent')
  await went()
  world.now += 60_000
  page.input()
  page.act(TITLE, 'change', 'typed')
  await went()
  expect(joined).not.toHaveBeenCalled()
})

async function pressed(node = NEXT, name = 'press') {
  const page = shownIn(begun())
  const joined = await waitsFor(page)
  page.input()
  page.act(node, name)
  return { ...page, times: async () => (await went(), joined.mock.calls.length) }
}

test('what waited goes on by typing, by a save, or by a press the app has handled without leading on, never by time', async () => {
  vi.useFakeTimers()
  const typed = await pressed()
  typed.act(TITLE, 'change', 'typed')
  expect(await typed.times()).toBe(1)
  const stored = await pressed()
  stored.visit('/', 'post')
  expect(await stored.times()).toBe(1)
  const waited = await pressed()
  world.now += 60_000
  vi.advanceTimersByTime(60_000)
  expect(await waited.times()).toBe(0)
  waited.handled()
  expect(await waited.times()).toBe(1)
  vi.useRealTimers()
})

test('a question of the app frees nothing, neither when it opens nor when it is closed again', async () => {
  const page = await pressed()
  const question = (open: boolean): WireNode => [ASK, 'Dialog', { title: 'Discard this?', open, confirm: { label: 'Discard' } }, ['confirm', 'close'], []]
  page.handled([question(true)])
  expect(await page.times()).toBe(0)
  page.input()
  page.act(ASK, 'close')
  page.handled([question(false)])
  expect(await page.times()).toBe(0)
  page.act(ASK, 'confirm')
  page.visit('/sent')
  expect(await page.times()).toBe(0)
  expect(page.session.begun.now()).toBeNull()
})

test('the question whether to leave frees nothing', async () => {
  const page = await pressed()
  page.session.departures.guard(() => undefined)
  page.visit('/sent', 'get', true)
  page.handled()
  expect(await page.times()).toBe(0)
  expect(await page.send('post')).toEqual({ visit: 'begun' })
  expect(await page.times()).toBe(0)
})

test('an app that asks its server first and leads on then, however slow, ends it and frees nothing', async () => {
  const page = await pressed()
  let done = () => {}
  world.call.mockImplementationOnce(() => new Promise((resolve) => (done = () => resolve({ errors: {}, value: null }))))
  const slow = page.send('get')
  await vi.waitFor(() => expect(world.call).toHaveBeenCalled())
  page.handled()
  expect(await page.times()).toBe(0)
  world.now += 20_000
  done()
  await slow
  page.handled()
  expect(await page.times()).toBe(0)
  page.visit('/sent')
  expect(await page.times()).toBe(0)
  expect(page.session.begun.now()).toBeNull()
})

test('leaving through the shell while the app is still busy with a press frees nothing', async () => {
  const page = await pressed()
  router.visit('/home')
  page.handled()
  expect(await page.times()).toBe(0)
})

test.each([
  ['a tab', TABS, 'change'],
  ['a search', SEARCH, 'submit'],
  ['a field of choices', TITLE, 'change'],
])('%s that leads to another path ends it like a button, whatever its event is called', async (_name, node, event) => {
  const page = shownIn(begun())
  const joined = await waitsFor(page)
  page.input(world.now, world.now, null, false)
  page.act(node, event)
  page.visit('/sent')
  expect(await went()).toEqual([{ address: '/apps/planner/sent', headers: {} }])
  expect(page.session.begun.now()).toBeNull()
  expect(joined).not.toHaveBeenCalled()
})

test('leaving through the shell ends it also beside an older letter, whose window stays while its own is closed', async () => {
  const page = shownIn(opened())
  page.windows(21)
  carry(carried(), '/apps/planner/new')
  page.mount()
  page.windows(21, 22)
  world.now += 1000
  const joined = await waitsFor(page)
  page.input()
  page.act(NEXT, 'press')
  page.session.left()
  expect(page.session.begun.now()).toBeNull()
  expect(page.session.begun.from(22)).toBeUndefined()
  expect(page.destroyed).not.toHaveBeenCalled()
  expect(page.said.flatMap((message) => (message.t === 'event' && message.name === 'close' ? [message.node] : []))).toEqual([22])
  page.input()
  page.act(TITLE, 'change', 'typed')
  await went()
  expect(joined).not.toHaveBeenCalled()
})

