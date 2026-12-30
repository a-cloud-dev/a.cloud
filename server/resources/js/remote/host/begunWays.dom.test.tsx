import { act, useRef } from 'react'
import { router } from '@inertiajs/react'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { control, draw, press } from '@/test-page'
import { placeOf } from '@/ui/dom/bringIntoSight'
import { begun, REFUSED, SAVE, startAnew, theWorld } from './begunPage.dom.tsx'
import { watchCrossings } from './crossings.ts'
import { linkOf } from './linkOf.ts'
import { sessions } from './openSessions.ts'
import { RemoteNode } from './RemoteNode.tsx'
import { useSurfaceAsking, type Ask } from './surfaceAsk.tsx'

type Went = { address: string; isHeld: boolean }
type Way = [string, (page: ReturnType<typeof begun>, to: string) => Promise<void>]

const world = theWorld()
startAnew()
let went: Went[] = []
let stops: (() => void)[] = []
beforeEach(() => {
  went = []
  history.replaceState(null, '', '/apps/planner/new')
  stops = [
    watchCrossings(),
    router.on('before', (event) => {
      const { url, headers } = event.detail.visit
      if (!event.defaultPrevented) went.push({ address: `${url.pathname}${url.search}`, isHeld: headers['X-Begun'] === 'held' })
      return false
    }),
  ]
})
afterEach(() => {
  stops.forEach((stop) => stop())
  sessions.clear()
})

const MENU = 50
const entries = (to: string) => [{ id: 'on', label: 'Go on', to }]

async function choose(page: ReturnType<typeof begun>): Promise<void> {
  await vi.waitFor(async () => {
    await act(async () => undefined)
    expect(control('Go on').getAttribute('href')).toMatch(/^\/apps\/planner\//)
  })
  world.now += 1000
  page.input()
  await press('Go on')
}

async function byMenu(page: ReturnType<typeof begun>, to: string): Promise<void> {
  page.handled([[MENU, 'Menu', { label: 'More', items: entries(to) }, ['choose'], []], [1, 'Page', { title: 'New' }, [], [MENU]]])
  await draw(<RemoteNode session={page.session} id={MENU} />)
  await act(async () => void control('More').dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 })))
  await choose(page)
}

async function bySurface(page: ReturnType<typeof begun>, to: string): Promise<void> {
  const asking: { ask?: Ask } = {}
  function Surface() {
    const frame = useRef<HTMLIFrameElement>(null)
    const { ask, shown } = useSurfaceAsking(frame, 'Planner', { copy: async () => undefined, link: (address) => linkOf(page.session, address), beginning: { offers: () => [], run: () => undefined, entries: () => [] } })
    return (
      <>
        <iframe ref={frame} title="Drawing" />
        <button type="button" onClick={() => (asking.ask = ask)}>
          Ready
        </button>
        {shown}
      </>
    )
  }
  await draw(<Surface />)
  await press('Ready')
  void asking.ask?.({ t: 'menu', id: 1, clicked: true, anchor: { x: 1, y: 1, width: 0, height: 0 }, keyboard: false, label: 'More', entries: entries(to) }, { clickArrived: async () => true })
  await choose(page)
}

const WAYS: Way[] = [
  ['an entry of a menu', byMenu],
  ['an entry of the menu of a surface', bySurface],
]

test.each(WAYS)('%s that leads to another path ends what was begun and carries no value of it', async (_name, by) => {
  const page = begun()
  sessions.set('planner', page.session)

  await by(page, '/sent?q=My%20Offer')
  await vi.waitFor(() => expect(went).toEqual([{ address: '/apps/planner/sent', isHeld: false }]))

  expect(page.destroyed).toHaveBeenCalled()
  expect(page.session.begun.now()).toBeNull()
})

test.each(WAYS)('%s that stays on the path of the form leaves it held and carries no value of it', async (_name, by) => {
  const page = begun()
  sessions.set('planner', page.session)

  await by(page, '/new?q=My%20Offer')

  expect(went).toEqual([{ address: '/apps/planner/new', isHeld: true }])
  expect(page.destroyed).not.toHaveBeenCalled()
  expect(await page.send('post')).toEqual(REFUSED)
})

test('a page that brings a place into sight leads nowhere and frees nothing, also right after a press', async () => {
  const page = begun()
  sessions.set('planner', page.session)
  const holder = await draw(<div data-place={placeOf('planner', SAVE)} />)
  const place = holder.querySelector<HTMLElement>('[data-place]')
  const scrolled = vi.fn()
  Object.assign(place ?? {}, { scrollIntoView: scrolled, getBoundingClientRect: () => new DOMRect(0, 5000, 10, 10) })
  const address = location.href

  page.input()
  page.show(SAVE)
  await vi.waitFor(() => expect(scrolled).toHaveBeenCalled())

  expect([went, location.href]).toEqual([[], address])
  expect(page.session.begun.shown()).not.toBeNull()
  expect(await page.send('post')).toEqual(REFUSED)
})
