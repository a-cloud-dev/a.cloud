import { act } from 'react'
import { afterEach, beforeAll, expect, test, vi } from 'vitest'
import { safeParse } from 'valibot'
import { contract } from '@a-cloud/ui/contract'
import type { Json } from '@a-cloud/ui/protocol'
import { later } from '@/ui/timers'
import { cleanup, click, draw, typeIn } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null }))

beforeAll(async () => void (await import('./access.tsx')), 60_000)
afterEach(cleanup)

const ROLES: Json = [{ value: 'read', label: 'Can read' }, { value: 'write', label: 'Can change' }]
const mira: Json = { id: 'user:1', title: 'Mira', description: 'mira' }
const pia: Json = { id: 'user:2', title: 'Pia', role: 'read' }
const lea: Json = { id: 'user:3', title: 'Lea' }
const crew: Json = { id: 'group:1', title: 'Crew', group: true }
const ALL = ['search', 'add', 'role', 'remove']

const wire = (props: Record<string, Json>, events = ALL) => [2, 'Access', { owner: mira, entries: [pia], roles: ROLES, ...props }, events, []] satisfies Parameters<typeof draw>[0][number]
const field = () => document.querySelector('[role="combobox"]')
const pause = () => act(async () => void (await new Promise<void>((resolve) => later(resolve, 220))))
const offered = () => [...document.querySelectorAll('[role="option"]')].map((option) => option.textContent)
const named = (name: string) => document.querySelector(`[aria-label="${name}"]`)

test('a search waits for a pause, offers whoever is not in the list yet and adds with the first role', async () => {
  const { sent, update } = await draw([wire({})])
  await typeIn(field(), 'l')
  await typeIn(field(), 'le')
  await pause()
  expect(sent).toEqual([['search', 'le']])
  expect(offered()).toEqual([])

  await update(wire({ found: { query: 'le', people: [lea, crew, { id: 'user:2', title: 'Pia' }, mira] } }))
  expect(offered().map((text) => text?.replace(/^\s+/, ''))).toEqual(['Lea', 'Crew'])
  await click(document.querySelector('[role="option"] button'))
  expect(sent.at(-1)).toEqual(['add', { id: 'user:3', role: 'read' }])
  expect(safeParse(contract.Access.events.add, sent.at(-1)?.[1]).success).toBe(true)
  expect(field()).toHaveProperty('value', 'le')

  await update(wire({ entries: [pia, { id: 'user:3', title: 'Lea', role: 'read' }], found: { query: 'le', people: [lea] } }))
  expect(field()).toHaveProperty('value', '')
})

const key = async (name: string) => {
  const event = new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true })
  await act(async () => void field()?.dispatchEvent(event))
  return event
}

test('enter takes the first person, or the one the arrows stand on', async () => {
  const { sent } = await draw([wire({ found: { query: 'le', people: [lea, crew] } })])
  await typeIn(field(), 'le')
  expect(document.getElementById(field()?.getAttribute('aria-activedescendant') ?? '')?.textContent).toContain('Lea')
  await key('Enter')
  expect(sent.at(-1)).toEqual(['add', { id: 'user:3', role: 'read' }])
  await key('ArrowDown')
  await key('Enter')
  expect(sent.at(-1)).toEqual(['add', { id: 'group:1', role: 'read' }])
})

test('a whole address gives nobody else access by enter', async () => {
  const { sent } = await draw([wire({ found: { query: 'info@a.de', people: [{ id: 'user:9', title: 'Info', description: 'info@a.dev' }] } })])
  await typeIn(field(), 'info@a.de')
  await key('Enter')
  expect(sent.filter(([name]) => name === 'add')).toEqual([])
  await key('ArrowDown')
  await key('Enter')
  expect(sent.at(-1)).toEqual(['add', { id: 'user:9', role: 'read' }])
})

test('escape closes the suggestions only, an arrow brings them back', async () => {
  await draw([wire({ found: { query: 'le', people: [lea] } })])
  await typeIn(field(), 'le')
  const reached = vi.fn()
  document.addEventListener('keydown', reached, true)
  await key('Escape')
  document.removeEventListener('keydown', reached, true)
  expect(reached).not.toHaveBeenCalled()
  expect(offered()).toEqual([])
  expect(field()).toHaveProperty('value', 'le')
  await key('ArrowDown')
  expect(offered()).toHaveLength(1)
  await key('Escape')
  expect((await key('Escape')).defaultPrevented).toBe(false)
})

test('a new person starts with the role the app names, or with the first of the list', async () => {
  const { sent, update } = await draw([wire({ first: 'write', found: { query: 'le', people: [lea] } })])
  const given = () => sent.filter(([name]) => name === 'add').at(-1)
  await typeIn(field(), 'le')
  await click(document.querySelector('[role="option"] button'))
  expect(given()).toEqual(['add', { id: 'user:3', role: 'write' }])
  await update(wire({ first: 'gone', found: { query: 'le', people: [lea] } }))
  await click(document.querySelector('[role="option"] button'))
  expect(given()).toEqual(['add', { id: 'user:3', role: 'read' }])
})

test('an answer to other words offers nobody', async () => {
  await draw([wire({ found: { query: 'le', people: [lea] } })])
  await typeIn(field(), 'pet')
  expect(offered()).toEqual([])
})

test('without roles there is only in or out', async () => {
  const { sent } = await draw([wire({ roles: [], entries: [{ id: 'group:1', title: 'Crew', group: true }], found: { query: 'le', people: [lea] }, label: 'Can see' })])
  expect(document.querySelector('h3')?.textContent).toBe('Can see')
  await click(named('Remove access of Crew'))
  expect(sent).toEqual([['remove', 'group:1']])
  await typeIn(field(), 'le')
  await click(document.querySelector('[role="option"] button'))
  expect(sent.at(-1)).toEqual(['add', { id: 'user:3' }])
  expect(safeParse(contract.Access.events.add, sent.at(-1)?.[1]).success).toBe(true)
})

test('whoever may not share sees the roles and changes nothing', async () => {
  const { container } = await draw([wire({}, [])])
  expect(field()).toBeNull()
  expect(container.textContent).toContain('PiaCan read')
  expect(container.querySelectorAll('button')).toHaveLength(0)
})

test('nobody named says who has access, and an entry without a role can only be removed', async () => {
  const { container, update } = await draw([wire({ entries: [], empty: 'Everybody can see it' })])
  expect(container.textContent).toContain('Everybody can see it')
  await update(wire({ entries: [{ id: 'user:9', title: 'Somebody', description: 'No longer here' }], empty: 'Everybody can see it' }))
  expect(container.textContent).not.toContain('Everybody can see it')
  expect(named('Remove access of Somebody')).not.toBeNull()
  expect(named('Role of Somebody: Can read')).toBeNull()
})

test('a list cut short says how many more there are', async () => {
  const { container } = await draw([wire({ total: 300 })])
  expect(container.textContent).toContain('299 more have access')
})
