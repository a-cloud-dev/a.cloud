import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { GuestMessage, HostMessage, Json } from '@a-cloud/ui/protocol'
import { FILE_PATIENCE_MS } from '../limits.ts'
import { createSession } from './session.ts'

type Visit = { preserveUrl: boolean; onSuccess: (page: { props: Record<string, unknown> }) => void; onFinish: () => void }

const server = vi.hoisted(() => {
  const visits: Visit[] = []
  return { visits }
})

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  router: { visit: (_: string, visit: Visit) => server.visits.push(visit), on: () => () => undefined },
}))

const plugin = { id: 'notes', name: 'Notes', icon: 'note' as const, nav: [], bundle: '/apps/notes/bundle/x.js', digest: 'x' }
const FILE = '/apps/notes/drive/u/download/3?signature=a'

let saved: string[] = []
let time = 0

beforeEach(() => {
  saved = []
  time = 1000
  server.visits.length = 0
  vi.spyOn(performance, 'now').mockImplementation(() => time)
  vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (this: HTMLAnchorElement) {
    saved.push(`${this.getAttribute('href')} ${this.hasAttribute('download')}`)
  })
})

afterEach(() => {
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

const settle = () => new Promise((resolve) => setTimeout(resolve, 0))

async function stage() {
  const told: HostMessage[] = []
  let speak: (message: GuestMessage) => void = () => undefined
  const session = createSession(plugin, async () => (events) => {
    speak = events.message
    return { post: (message) => void told.push(message), destroy: () => undefined }
  })
  session.mount({ view: 'Main', data: {}, errors: {}, locale: 'en' })
  await settle()
  speak({ t: 'ready' })
  let id = 0
  return {
    act: (name: string, detail: Json = null, isPerson = true) => {
      vi.stubGlobal('navigator', { userActivation: { isActive: isPerson } })
      session.emit(2, name, detail)
    },
    ask: (download: string | null = 'export') => speak({ t: 'visit', i: 1, id: (id += 1), method: 'get', path: '/export', ...(download !== null && { download }) }),
    answer: async (files: unknown = { export: FILE }, visit = server.visits.at(-1)) => {
      visit?.onSuccess({ props: { files } })
      visit?.onFinish()
      await settle()
    },
    errors: () => told.flatMap((message) => (message.t === 'visited' ? [message.errors] : [])),
  }
}

test.each(['press', 'choose', 'action'])('a file that answers the %s of a person is saved at once, and the address stays', async (name) => {
  const page = await stage()
  page.act(name)
  page.ask()
  await page.answer()

  expect(saved).toEqual([`${FILE} true`])
  expect(page.errors()).toEqual([{}])
  expect(server.visits[0]?.preserveUrl).toBe(true)
})

test('without a click no file is saved, the app is told to show the link', async () => {
  const page = await stage()
  page.ask()
  await page.answer()

  expect(saved).toEqual([])
  expect(page.errors()).toEqual([{ download: 'late' }])
})

test.each([
  ['visible', true],
  ['end', true],
  ['change', true],
  ['press', false],
])('%s is no click of a person (a person was active: %s)', async (name, isPerson) => {
  const page = await stage()
  page.act(name, null, isPerson)
  page.ask()
  await page.answer()

  expect(saved).toEqual([])
})

test('one click gives one file, the second waits for its own click', async () => {
  const page = await stage()
  page.act('press')
  page.ask()
  await page.answer()
  page.ask()
  await page.answer()
  expect(saved).toHaveLength(1)

  page.act('press')
  page.ask()
  await page.answer()

  expect(saved).toHaveLength(2)
  expect(page.errors()).toEqual([{}, { download: 'late' }, {}])
})

test('two questions after one click give one file, also when both are answered', async () => {
  const page = await stage()
  page.act('press')
  page.ask()
  page.ask()
  for (const visit of [...server.visits]) await page.answer({ export: FILE }, visit)

  expect(saved).toHaveLength(1)
})

test.each([
  [FILE_PATIENCE_MS, 1],
  [FILE_PATIENCE_MS + 1, 0],
])('an answer after %i ms saves %i files', async (waited, count) => {
  const page = await stage()
  page.act('press')
  page.ask()
  time += waited
  await page.answer()

  expect(saved).toHaveLength(count)
})

test.each([[{}], [null], [{ export: 'https://elsewhere.example/a' }], [{ export: '//elsewhere.example/a' }], [{ export: 7 }], [{ other: FILE }]])('an answer without a file of the page saves nothing: %j', async (files) => {
  const page = await stage()
  page.act('press')
  page.ask()
  await page.answer(files)

  expect(saved).toEqual([])
  expect(page.errors()).toEqual([{ download: 'missing' }])
})

test('a visit that asks for no file saves none and leaves the click for the one that does', async () => {
  const page = await stage()
  page.act('press')
  page.ask(null)
  await page.answer()
  expect([saved, server.visits[0]?.preserveUrl]).toEqual([[], false])

  page.ask()
  await page.answer()

  expect(saved).toHaveLength(1)
})

test('a visit that another one replaced says that its file was not saved', async () => {
  const page = await stage()
  page.act('press')
  page.ask()
  page.ask(null)

  expect(page.errors()).toEqual([{ download: 'passed' }])
})
