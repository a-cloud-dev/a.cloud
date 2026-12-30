import { act } from 'react'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import type { BeginOffer } from '@/types/api'
import { begins } from '@/features/beginning/light'
import { carry, take } from './carried.ts'
import { cleanup, click, draw } from './testing.dom.tsx'

const visit = vi.hoisted(() => vi.fn())
vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null, router: { visit, on: () => () => undefined } }))
vi.mock('@/ui/dom/realInput', async (original) => ({ ...(await original<typeof import('@/ui/dom/realInput')>()), isPressedNow: () => true }))

const event: BeginOffer = { what: 'event', name: 'Create event', icon: 'calendar', path: '/new', takes: { title: 'line' }, needs: [] }
const issue: BeginOffer = { ...event, what: 'issue', name: 'New issue', icon: 'task' }
const planner = { id: 'planner', name: 'Planner', logo: null, offers: [event] }
const cases = { id: 'cases', name: 'Cases', logo: null, offers: [issue] }
const known = { title: 'Offer', text: 'secret words' }
const button: WireNode = [2, 'Begin', { what: 'event', with: known }, [], []]
const menu: WireNode = [2, 'Menu', { label: 'More', items: [{ id: 'reply', label: 'Reply' }, { id: 'begin', begin: { with: known } }] }, ['choose'], []]

const open = (trigger: Element | null | undefined) => act(async () => void trigger?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 })))
const entries = () => [...document.querySelectorAll('[role="menuitem"]')]
const installed = (...apps: (typeof planner)[]) => act(() => begins.set({ apps, defaults: {} }))

beforeEach(() => {
  visit.mockReset()
  installed(planner)
})
afterEach(() => {
  cleanup()
  begins.set(undefined)
})

test('the button is named by the app that opens and takes along only what its form knows', async () => {
  const view = await draw([button])
  expect(view.container.querySelector('button')?.textContent).toBe('Create event')

  await click(view.container.querySelector('button'))
  await vi.waitFor(() => expect(visit).toHaveBeenCalledWith('/apps/planner/new', { onHttpException: expect.any(Function) }))
  const taken = take('planner')
  expect(taken).toMatchObject({ message: { what: 'event', values: { title: 'Offer' } }, from: { app: 'notes' } })
  expect(JSON.stringify(taken)).not.toContain('secret words')
  expect(view.sent).toEqual([])
})

test('the button says in which app it opens before it is pressed', async () => {
  const view = await draw([button])
  await act(async () => view.container.querySelector('button')?.focus())
  await vi.waitFor(() => expect(document.querySelector('[role="tooltip"]')?.textContent).toBe('Create event in Planner'))
})

test('files are drawn with the names a.cloud knows, and one that was never given is not drawn', async () => {
  const given = { id: 'begun-1-x', name: 'salaries.pdf', size: 3, type: 'application/pdf' }
  const from = { app: 'letters', name: 'Letters', address: '/apps/letters', icon: 'inbox' as const }
  const view = await draw([[2, 'BegunFiles', { files: [{ ...given, name: 'menu.txt' }, { ...given, id: 'made-up', name: 'made-up.txt' }] }, [], []]])
  expect(view.container.textContent).toBe('')

  carry({ app: 'notes', message: { what: 'event', values: { files: [given] } }, nodes: { [given.id]: 41 }, from, isTab: false }, '/apps/notes/new')
  await act(async () => view.session.begun.mounted(() => undefined))
  await act(async () => begins.set({ apps: [], defaults: {} }))
  expect(view.container.textContent).toContain('salaries.pdf')
  expect(view.container.textContent).not.toMatch(/menu\.txt|made-up/)
})

test('without an app for it there is no button and no entry', async () => {
  installed()
  const view = await draw([button])
  expect(view.container.querySelector('button')).toBeNull()
  cleanup()

  const more = await draw([menu])
  await open(more.container.querySelector('button'))
  expect(entries().map((entry) => entry.textContent)).toEqual(['Reply'])
})

test('a menu has an entry for each kind that fits, and the page does not hear which was chosen', async () => {
  installed(planner, cases)
  const view = await draw([menu])
  await open(view.container.querySelector('button'))
  expect(entries().map((entry) => entry.textContent)).toEqual(['Reply', 'Create event', 'New issue'])

  await click(entries()[2])
  await vi.waitFor(() => expect(visit).toHaveBeenCalledWith('/apps/cases/new', { onHttpException: expect.any(Function) }))
  expect(view.sent).toEqual([])
  take('')
})

test('a label makes it a menu of all that fits', async () => {
  installed(planner, cases)
  const view = await draw([[2, 'Begin', { label: 'Begin with this', with: known }, [], []]])
  await open(view.container.querySelector('button'))
  expect(entries().map((entry) => entry.textContent)).toEqual(['Create event', 'New issue'])
})

test('it stands in the bar of the page like every other button', async () => {
  await draw([[2, 'AppHeader', { title: 'Letter' }, [], [3, 4]], [3, 'Spacer', {}, [], []], [4, 'Begin', { what: 'event', with: known }, [], []]], {}, {})
  const inBar = () => [...document.querySelectorAll('[data-slot="page-bar"] button')].find(({ textContent }) => textContent === 'Create event')
  expect(inBar()).toBeDefined()

  await click(inBar())
  await vi.waitFor(() => expect(visit).toHaveBeenCalledWith('/apps/planner/new', { onHttpException: expect.any(Function) }))
  take('')
  installed()
  expect(inBar()).toBeUndefined()
})
