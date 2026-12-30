import { afterEach, expect, test, vi } from 'vitest'
import type { GuestMessage, HostMessage } from '@a-cloud/ui/protocol'
import { createSession } from './session.ts'

const server = vi.hoisted(() => {
  const visits: string[] = []
  return { visits }
})

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  router: { visit: (url: string) => server.visits.push(url), on: () => () => undefined },
}))

const plugin = { id: 'notes', name: 'Notes', icon: 'note' as const, nav: [], bundle: '/apps/notes/bundle/x.js', digest: 'x' }
const settle = () => new Promise((resolve) => setTimeout(resolve, 0))

afterEach(() => {
  server.visits.length = 0
  sessionStorage.clear()
  document.body.innerHTML = ''
  vi.restoreAllMocks()
})

async function stage() {
  const told: HostMessage[] = []
  let speak: (message: GuestMessage) => void = () => undefined
  const session = createSession(plugin, (_plugin, events) => {
    speak = events.message
    return { post: (message) => void told.push(message), destroy: () => undefined }
  })
  session.mount({ view: 'Main', data: {}, errors: {}, locale: 'en' })
  await settle()
  speak({ t: 'ready' })
  return { session, speak, answers: () => told.flatMap((message) => (message.t === 'visited' ? [message.errors] : [])) }
}

const leave = (asks?: true): GuestMessage => ({ t: 'visit', i: 1, id: 1, method: 'get', path: '/other', ...(asks && { asks }) })

test('a visit that asks goes at once when nothing would be lost', async () => {
  const { speak } = await stage()
  speak(leave(true))
  expect(server.visits).toHaveLength(1)
})

test('a visit that asks waits for the person, and who stays has sent nothing', async () => {
  const { session, speak, answers } = await stage()
  const asked: { go: () => void; stays: () => void }[] = []
  session.departures.guard((go, stays) => asked.push({ go, stays }))

  speak(leave(true))
  expect([server.visits, asked.length]).toEqual([[], 1])
  asked[0]?.stays()
  expect([server.visits, answers()]).toEqual([[], [{ visit: 'stayed' }]])

  speak(leave(true))
  asked[1]?.go()
  expect(server.visits).toHaveLength(1)
})

test('any other visit asks nobody', async () => {
  const { session, speak } = await stage()
  const guard = vi.fn()
  session.departures.guard(guard)
  speak(leave())
  expect([server.visits.length, guard.mock.calls.length]).toEqual([1, 0])
})

test('an app shows a part of its page: once it is drawn, and only when it is out of sight', async () => {
  const seen = vi.spyOn(Element.prototype, 'scrollIntoView').mockReturnValue()
  const { speak } = await stage()
  speak({ t: 'show', i: 1, node: 7 })
  const part = document.createElement('section')
  part.dataset.place = 'notes:7'
  vi.spyOn(part, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 4000, 100, 40))
  document.body.append(part)
  await vi.waitFor(() => expect(seen.mock.contexts).toEqual([part]))
  expect(seen).toHaveBeenCalledWith({ block: 'center', inline: 'nearest' })

  seen.mockClear()
  vi.spyOn(part, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 40, 100, 40))
  speak({ t: 'show', i: 1, node: 7 })
  await new Promise((resolve) => setTimeout(resolve, 80))
  expect(seen).not.toHaveBeenCalled()
})
