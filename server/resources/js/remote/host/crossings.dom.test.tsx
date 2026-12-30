import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { InstalledApp } from '@/types/api'
import { carry, take } from './carried.ts'
import { arrivedByLink, watchArrivals } from './arrivals.ts'
import { watchCrossings } from './crossings.ts'
import { linkOf } from './linkOf.ts'
import { ASSISTANT, FILES, noteCrossing } from '@/ui/dom/crossing'
import { sessions } from './openSessions.ts'
import { createSession } from './session.ts'

type Event = { detail: { visit: { method: string; url: URL; prefetch: boolean; headers: Record<string, string> } } | { page: { url: string } } }
const heard = vi.hoisted(() => new Set<{ name: string; run: (event: Event) => void }>())
const tell = (wanted: string, event: Event) => heard.forEach(({ name, run }) => name === wanted && run(event))
vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  router: {
    on: (name: string, run: (event: Event) => void) => {
      const one = { name, run }
      heard.add(one)
      return () => heard.delete(one)
    },
  },
}))

const app = (id: string) => ({ id, name: id.toUpperCase(), icon: 'inbox' as const, nav: [], bundle: '/x.js', digest: 'x' })
const letters = createSession(app('letters'), () => ({ post: () => undefined, destroy: () => undefined }))
const go = (address: string, more: { method?: string; prefetch?: boolean } = {}) => {
  const visit = { method: 'get', prefetch: false, headers: {}, url: new URL(address, location.origin), ...more }
  tell('before', { detail: { visit } })
  return visit.headers
}
const landed = (url: string) => tell('navigate', { detail: { page: { url } } })
const HELD = { 'X-Begun': 'held' }

let stops: (() => void)[] = []
beforeEach(() => {
  history.replaceState(null, '', '/apps/letters/3')
  sessions.set('letters', letters)
  stops = [watchArrivals(), watchCrossings()]
})
afterEach(() => {
  stops.forEach((stop) => stop())
  sessions.clear()
  carry(null, '')
  vi.restoreAllMocks()
})

test('a link an app shows into another app, with a query, arrives as begun there, without values, and reads as always', () => {
  const to = linkOf(letters, '/apps/mail/?compose=new&title=secret') ?? ''
  expect(go(to, { prefetch: true })).toEqual({})
  expect(take('mail')).toBeNull()

  expect(go(to)).toEqual({})
  landed(to)
  expect(take('mail')).toMatchObject({ message: null, from: { app: 'letters', name: 'LETTERS', address: '/apps/letters/3' } })
})

test('the whole address of this cloud is no way around it', () => {
  const to = linkOf(letters, `${location.origin}/apps/mail/?compose=new`)
  expect(to).toBe('/apps/mail?compose=new')
  go(to ?? '')
  expect(take('mail')).toMatchObject({ message: null, isLink: true })
  expect(linkOf(letters, `${location.origin}/apps/letters/9`)).toBe('/apps/letters/9')
})

test('opening an app from the shell, by an address without a query, and pages of the app itself stay as always', () => {
  go('/apps/mail/7?a=1')
  go(linkOf(letters, '/apps/mail') ?? '')
  go(linkOf(letters, '/apps/mail/7') ?? '')
  go(linkOf(letters, '/9?a=1') ?? '')
  linkOf(letters, '/apps/mail/7?a=2')
  history.replaceState(null, '', '/apps/mail/1')
  go('/apps/mail/7?a=2')
  history.replaceState(null, '', '/home')
  go('/apps/mail/7?a=2')
  expect(take('mail')).toBeNull()
})

test('an app that leads on to another page of its own keeps the guard and loses the values', () => {
  const from = { app: 'letters', name: 'Letters', address: '/apps/letters/3', icon: 'inbox' as const }
  const begun = { app: 'mail', message: { what: 'mail', values: { title: 'x' } }, nodes: { a: 1 }, from, isTab: false }
  carry(begun, '/apps/mail/new')
  expect(go('/apps/mail/new')).toEqual(HELD)
  landed('/apps/mail/other')
  expect(take('mail')).toMatchObject({ message: null, nodes: {} })
  carry(begun, '/apps/mail/new')
  landed('/files')
  expect(take('mail')).toBeNull()
})

test('leaving for another place tells every app that is left', () => {
  const left = vi.spyOn(letters, 'left')
  landed('/apps/letters/4')
  expect(left).not.toHaveBeenCalled()
  landed('/files')
  expect(left).toHaveBeenCalled()
})

test('what already arrived in a tab is not replaced by the link that opened it', () => {
  const from = { app: 'letters', name: 'Letters', address: '/apps/letters/3', icon: 'inbox' }
  vi.spyOn(document, 'referrer', 'get').mockReturnValue(`${location.origin}/apps/letters/3`)
  history.replaceState(null, '', '/apps/mail/new')
  carry({ app: 'mail', message: { what: 'mail', values: { title: 'x' } }, nodes: {}, from, isTab: true }, '/apps/mail/new')
  arrivedByLink([{ id: 'letters', name: 'Letters', logo: null, apps: [] }])
  expect(take('mail')).toMatchObject({ message: { values: { title: 'x' } }, isTab: true })
})

test('a link opened in a tab of its own is held as well', () => {
  const apps: InstalledApp[] = [{ id: 'letters', name: 'Letters', logo: null, apps: [{ id: 'letters', name: 'Letters', icon: 'inbox', href: '/apps/letters' }] }]
  const before = vi.spyOn(document, 'referrer', 'get').mockReturnValue(`${location.origin}/apps/letters/3`)
  history.replaceState(null, '', '/apps/mail/?compose=new')
  arrivedByLink(apps)
  expect(take('mail')).toMatchObject({ message: null, from: { app: 'letters', icon: 'inbox' } })
  for (const address of ['/apps/mail', '/apps/mail/7']) {
    history.replaceState(null, '', address)
    arrivedByLink(apps)
    expect(take('mail')).toBeNull()
  }
  before.mockReturnValue('https://elsewhere.example/apps/letters/3')
  history.replaceState(null, '', '/apps/mail/?compose=new')
  arrivedByLink(apps)
  expect(take('mail')).toBeNull()
})

test('a link in an answer of the assistant or in a shown file is held in another app, and names where it stood', () => {
  for (const [place, from, name] of [['/files', FILES, 'Files'], ['/apps/letters/3', FILES, 'Files'], ['/home', ASSISTANT, 'AI Assistant']] as const) {
    history.replaceState(null, '', place)
    noteCrossing('/apps/mail?compose=new', from)
    go('/apps/mail?compose=new')
    expect(take('mail')).toMatchObject({ message: null, isLink: true, from: { app: null, name, address: place } })
  }
})

test('a link in any text the cloud itself shows is held as well', () => {
  history.replaceState(null, '', '/files')
  noteCrossing('/apps/mail?compose=new')
  go('/apps/mail?compose=new')
  expect(take('mail')).toMatchObject({ isLink: true })
})

test('it is held also before any app was opened', () => {
  stops.forEach((stop) => stop())
  sessions.clear()
  stops = [watchArrivals()]
  history.replaceState(null, '', '/files')
  noteCrossing('/apps/mail?compose=new', FILES)
  expect(go('/apps/mail?compose=new', { prefetch: true })).toEqual({})
  expect(take('mail')).toBeNull()
  go('/apps/mail?compose=new')
  expect(take('mail')).toMatchObject({ isLink: true, from: { name: 'Files' } })
})

test('a link out of Files opened in a tab of its own is held as well', () => {
  vi.spyOn(document, 'referrer', 'get').mockReturnValue(`${location.origin}/files`)
  history.replaceState(null, '', '/apps/mail/?compose=new')
  arrivedByLink([])
  expect(take('mail')).toMatchObject({ isLink: true, from: { app: null, name: 'Files' } })
})

test('a link in a text on any page of the shell is held and named, also in a tab of its own, but not after signing in', () => {
  const before = vi.spyOn(document, 'referrer', 'get')
  for (const [place, name] of [['/files/folders/3', 'Files'], ['/home', 'a.cloud'], ['/search?q=x', 'a.cloud']] as const) {
    history.replaceState(null, '', place)
    noteCrossing('/apps/mail?compose=new')
    go('/apps/mail?compose=new')
    expect(take('mail')).toMatchObject({ isLink: true, from: { app: null, name, address: place } })
    before.mockReturnValue(`${location.origin}${place}`)
    history.replaceState(null, '', '/apps/mail/?compose=new')
    arrivedByLink([])
    expect(take('mail')).toMatchObject({ isLink: true, from: { app: null, name, address: place } })
  }
  for (const place of ['/login', '/login/challenge', '/setup']) {
    before.mockReturnValue(`${location.origin}${place}`)
    arrivedByLink([])
    expect(take('mail')).toBeNull()
  }
})
