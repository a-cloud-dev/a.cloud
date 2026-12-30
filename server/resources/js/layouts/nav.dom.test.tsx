import { act, createElement } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeAll, expect, test, vi } from 'vitest'
import { NavItem, NavSection, Page, useState } from '@a-cloud/ui'
import { definePlugin, servePlugin } from '@a-cloud/ui/runtime'
import { guestMessage } from '@a-cloud/ui/protocol'
import * as v from 'valibot'
import { RemoteView } from '@/remote/host/RemoteView'
import type { Load, PluginRef } from '@/remote/host/session'
import { sessionFor } from '@/remote/host/sessionFor'
import { later } from '@/ui/timers'
import SuiteLayout from './SuiteLayout'

const shown = vi.hoisted(() => ({ props: {} }))

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  Head: () => null,
  usePoll: () => ({ start: () => undefined, stop: () => undefined }),
  Link: ({ href, children, ...rest }: { href: string; children: React.ReactNode }) => createElement('a', { href, ...rest }, children),
  usePage: () => ({ props: shown.props, url: '/apps/chat', component: 'plugins/View' }),
  router: { on: () => () => undefined, visit: vi.fn(), prefetch: vi.fn() },
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const ENTRIES = [
  { label: 'Activity', to: '/activity' },
  { label: 'Chat', to: '/chat', count: 1, strong: true },
  { label: 'Teams', to: '/teams', count: 3 },
  { label: 'Meetings', to: '/meetings', strong: true },
  { label: 'Calls', to: '/calls' },
]

type Entry = { label: string; to?: string; count?: number; strong?: boolean; active?: boolean }
type Data = { nav?: 'strip' | 'none'; fill?: boolean; entries: readonly Entry[] }

function Acting({ label }: Entry) {
  const [on, setOn] = useState(false)
  return createElement(NavItem, { label, pressed: on, onPress: () => setOn(!on) })
}

function Chat({ nav, fill, entries }: Data) {
  return createElement(Page, { title: 'Chat', nav, fill }, entries.length === 0 ? null : createElement(NavSection, { title: 'Workspace' }, entries.map((entry) => entry.to === undefined ? createElement(Acting, { key: entry.label, ...entry }) : createElement(NavItem, { key: entry.to, ...entry }))))
}

const pages = { views: { home: Chat } }
definePlugin(pages)

const plugin: PluginRef = { id: 'chat', name: 'Chat', icon: 'note', nav: [], bundle: '/apps/chat/bundle/x.js', digest: 'x' }

const load: Load = (_plugin, listener) => {
  const { port1, port2 } = new MessageChannel()
  port1.onmessage = ({ data }: MessageEvent<string>) => listener.message(v.parse(guestMessage, JSON.parse(data)))
  servePlugin(pages, port2)
  return { post: (message) => port1.postMessage(message), destroy: () => port1.close() }
}

const me = { id: 1, username: 'ada', displayName: 'Ada', email: null, isAdmin: false, usage: { used: 0, quota: null }, startPage: 'home', timeZone: 'UTC', avatarVersion: null }

let width = 1440
let unmount = () => {}

beforeAll(() => {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: width <= Number(/max-width: (\d+)px/.exec(query)?.[1] ?? 0), media: query, addEventListener: () => undefined, removeEventListener: () => undefined }))
})

afterEach(() => {
  unmount()
  unmount = () => {}
  sessionFor(plugin).destroy()
  localStorage.clear()
  document.body.replaceChildren()
  width = 1440
})

const LONGEST_TO_DRAW = 4000

const pause = () => act(() => new Promise<void>((resolve) => later(resolve, 15)))

const settle = async () => {
  for (let round = 0; round < 8; round += 1) await pause()
}

async function drawn() {
  const until = Date.now() + LONGEST_TO_DRAW
  while (!document.querySelector('main h1') && Date.now() < until) await pause()
  expect(document.querySelector('main h1')).not.toBeNull()
  await settle()
}

async function open(data: Data, at = 1440) {
  width = at
  shown.props = { plugin, me, installedApps: [] }
  sessionFor(plugin, load)
  const container = document.createElement('div')
  document.body.append(container)
  const root = createRoot(container)
  await act(async () => root.render(createElement(SuiteLayout, null, createElement(RemoteView, { plugin, shown: { view: 'home', data: JSON.parse(JSON.stringify(data)), errors: {}, locale: 'en' } }))))
  unmount = () => act(() => root.unmount())
  await drawn()
  return container
}

const side = () => document.querySelector('aside[aria-label]')
const link = (root: Element | null, name: string) => [...(root?.querySelectorAll('a') ?? [])].find((found) => (found.getAttribute('aria-label') ?? found.textContent ?? '').startsWith(name))
const bar = () => document.querySelector('nav[aria-label="Primary navigation"]')
const names = (root: Element | null) => [...(root?.querySelectorAll('[data-slot="nav-label"]') ?? [])].map((label) => label.textContent)

test('without nav the side bar is the column it was', async () => {
  await open({ entries: ENTRIES })

  expect(side()?.getAttribute('data-nav')).toBe('side')
  expect(side()?.querySelector('h2')?.textContent).toBe('Workspace')
  expect(link(side(), 'Teams')?.textContent).toBe('Teams3')
})

test('a strip names every entry under its icon, with counts and dots, and no headings', async () => {
  await open({ nav: 'strip', entries: ENTRIES })

  expect(side()?.getAttribute('data-nav')).toBe('strip')
  expect(side()?.querySelector('h2')).toBeNull()
  expect(link(side(), 'Teams')?.getAttribute('aria-label')).toBe('Teams, 3')
  expect(link(side(), 'Meetings')?.getAttribute('aria-label')).toBe('Meetings, new')
  expect(link(side(), 'Meetings')?.querySelector('[data-slot="nav-dot"]')).not.toBeNull()
  expect(link(side(), 'Calls')?.querySelector('[data-slot="nav-dot"]')).toBeNull()
})

test.each([768, 900, 1023])('a strip stands at the side from the width where the bottom bar ends: %s', async (width) => {
  await open({ nav: 'strip', entries: ENTRIES }, width)

  expect(side()?.getAttribute('data-nav')).toBe('strip')
  expect(link(side(), 'Teams')?.getAttribute('aria-label')).toBe('Teams, 3')
  expect(bar()).toBeNull()
})

test('a wide side bar stays behind the menu button under 1024', async () => {
  await open({ entries: ENTRIES }, 900)

  expect(side()).toBeNull()
  expect(bar()).toBeNull()
})

test.each([375, 740, 767])('on a phone the entries stand in the bottom bar, five of them and the rest under More: %s', async (width) => {
  await open({ nav: 'strip', entries: [...ENTRIES, { label: 'Shifts', to: '/shifts', count: 2 }] }, width)

  expect(names(bar())).toEqual(['Activity', 'Chat', 'Teams', 'Meetings', 'Calls', 'More'])
  expect(link(bar(), 'Chat')?.getAttribute('aria-label')).toBe('Chat, 1')
  expect(link(bar(), 'Files')).toBeUndefined()
  const labels = [...(bar()?.querySelectorAll('[data-slot="nav-label"]') ?? [])]
  expect(labels.filter((label) => label.className.includes('font-semibold'))).toEqual([])

  await act(async () => void document.querySelector<HTMLButtonElement>('header button[aria-expanded]')?.click())
  await settle()
  expect(link(document.querySelector('[data-slot="sheet-content"]'), 'Files')?.getAttribute('href')).toBe('/files')
})

test('the drawer closes on every press of an entry, also the open one', async () => {
  await open({ entries: [{ label: 'Chat', to: '/chat', active: true }] }, 900)
  const drawer = () => document.querySelector('[data-slot="sheet-content"][data-state="open"], [data-slot="sheet-content"][data-open]')
  await act(async () => document.querySelector<HTMLButtonElement>('header button[aria-expanded]')?.click())
  await settle()
  expect(link(drawer(), 'Chat')?.getAttribute('aria-current')).toBe('page')

  await act(async () => link(drawer(), 'Chat')?.click())
  await settle()

  expect(drawer()).toBeNull()
})

test('an entry that acts stands in the bottom bar and is pressed there', async () => {
  await open({ nav: 'strip', entries: [{ label: 'Tides' }] }, 375)
  const button = () => bar()?.querySelector('button')
  expect([button()?.textContent, button()?.getAttribute('aria-pressed')]).toEqual(['Tides', 'false'])

  await act(async () => button()?.click())
  await settle()

  expect(button()?.getAttribute('aria-pressed')).toBe('true')
})

test('on a phone an entry that leads outside does so in the bottom bar and under More', async () => {
  const opened = vi.spyOn(window, 'open').mockReturnValue(null)
  await open({ nav: 'strip', entries: [{ label: 'Tide tables', to: 'https://example.org/tides' }, ...ENTRIES, { label: 'Harbour office', to: 'https://example.org/office' }] }, 375)
  expect(link(bar(), 'Tide tables')?.getAttribute('target')).toBe('_blank')

  await act(async () => void bar()?.querySelector('button[aria-label="More"]')?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })))
  await settle()
  await act(async () => [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((item) => item.textContent === 'Harbour office')?.click())
  await settle()

  expect(opened).toHaveBeenCalledWith('https://example.org/office', '_blank', 'noopener,noreferrer')
  opened.mockRestore()
})

test('none has no side column, and neither has a filling page without navigation', async () => {
  await open({ nav: 'none', entries: [] })
  expect(side()).toBeNull()
  unmount()
  sessionFor(plugin).destroy()

  await open({ fill: true, entries: [] })
  expect(side()).toBeNull()
})

test('the shell has the width of the side bar before the page has drawn, from the package', async () => {
  const silent: Load = () => ({ post: () => undefined, destroy: () => undefined })
  shown.props = { plugin: { ...plugin, side: 'strip' }, me, installedApps: [] }
  sessionFor(plugin, silent)
  const container = document.createElement('div')
  document.body.append(container)
  const root = createRoot(container)
  await act(async () => root.render(createElement(SuiteLayout, null, null)))
  unmount = () => act(() => root.unmount())

  expect(side()?.getAttribute('data-nav')).toBe('strip')
})

const WAITING = [
  { outdated: 'easel', at: 1440 },
  { outdated: 'easel', at: 375 },
  { preparing: 'easel', at: 1440 },
  { preparing: 'easel', at: 375 },
]

test.each(WAITING)('an app that cannot be shown keeps its name and logo in the bar, without an empty side bar: %o', async ({ at, ...state }) => {
  width = at
  shown.props = { ...state, me, installedApps: [{ id: 'easel', name: 'Easel', logo: '/easel.svg', apps: [] }] }
  const container = document.createElement('div')
  document.body.append(container)
  const root = createRoot(container)
  await act(async () => root.render(createElement(SuiteLayout, null, null)))
  unmount = () => act(() => root.unmount())

  const header = container.querySelector('header')
  expect(header?.querySelector('img[data-slot="app-mark"]')?.getAttribute('src')).toBe('/easel.svg')
  expect(header?.querySelector('[role="img"][aria-label="Easel"]') ?? link(header, 'Easel')).toBeTruthy()
  expect(side()).toBeNull()
  expect(header?.querySelector('button[aria-label="Main menu"]')).toBeNull()
})
