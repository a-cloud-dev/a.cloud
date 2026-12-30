import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { begun, carried, FILE, NEXT, opened, startAnew, theWorld, TITLE } from './begunPage.dom.tsx'
import { carry } from './carried.ts'
import { watchCrossings } from './crossings.ts'
import { sessions } from './openSessions.ts'

type Options = { onSuccess?: () => void; onFinish?: () => void; method?: string; async?: boolean }
type Visit = { method: string; url: URL; prefetch: boolean; async: boolean; headers: Record<string, string> }
type Event = { detail: { visit: Visit } }

type Went = { address: string; headers: Record<string, string>; options: Options }
const inertia = vi.hoisted((): { before: Set<(event: Event) => unknown>; went: Went[] } => ({ before: new Set(), went: [] }))
vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  router: {
    on: (name: string, run: (event: Event) => unknown) => {
      if (name === 'before') inertia.before.add(run)
      return () => inertia.before.delete(run)
    },
    visit: (address: string, options: Options = {}) => {
      const visit = { method: options.method ?? 'get', url: new URL(address, location.origin), prefetch: false, async: options.async ?? false, headers: {} }
      if ([...inertia.before].map((run) => run({ detail: { visit } })).includes(false)) return
      inertia.went.push({ address: `${visit.url.pathname}${visit.url.search}${visit.url.hash}`, headers: visit.headers, options })
    },
  },
}))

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

const HELD = { 'X-Begun': 'held' }
const shownIn = (page: ReturnType<typeof opened>) => {
  sessions.set('planner', page.session)
  return page
}
const went = async () => {
  await Promise.resolve()
  return inertia.went.map(({ address, headers }) => ({ address, headers }))
}

test('a pressed link to another path ends what was begun: worker, values and files are gone, the target opens as always', async () => {
  const { session, input, destroyed } = shownIn(begun())
  input()
  session.follow('/apps/planner/sent')
  expect(await went()).toEqual([{ address: '/apps/planner/sent', headers: {} }])
  expect(destroyed).toHaveBeenCalled()
  expect(session.begun.now()).toBeNull()
  expect(session.begun.file(FILE.id)).toBeUndefined()
  expect(session.state().tree.nodes.size).toBe(0)
})

test('a pressed button whose app leads to another path ends it as well', async () => {
  const { session, input, act, visit } = shownIn(begun())
  input()
  act(NEXT, 'press')
  visit('/sent')
  expect(await went()).toEqual([{ address: '/apps/planner/sent', headers: {} }])
  expect(session.begun.now()).toBeNull()
})

test('without a press, by a press from before or to the same path everything stays held', async () => {
  const { session, input, visit, destroyed } = shownIn(begun())
  visit('/sent')
  input(9000, world.now)
  session.follow('/apps/planner/list')
  input()
  session.follow('/apps/planner/new?tab=2')
  expect(await went()).toEqual(['/apps/planner/sent', '/apps/planner/list', '/apps/planner/new?tab=2'].map((address) => ({ address, headers: HELD })))
  expect(destroyed).not.toHaveBeenCalled()
  expect(session.begun.now()).not.toBeNull()
})

test('an app cannot use a press on something else to end it', async () => {
  const { input, visit, act, session } = shownIn(begun())
  input()
  visit('/sent')
  expect(await went()).toEqual([{ address: '/apps/planner/sent', headers: HELD }])
  act(TITLE, 'change', 'typed')
  visit('/list')
  await went()
  expect(session.begun.now()).not.toBeNull()
})

test('a form someone typed in, or that already sent something, stays', async () => {
  const typed = shownIn(begun())
  typed.input()
  typed.act(TITLE, 'change', 'typed')
  world.now += 100
  typed.input()
  typed.act(NEXT, 'press')
  typed.visit('/sent')
  expect(typed.session.begun.now()).not.toBeNull()

  const sent = shownIn(begun())
  sent.input()
  sent.act(NEXT, 'press')
  await sent.send('post', { title: 'Offer' })
  sent.visit('/sent')
  await went()
  expect(sent.session.begun.now()).not.toBeNull()
  expect(sent.destroyed).not.toHaveBeenCalled()
})

test('an address that carries a begun value opens without its query', async () => {
  for (const [given, opens] of [
    ['/sent?q=My%20Offer%20now', '/sent'],
    ['/sent?file=offer.pdf#x', '/sent'],
    ['/sent#Offer', '/sent'],
    ['/sent?in=all#top', '/sent?in=all#top'],
  ]) {
    const { session, input } = shownIn(begun())
    input()
    session.follow(`/apps/planner${given}`)
    expect((await went()).at(-1)?.address).toBe(`/apps/planner${opens}`)
  }
})

test('the page that opens afterwards knows nothing of it, also when it is the same view, and also on the way back', async () => {
  const { session, input, said, mount, ready } = shownIn(begun())
  const before = said.length
  input()
  session.follow('/apps/planner/sent')
  await went()
  session.update({ view: 'New', data: { list: 1 }, errors: {}, locale: 'en' })
  ready()
  mount('New')
  const mounts = said.slice(before).filter((message) => message.t === 'mount')
  expect(mounts).toHaveLength(2)
  expect(mounts.some((message) => 'begun' in message)).toBe(false)
})

test('when the target does not open, the page comes back as one opened as always', async () => {
  const { session, input, said, ready } = shownIn(begun())
  const before = said.length
  input()
  session.follow('/apps/planner/sent')
  await went()
  inertia.went.at(-1)?.options.onFinish?.()
  ready()
  const mounts = said.slice(before).filter((message) => message.t === 'mount')
  expect(mounts).toHaveLength(1)
  expect(mounts[0]).not.toHaveProperty('begun')
})

test('a page behind a plain link is freed by a press that leads on, and its worker stays', async () => {
  carry({ ...carried(), message: null, nodes: {}, isLink: true }, '/apps/planner/new?title=x')
  const { session, input, destroyed, send } = shownIn(opened())
  world.now += 1000
  input()
  session.follow('/apps/planner/sent')
  expect(await went()).toEqual([{ address: '/apps/planner/sent', headers: {} }])
  expect(destroyed).not.toHaveBeenCalled()
  expect(session.begun.shown()).toBeNull()
  expect(await send('post')).toEqual({})
})

test("a letter of one's own that was open before is not thrown away with the form", async () => {
  const page = shownIn(opened())
  page.windows(21)
  carry(carried(), '/apps/planner/new')
  page.mount()
  page.windows(21, 22)
  world.now += 1000
  page.input()
  page.session.follow('/apps/planner/sent')
  expect(await went()).toEqual([{ address: '/apps/planner/sent', headers: {} }])
  expect(page.destroyed).not.toHaveBeenCalled()
  expect(await page.send('post')).toEqual({ visit: 'begun' })
})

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

test('what waited goes on once a press is known not to have led on: by typing, by what the app stores, or a while after the last press', async () => {
  vi.useFakeTimers()
  const pressed = async () => {
    const page = shownIn(begun())
    const joined = await waitsFor(page)
    page.input()
    page.act(NEXT, 'press')
    return { ...page, joined }
  }
  const typed = await pressed()
  typed.act(TITLE, 'change', 'typed')
  const again = await pressed()
  world.now += 100
  again.input()
  again.act(NEXT, 'press')
  const stored = await pressed()
  stored.visit('/', 'post')
  const waited = await pressed()
  await went()
  expect([typed, again, stored, waited].map(({ joined }) => joined.mock.calls.length)).toEqual([1, 0, 1, 0])
  vi.advanceTimersByTime(3000)
  await went()
  expect([again, waited].map(({ joined }) => joined.mock.calls.length)).toEqual([1, 1])
  vi.useRealTimers()
})

test('a pressed button that leads on beside an older letter leaves the refusal where it is', async () => {
  const page = shownIn(opened())
  page.windows(21)
  carry(carried(), '/apps/planner/new')
  page.mount()
  page.windows(21, 22)
  world.now += 1000
  const joined = await waitsFor(page)
  page.input()
  page.act(NEXT, 'press')
  page.visit('/sent')
  expect(await went()).toEqual([{ address: '/apps/planner/sent', headers: {} }])
  expect(await page.send('post')).toEqual({ visit: 'begun' })
  expect(joined).not.toHaveBeenCalled()
})

test('behind a plain link, what waited on the page that is left goes on only when the next one stands', async () => {
  carry({ ...carried(), message: null, nodes: {}, isLink: true }, '/apps/planner/new?title=x')
  const page = shownIn(opened())
  world.now += 1000
  const joined = await waitsFor(page)
  page.input()
  page.act(NEXT, 'press')
  page.visit('/sent')
  await went()
  expect(joined).not.toHaveBeenCalled()
  page.mount('Sent')
  await vi.waitFor(() => expect(joined).toHaveBeenCalled())
})

test('a begun value is taken out of a query on the same path as well', async () => {
  const { session, input, visit } = shownIn(begun())
  visit('/new?draft=Offer')
  input()
  session.follow('/apps/planner/new?q=My%20Offer&tab=2')
  visit('/new?tab=2')
  expect((await went()).map(({ address }) => address)).toEqual(['/apps/planner/new', '/apps/planner/new', '/apps/planner/new?tab=2'])
  expect(session.begun.now()).not.toBeNull()
})
