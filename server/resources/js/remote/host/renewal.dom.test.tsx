import { afterEach, expect, test, vi } from 'vitest'
import type { GuestMessage, HostMessage } from '@a-cloud/ui/protocol'
import { holdsWork, subscribeRenewal } from './renewal.ts'
import type { Load, PluginRef } from './session.ts'
import { sessionFor } from './sessionFor.ts'

const server = vi.hoisted(() => ({ answer: (_: { value: undefined; errors: object }) => {} }))

vi.mock('@/http/pluginCall', () => ({ callPlugin: () => new Promise((resolve) => (server.answer = resolve)) }))

const plugin: PluginRef = { id: 'sheets', name: 'Sheets', icon: 'note', nav: [], bundle: '/apps/sheets/bundle/x.js', digest: 'older' }

afterEach(() => {
  sessionFor(plugin).destroy()
  vi.restoreAllMocks()
})

const pause = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms))

function started(plugin: PluginRef) {
  const guest: { say: (message: GuestMessage) => void; fail: (reason: string) => void } = { say: () => {}, fail: () => {} }
  let instance = 0
  const load: Load = (_plugin, listener) => {
    let ack = 0
    const commit = () => listener.message({ t: 'commit', i: instance, nodes: [], roots: [], ack })
    guest.say = listener.message
    guest.fail = listener.fail
    queueMicrotask(() => listener.message({ t: 'ready' }))
    return {
      post: (message: HostMessage) => {
        if (message.t === 'mount') instance = message.i
        if (message.t === 'event') ack = message.seq
        if (message.t === 'mount' || message.t === 'event') queueMicrotask(commit)
      },
      destroy: () => undefined,
    }
  }
  const session = sessionFor(plugin, load)
  session.mount({ view: 'sheet', data: {}, errors: {}, locale: 'en' })
  return { session, guest, call: () => guest.say({ t: 'call', i: instance, id: 1, method: 'post', path: '/save', data: undefined }) }
}

test('a page waits for the answer to what it sent, and holds nothing afterwards', async () => {
  const { session, call } = started(plugin)
  await pause(20)
  expect(holdsWork(session)).toBe(false)

  call()
  await pause(20)
  expect(holdsWork(session)).toBe(true)

  server.answer({ value: undefined, errors: {} })
  await pause(80)
  expect(holdsWork(session)).toBe(false)
})

test('an app that stopped in the middle of a call and was started again does not hold back updates for ever', async () => {
  vi.spyOn(console, 'warn').mockReturnValue(undefined)
  const { session, guest, call } = started(plugin)
  await pause(20)
  session.emit(1, 'press', null)
  call()
  await pause(20)

  guest.fail('stopped')
  session.retry()
  await pause(20)
  server.answer({ value: undefined, errors: {} })
  await pause(80)

  expect(holdsWork(session)).toBe(false)
})

test('while an app is developed a new version starts at once, also beside half a sentence, and waits only for an answer', async () => {
  const slides = { ...plugin, id: 'slides' }
  const developed = (development: string): PluginRef => ({ ...slides, development })
  const { session, call } = started(slides)
  const field = document.body.appendChild(document.createElement('textarea'))
  field.focus()
  field.dispatchEvent(new Event('input', { bubbles: true }))
  const stop = subscribeRenewal(session, () => {})
  field.dispatchEvent(new Event('input', { bubbles: true }))
  await pause(20)
  expect(sessionFor({ ...slides, digest: 'newer' })).toBe(session)

  call()
  await pause(20)
  expect(sessionFor(developed('1.0.0-dev.2'))).toBe(session)
  server.answer({ value: undefined, errors: {} })
  await pause(80)
  const second = sessionFor(developed('1.0.0-dev.2'))
  expect(second).not.toBe(session)
  expect(sessionFor(developed('1.0.0-dev.2'))).toBe(second)
  expect(sessionFor(developed('1.0.0-dev.3'))).not.toBe(second)

  stop()
  field.remove()
})

test('for everybody else the edition after one in development waits for a half-written sentence', async () => {
  const own: PluginRef = { ...plugin, id: 'sheets', development: '1.0.0-dev.1' }
  const { session } = started(own)
  const field = document.body.appendChild(document.createElement('textarea'))
  field.focus()
  const stop = subscribeRenewal(session, () => {})
  field.dispatchEvent(new Event('input', { bubbles: true }))
  await pause(20)

  expect(sessionFor({ ...own, digest: 'newer', development: null })).toBe(session)

  stop()
  field.remove()
})
