import { expect, test } from 'vitest'
import type { BeginOffer, Begins } from '@/types/api'
import { fitted, shownFile } from './given'
import { byKind, chosen, offersFor } from './offers'

const event: BeginOffer = { what: 'event', name: 'Create event', icon: 'calendar', path: '/?new=1', takes: { title: 'line', text: 'text', from: 'moment', people: 'people', about: 'link', files: 'files' }, needs: [] }
const call: BeginOffer = { what: 'call', name: 'Call', icon: 'phone', path: '/call', takes: { people: 'people' }, needs: ['people'] }
const mail: BeginOffer = { what: 'mail', name: 'Send by mail', icon: 'inbox', path: '/new', takes: { title: 'line', files: 'copies' }, needs: [] }
const begins: Begins = {
  apps: [
    { id: 'calendar', name: 'Calendar', logo: null, offers: [event] },
    { id: 'planner', name: 'Planner', logo: null, offers: [event] },
    { id: 'chat', name: 'Chat', logo: null, offers: [call] },
    { id: 'mail', name: 'Mail', logo: null, offers: [mail] },
  ],
  defaults: {},
}
const apps = (found: ReturnType<typeof offersFor>) => found.map(({ app }) => app.id)
const link = (to: string) => `/apps/letters${to}`

test('an app is offered only what fits, never itself, and a need has to be met', () => {
  expect(apps(offersFor(begins, { what: 'event', with: {} }, null))).toEqual(['calendar', 'planner'])
  expect(apps(offersFor(begins, { with: { title: 'Offer' } }, 'mail'))).toEqual(['calendar', 'planner'])
  expect(apps(offersFor(begins, { with: { people: ['7'] } }, null))).toEqual(['calendar', 'planner', 'chat'])
  expect(offersFor(begins, { what: 'call', with: { title: 'x' } }, null)).toEqual([])
  expect(offersFor(undefined, { with: { title: 'x' } }, null)).toEqual([])
})

test('files are offered only to what takes them', () => {
  expect(apps(offersFor(begins, { with: { title: 'offer.pdf', files: [{ node: 4 }] } }, null))).toEqual(['calendar', 'planner', 'mail'])
  expect(byKind(offersFor(begins, { with: { files: [{ node: 4 }] } }, null)).map((one) => one.length)).toEqual([2, 1])
})

test('several apps are asked about unless one is the default', () => {
  const offered = offersFor(begins, { what: 'event', with: {} }, null)

  expect(chosen(begins, offered).kind).toBe('ask')
  expect(chosen({ ...begins, defaults: { event: 'planner' } }, offered)).toMatchObject({ kind: 'one', offered: { app: { id: 'planner' } } })
  expect(chosen(begins, []).kind).toBe('none')
})

test('only the fields the form knows go along, in the type it asks for', () => {
  const given = { title: 'Offer', phone: '1', people: ['7', '7', 'lena@example.com'], from: { day: '2027-01-14' }, about: { title: 'Offer', to: '/t/3' }, own: { day: '2027-01-14' } }

  expect(fitted({ ...event, takes: { ...event.takes, own: 'line' } }, given, link)).toEqual({
    values: { title: 'Offer', people: ['7', 'lena@example.com'], from: { day: '2027-01-14' }, about: { title: 'Offer', to: '/apps/letters/t/3' } },
    nodes: [],
  })
  expect(fitted(event, { about: { title: 'x', to: '//other.example' } }, () => null)).toMatchObject({ values: {} })
})

test('words cannot pretend to be something else and long ones are cut', () => {
  const found = fitted(event, { title: `A\u202Ebc\n\u0007d${'x'.repeat(400)}`, text: 'one\r\ntwo\u0000\tthree' }, link)

  expect(found).toMatchObject({ values: { text: 'one\ntwo\tthree' } })
  const title = 'values' in found ? found.values.title : undefined
  expect(title).toMatch(/^Abc dx+…$/)
  expect(title).toHaveLength(300)
  expect(shownFile('begun-1', { name: 'exe\u202Efdp.txt', size: 3, mime: 'text/plain' }).name).toBe('exefdp.txt')
})

test('people go along only as an id or an address, and nothing hides in them', () => {
  const people = ['7', 'le\u200Bna@example.com', 'Lena Berg', 'Lena <lena@example.com>', 'x', '\u2060']
  expect(fitted(event, { people }, link)).toMatchObject({ values: { people: ['7', 'lena@example.com'] } })
  expect(fitted(event, { people: ['Lena Berg'] }, link)).toMatchObject({ values: {} })
  expect(fitted(event, { title: 'O\u200Bf\u2063f\uFEFFer' }, link)).toMatchObject({ values: { title: 'Offer' } })
})

test('too many people or files begin nothing', () => {
  expect(fitted(event, { people: Array.from({ length: 51 }, (_, index) => String(index)) }, link)).toEqual({ tooMuch: 'people' })
  expect(fitted(event, { files: Array.from({ length: 21 }, (_, index) => ({ node: index + 1 })) }, link)).toEqual({ tooMuch: 'files' })
  expect(fitted(mail, { people: Array.from({ length: 51 }, (_, index) => String(index)) }, link)).toMatchObject({ values: {} })
})
