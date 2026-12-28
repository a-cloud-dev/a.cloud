import { act, createElement } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { NotificationItem } from '@/types/api'
import { useCardInFront } from '@/ui/cardsInFront'
import { Arrivals } from './Arrivals'

const shown = vi.hoisted(() => {
  const props: Record<string, unknown> = {}
  const sent: string[] = []
  return { props, url: '/home', visit: vi.fn(), sent }
})

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  usePage: () => ({ props: shown.props, url: shown.url }),
  router: { visit: shown.visit, reload: vi.fn() },
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const note = (id: number, title: string, read = false): NotificationItem => ({ id: `suite-${id}`, app: 'notes', kind: 'shared', title, href: `/apps/notes/${id}`, details: {}, at: id, read })

const removals: (() => void)[] = []
let visibility: DocumentVisibilityState = 'visible'
const asked = vi.fn()

beforeEach(() => {
  localStorage.clear()
  shown.url = '/home'
  shown.visit.mockClear()
  shown.sent.length = 0
  visibility = 'visible'
  Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => visibility })
})

afterEach(() => {
  removals.splice(0).forEach((remove) => remove())
  vi.unstubAllGlobals()
  asked.mockClear()
})

function system(permission: NotificationPermission) {
  vi.stubGlobal(
    'Notification',
    class {
      static permission = permission
      static requestPermission = asked
      constructor(title: string, options: { body: string }) {
        shown.sent.push(`${title}: ${options.body}`)
      }
    },
  )
}

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 20)))

async function tab(items: NotificationItem[]) {
  const container = document.createElement('div')
  document.body.append(container)
  const root = createRoot(container)
  removals.push(() => {
    act(() => root.unmount())
    container.remove()
  })
  const answer = async (next: NotificationItem[]) => {
    shown.props = { me: { id: 7 }, installedApps: [], notifications: { unread: next.filter((item) => !item.read).length, items: next } }
    await act(async () => root.render(createElement(Arrivals, { hiddenWaitMs: 0 })))
    await settle()
  }
  await answer(items)
  return answer
}

const cards = () => [...document.querySelectorAll('[data-slot="notice"]')].map((card) => card.textContent)
const press = async (name: string) => {
  const button = [...document.querySelectorAll<HTMLButtonElement>('[data-slot="notice"] button')].find((one) => one.textContent === name || one.getAttribute('aria-label') === name)
  await act(async () => button?.click())
  await settle()
}

test('what was there at first is known, a new one is shown once with its text and can be opened', async () => {
  const answer = await tab([note(1, 'Old news')])
  expect(cards()).toEqual([])

  await answer([note(2, 'Ada shared Plan'), note(1, 'Old news')])

  expect(cards()).toHaveLength(1)
  expect(cards()[0]).toContain('Ada shared Plan')
  expect(cards()[0]).not.toContain('Old news')
  await press('Open')
  expect(shown.visit).toHaveBeenCalledWith('/apps/notes/2', { onFinish: expect.any(Function) })
  await answer([note(2, 'Ada shared Plan'), note(1, 'Old news')])
  expect(cards()).toEqual([])
})

test('a closed card stays away, and one read elsewhere is not shown', async () => {
  const answer = await tab([])

  await answer([note(3, 'Read on the phone', true), note(2, 'Plan')])
  expect(cards()[0]).not.toContain('phone')
  await press('Close')
  await answer([note(3, 'Read on the phone', true), note(2, 'Plan')])

  expect(cards()).toEqual([])
})

test('several at once are gathered into one card', async () => {
  const answer = await tab([])

  await answer([note(3, 'Second'), note(2, 'First')])

  expect(cards()).toHaveLength(1)
  expect(cards()[0]).toContain('2 new notifications')
  expect(cards()[0]).toContain('First')
  expect(cards()[0]).toContain('Second')
})

test('two tabs show it once', async () => {
  const one = await tab([])
  const two = await tab([])

  await one([note(2, 'Plan')])
  await two([note(2, 'Plan')])

  expect(cards()).toHaveLength(1)
})

test('it is read out politely', async () => {
  const answer = await tab([])

  await answer([note(2, 'Plan')])

  expect(document.querySelector('[data-slot="notice"]')?.closest('[aria-live]')?.getAttribute('aria-live')).toBe('polite')
})

test('a hidden tab tells the system only if the person allowed it, and never asks', async () => {
  system('default')
  const answer = await tab([])
  visibility = 'hidden'
  await answer([note(2, 'Plan')])
  expect([cards(), shown.sent]).toEqual([[], []])

  visibility = 'visible'
  await act(async () => document.dispatchEvent(new Event('visibilitychange')))
  await settle()
  expect(cards()).toHaveLength(1)
  expect(asked).not.toHaveBeenCalled()
})

test('with that permission a hidden tab shows it through the system', async () => {
  system('granted')
  const answer = await tab([])
  visibility = 'hidden'

  await answer([note(2, 'Plan')])

  expect(shown.sent).toEqual(['notes: Plan'])
  expect(cards()).toEqual([])
  expect(asked).not.toHaveBeenCalled()
})

test('what the open page is about goes to the bell without a card', async () => {
  shown.url = '/apps/notes/2'
  const answer = await tab([])

  await answer([note(2, 'Plan')])
  expect(cards()).toEqual([])
  await answer([note(3, 'Other'), note(2, 'Plan')])
  expect(cards()).toHaveLength(1)
  expect(cards()[0]).not.toContain('Plan')
})

function OwnCard({ of }: { of: string }) {
  useCardInFront(of)
  return null
}

test.each([['notes', 0], ['mail', 1]])('while a card of %s stands in front, that many cards of notes come: %i', async (owner, count) => {
  const container = document.createElement('div')
  const root = createRoot(container)
  await act(async () => root.render(createElement(OwnCard, { of: owner })))
  const answer = await tab([])

  await answer([note(2, 'Plan')])
  expect(cards()).toHaveLength(count)
  await act(async () => root.unmount())
  await answer([note(2, 'Plan')])
  expect(cards()).toHaveLength(count)
})
